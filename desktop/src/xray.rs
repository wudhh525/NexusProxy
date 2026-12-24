use crate::{kernels::Kind, platform::*};
use serde_json::{json, Value as V};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

fn s<'a>(n: &'a V, k: &str) -> &'a str {
    n[k].as_str().unwrap_or("")
}
fn camel(name: &str) -> String {
    let mut parts = name.split('-');
    let mut key = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let mut it = part.chars();
        if let Some(c) = it.next() {
            key.push(c.to_ascii_uppercase());
            key.push_str(it.as_str());
        }
    }
    key
}
fn secure(stream: &mut V, n: &V) {
    let r = &n["reality-opts"];
    let fp = s(n, "client-fingerprint");
    if r.is_object() {
        stream["security"] = json!("reality");
        let mut opts = json!({"serverName":s(n,"servername"),"fingerprint":if fp.is_empty(){"chrome"}else{fp},"password":r["public-key"],"shortId":s(r,"short-id")});
        for (source, key) in [("spider-x", "spiderX"), ("mldsa65-verify", "mldsa65Verify")] {
            if !s(n, source).is_empty() {
                opts[key] = n[source].clone()
            }
        }
        stream["realitySettings"] = opts
    } else if n["tls"] == true {
        stream["security"] = json!("tls");
        let mut opts = json!({"serverName":s(n,"servername")});
        if !fp.is_empty() {
            opts["fingerprint"] = json!(fp)
        }
        if n["alpn"].is_array() {
            opts["alpn"] = n["alpn"].clone()
        }
        stream["tlsSettings"] = opts
    } else {
        stream["security"] = json!("none")
    }
}
fn http_options(x: &V) -> V {
    let mut o = json!({});
    for k in "path host mode headers no-grpc-header no-sse-header x-padding-bytes x-padding-obfs-mode x-padding-key x-padding-header x-padding-placement x-padding-method uplink-http-method session-placement session-key session-table session-length seq-placement seq-key uplink-data-placement uplink-data-key uplink-chunk-size sc-max-each-post-bytes sc-min-posts-interval-ms sc-max-buffered-posts sc-stream-up-server-secs".split_whitespace(){
 if !x[k].is_null(){let key=camel(k).replace("session","sessionID").replace("noGrpc","noGRPC").replace("noSse","noSSE").replace("uplinkHttp","uplinkHTTP");o[key]=x[k].clone()}
 }
    if let Some(headers) = o["headers"].as_object_mut() {
        let host = headers
            .keys()
            .find(|k| k.eq_ignore_ascii_case("host"))
            .cloned()
            .and_then(|k| headers.remove(&k));
        if let Some(h) = host {
            if s(&o, "host").is_empty() {
                o["host"] = h
            }
        }
    }
    if let Some(settings) = x["reuse-settings"].as_object() {
        let mut xmux = json!({});
        for (k, v) in settings {
            if matches!(
                k.as_str(),
                "max-concurrency"
                    | "max-connections"
                    | "c-max-reuse-times"
                    | "h-max-request-times"
                    | "h-max-reusable-secs"
                    | "h-keep-alive-period"
            ) {
                xmux[camel(k)] = v.clone()
            }
        }
        o["xmux"] = xmux
    }
    o
}
fn outbound(n: &V, ipv6: bool) -> R<V> {
    let net = match s(n, "network") {
        "" | "tcp" => "raw",
        "ws" if n["ws-opts"]["v2ray-http-upgrade"] == true => "httpupgrade",
        x => x,
    };
    let mut stream =
        json!({"network":net,"sockopt":{"tcpKeepAliveIdle":30,"tcpKeepAliveInterval":15}});
    secure(&mut stream, n);
    if !ipv6 {
        stream["sockopt"]["domainStrategy"] = json!("ForceIPv4")
    }
    match net {
        "xhttp" => {
            let x = &n["xhttp-opts"];
            let mut opts = http_options(x);
            let d = &x["download-settings"];
            if d.is_object() {
                let mut merged = n.clone();
                for (k, v) in d.as_object().unwrap() {
                    merged[k] = v.clone()
                }
                if d["tls"] == false {
                    merged["reality-opts"] = V::Null
                }
                let mut down = json!({"network":"xhttp","address":merged["server"],"port":merged["port"],"xhttpSettings":http_options(d)});
                for k in ["host", "path", "headers", "xmux"] {
                    if down["xhttpSettings"][k].is_null() && !opts[k].is_null() {
                        down["xhttpSettings"][k] = opts[k].clone()
                    }
                }
                secure(&mut down, &merged);
                down["sockopt"] = stream["sockopt"].clone();
                opts["downloadSettings"] = down
            }
            stream["xhttpSettings"] = opts
        }
        "grpc" => {
            let g = &n["grpc-opts"];
            stream["grpcSettings"] = json!({"serviceName":s(g,"grpc-service-name"),"multiMode":g["grpc-mode"]=="multi","authority":s(g,"authority")})
        }
        "ws" | "httpupgrade" => {
            let w = &n["ws-opts"];
            let key = if net == "ws" {
                "wsSettings"
            } else {
                "httpupgradeSettings"
            };
            let mut opts = json!({"path":s(w,"path")});
            if let Some(h) = w["headers"].as_object() {
                let mut headers = json!({});
                for (k, v) in h {
                    if k.eq_ignore_ascii_case("host") {
                        opts["host"] = v.clone()
                    } else {
                        headers[k] = v.clone()
                    }
                }
                opts["headers"] = headers
            }
            stream[key] = opts;
        }
        "raw" => {}
        _ => return Err("Xray 不支持此传输，请改用 Mihomo".into()),
    }
    let enc = s(n, "encryption");
    Ok(
        json!({"tag":n["name"],"protocol":"vless","settings":{"address":n["server"],"port":n["port"],"id":n["uuid"],"encryption":if enc.is_empty(){"none"}else{enc},"flow":s(n,"flow")},"streamSettings":stream}),
    )
}
pub fn classify(line: &str) -> Option<&'static str> {
    let l = line.to_ascii_lowercase();
    if l.contains("invalid password") || l.contains("shortid") || l.contains("short id") {
        Some("REALITY 参数异常")
    } else if l.contains("failed to verify")
        || l.contains("x509:")
        || l.contains("certificate") && l.contains("invalid")
    {
        Some("证书验证失败")
    } else if l.contains("invalid connection") || l.contains("reality verification") {
        Some("REALITY 验证失败")
    } else if l.contains("network is unreachable")
        || l.contains("no route to host")
        || l.contains("unreachable network")
    {
        Some("网络不可达")
    } else if l.contains("no such host")
        || l.contains("dns lookup failed")
        || l.contains("failed to lookup")
    {
        Some("域名解析失败")
    } else if l.contains("connection refused") || l.contains("actively refused") {
        Some("端口拒绝连接")
    } else if l.contains("connection reset") || l.contains("forcibly closed") {
        Some("连接被重置")
    } else if l.contains("status code")
        || l.contains("unexpected status")
        || l.contains("bad response status")
    {
        Some("HTTP 响应异常")
    } else if l.contains("handshake") && l.contains("fail") {
        Some("握手失败")
    } else if l.contains("timeout") || l.contains("timed out") || l.contains("deadline exceeded") {
        Some("连接超时")
    } else if l.contains("failed to build") || l.contains("failed to load config") {
        Some("传输配置无效")
    } else {
        None
    }
}
pub type Report = Arc<Mutex<Option<&'static str>>>;
fn listen<Rd: Read + Send + 'static>(rd: Rd, r: Report) {
    thread::spawn(move || {
        for line in BufReader::new(rd).lines().map_while(Result::ok) {
            if let Some(reason) = classify(&line) {
                let mut value = r.lock().unwrap();
                if value.is_none() || value.as_deref() == Some("连接超时") {
                    *value = Some(reason)
                }
            }
        }
    });
}
pub struct Sidecar {
    pub child: Child,
    _job: Job,
    pub version: String,
}
impl Drop for Sidecar {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn ready(port: u16) -> bool {
    let Ok(mut stream) = local_stream(port) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let mut result = [0u8; 2];
    stream.write_all(&[5, 1, 2]).is_ok()
        && stream.read_exact(&mut result).is_ok()
        && result == [5, 2]
}
pub fn attach(cfg: &mut V, report: Report) -> R<Option<Sidecar>> {
    let ipv6 = cfg["ipv6"] != false;
    let avoid = [
        cfg["mixed-port"].as_u64().unwrap_or(0) as u16,
        s(cfg, "external-controller")
            .rsplit(':')
            .next()
            .and_then(|x| x.parse().ok())
            .unwrap_or(0),
    ];
    let mut sockets = vec![];
    let mut ports = vec![];
    let mut inbounds = vec![];
    let mut outbounds = vec![json!({"tag":"reject","protocol":"blackhole"})];
    let mut rules = vec![];
    for n in cfg["proxies"].as_array_mut().ok_or("缺少节点")? {
        let use_xray = n["use-xray"] == true;
        n.as_object_mut().unwrap().remove("use-xray");
        if !use_xray || n["type"] != "vless" {
            for k in ["spider-x", "mldsa65-verify"] {
                n.as_object_mut().unwrap().remove(k);
            }
            continue;
        }
        let id = s(n, "name").to_owned();
        let tag = format!("in-{id}");
        let port = loop {
            let l = TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
            let p = l.local_addr().map_err(err)?.port();
            sockets.push(l);
            if !avoid.contains(&p) {
                break p;
            }
        };
        let password = uuid::Uuid::new_v4().simple().to_string();
        let udp = n["udp"] == true;
        inbounds.push(json!({"tag":tag,"listen":"127.0.0.1","port":port,"protocol":"socks","settings":{"auth":"password","accounts":[{"user":"nexus","pass":password}],"udp":udp,"ip":"127.0.0.1"}}));
        outbounds.push(outbound(n, ipv6)?);
        rules.push(json!({"type":"field","inboundTag":[tag],"outboundTag":id}));
        *n = json!({"name":id,"type":"socks5","server":"127.0.0.1","port":port,"username":"nexus","password":password,"udp":udp});
        ports.push(port);
    }
    if ports.is_empty() {
        return Ok(None);
    }
    let payload = json!({"policy":{"levels":{"0":{"connIdle":1800}}},"log":{"loglevel":"info","access":"none"},"inbounds":inbounds,"outbounds":outbounds,"routing":{"domainStrategy":"AsIs","rules":rules}});
    let (exe, version) = Kind::Xray.resolve()?;
    drop(sockets);
    let mut child = Command::new(exe)
        .args(["run", "-format", "json", "-config", "stdin:"])
        .current_dir(dir())
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let job = bind(&child).map_err(|e| {
        let _ = child.kill();
        e
    })?;
    let mut side = Sidecar {
        child,
        _job: job,
        version,
    };
    listen(side.child.stdout.take().unwrap(), report.clone());
    listen(side.child.stderr.take().unwrap(), report.clone());
    side.child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .map_err(err)?;
    let until = std::time::Instant::now() + Duration::from_secs(6);
    while std::time::Instant::now() < until {
        thread::sleep(Duration::from_millis(12));
        if side.child.try_wait().map_err(err)?.is_some() {
            break;
        }
        if ready(ports[0]) && (ports.len() == 1 || ready(*ports.last().unwrap())) {
            return Ok(Some(side));
        }
    }
    let reason = report.lock().unwrap().unwrap_or("配置或本地监听异常");
    Err(format!(
        "Xray 启动失败：{reason}。可在设置切换为纯 Mihomo 后重试。"
    ))
}
