use crate::{kernels::Kind, platform::*, xray};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::{json, Value as V};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
pub const PING: &str = "https://www.gstatic.com/generate_204";
fn free_port() -> R<u16> {
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|s| s.local_addr())
        .map(|a| a.port())
        .map_err(err)
}
fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn config(v: &V, ctl: u16, port: u16, secret: &str, probe: bool) -> R<V> {
    let mut nodes = v["nodes"].as_array().cloned().ok_or("缺少节点")?;
    if nodes.is_empty() || nodes.len() > 3000 {
        return Err("请选择 1–3000 个节点".into());
    }
    let ipv6 = v["ipv6"] != false;
    let real = probe && v["realDelay"] == true;
    let speed = probe && (real || v["bandwidth"] == true);
    let mut ids = vec![];
    for n in &mut nodes {
        let id = text(n, "name").to_owned();
        if !id.starts_with("n-")
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            || !matches!(
                text(n, "type"),
                "socks5" | "http" | "ss" | "vmess" | "vless" | "trojan" | "hysteria2" | "tuic"
            )
        {
            return Err("节点格式不正确".into());
        }
        ids.push(id);
        for k in [
            "dialer-proxy",
            "interface-name",
            "routing-mark",
            "certificate",
            "private-key",
            "ca",
            "ca-str",
            "skip-cert-verify",
        ] {
            n.as_object_mut().unwrap().remove(k);
        }
        if let Some(o) = n
            .pointer_mut("/xhttp-opts/download-settings")
            .and_then(V::as_object_mut)
        {
            for k in [
                "skip-cert-verify",
                "certificate",
                "private-key",
                "ca",
                "ca-str",
            ] {
                o.remove(k);
            }
        }
        if text(n, "type") == "hysteria2" {
            let address = text(n, "server").parse::<std::net::IpAddr>();
            if let Ok(a) = address {
                n["ip-version"] = json!(if a.is_ipv6() { "ipv6" } else { "ipv4" });
            }
            if let Some(mtu) = n.get("udp-mtu") {
                if !mtu.as_u64().is_some_and(|v| (512..=9000).contains(&v)) {
                    return Err("HY2 UDP MTU 范围 512–9000".into());
                }
            }
        }
        if !ipv6 {
            if text(n, "server").contains(':')
                || n.pointer("/xhttp-opts/download-settings/server")
                    .and_then(V::as_str)
                    .is_some_and(|s| s.contains(':'))
            {
                return Err("该节点需要开启 IPv6".into());
            }
            n["ip-version"] = json!("ipv4");
        }
    }
    let mut rules: Vec<String> = vec![
        "IP-CIDR,127.0.0.0/8,DIRECT,no-resolve".into(),
        "IP-CIDR6,::1/128,DIRECT,no-resolve".into(),
    ];
    if !probe {
        for ip in [
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "169.254.0.0/16",
            "100.64.0.0/10",
            "224.0.0.0/4",
            "255.255.255.255/32",
            "ff00::/8",
            "fc00::/7",
            "fe80::/10",
        ] {
            let kind = if ip.contains(':') { "IP-CIDR6" } else { "IP-CIDR" };
            rules.push(format!("{kind},{ip},DIRECT,no-resolve"))
        }
        rules.push("DOMAIN-SUFFIX,local,DIRECT".into());
        rules.push("DOMAIN-SUFFIX,localhost,DIRECT".into());
        rules.push("DOMAIN-SUFFIX,lan,DIRECT".into());
    }
    if !probe && text(v, "mode") == "rule" {
        if let Some(list) = v["rules"].as_array() {
            for r in list {
                if r["enabled"] == false {
                    continue;
                }
                let (kind, val, target) = (text(r, "kind"), text(r, "value"), text(r, "target"));
                if !matches!(
                    kind,
                    "PROCESS-NAME"
                        | "DOMAIN-SUFFIX"
                        | "DOMAIN"
                        | "IP-CIDR"
                        | "DOMAIN-KEYWORD"
                        | "DST-PORT"
                        | "NETWORK"
                ) || val.is_empty()
                    || val.contains([',', '\r', '\n'])
                    || (!matches!(target, "DIRECT" | "REJECT" | "NEXUS")
                        && !ids.iter().any(|n| n == target))
                {
                    return Err(format!("分流规则无效或目标节点不存在：{val}"));
                }
                let kind = if kind == "IP-CIDR" && val.contains(':') { "IP-CIDR6" } else { kind };
                rules.push(format!("{kind},{val},{target}"))
            }
        }
    }
    // User rules remain authoritative. AI endpoints precede automatic geographic rules.
    let ai_target = text(v, "aiTarget");
    let backup = text(v, "aiBackup");
    let use_backup = !probe && !backup.is_empty();
    if use_backup
        && (ai_target == backup
            || !ids.iter().any(|n| n == backup)
            || !ids.iter().any(|n| n == ai_target))
    {
        return Err("AI 主备线路必须是两个不同的可用节点".into());
    }
    let ai_dest = if use_backup { "AI-FAILOVER" } else { ai_target };
    if !probe && !ai_target.is_empty() && (text(v, "mode") == "rule" || ai_target != "NEXUS") {
        if ai_target != "NEXUS" && !ids.iter().any(|n| n == ai_target) {
            return Err("AI 固定线路不可用，请在分流规则中重选".into());
        }
        for suffix in crate::ai::SUFFIXES {
            rules.push(format!("DOMAIN-SUFFIX,{suffix},{ai_dest}"))
        }
    }
    let mut pick = vec![text(v, "selected").to_string()];
    if !ids.contains(&pick[0]) {
        return Err("请选择节点".into());
    }
    let policy = if probe { "select" } else { text(v, "policy") };
    if !probe || speed {
        for i in &ids {
            if *i != pick[0] {
                pick.push(i.clone())
            }
        }
    }
    let mut group = json!({"name":"NEXUS","type":policy,"proxies":pick});
    if policy != "select" {
        group["url"] = json!(PING);
        group["interval"] = json!(v["interval"]
            .as_u64()
            .filter(|v| (30..=600).contains(v))
            .unwrap_or(120));
        group["lazy"] = json!(true);
        group["tolerance"] = json!(v["tolerance"].as_u64().filter(|v| *v <= 500).unwrap_or(60));
        group["timeout"] = json!(8000);
        group["expected-status"] = json!("204");
    }
    let default_action = if !probe && text(v, "mode") == "rule" && text(v, "unmatched") == "DIRECT"
    {
        "DIRECT"
    } else {
        "NEXUS"
    };
    // Each concurrent probe uses a distinct authenticated identity, never the live selector.
    if real {
        for id in &ids {
            rules.push(format!("IN-USER,{id},{id}"));
        }
        rules.push("IN-USER,nexus,NEXUS".into());
        rules.push("MATCH,REJECT".into());
    } else {
        rules.push(format!("MATCH,{default_action}"));
    }
    let mut cfg = json!({"mode":"rule","log-level":"warning","allow-lan":false,"bind-address":"127.0.0.1","mixed-port":port,"external-controller":format!("127.0.0.1:{ctl}"),"secret":secret,"proxies":nodes,"proxy-groups":[group],"rules":rules,"profile":{"store-selected":false,"store-fake-ip":false},"ipv6":ipv6,"find-process-mode":"strict"});
    cfg["unified-delay"] = json!(true);
    if !probe {
        if use_backup {
            let host = crate::ai::site(text(v, "aiHealth")).ok_or("AI 健康检查入口无效")?;
            let groups = cfg["proxy-groups"].as_array_mut().ok_or("代理组不可用")?;
            groups.push(json!({"name":"AI-FAILOVER","type":"fallback","proxies":[ai_target,backup],
              "url":format!("https://{host}/"),"expected-status":"200-399","interval":120,"timeout":8000,"lazy":false,"max-failed-times":3}));
        }
        // Racing every DNS answer can multiply connection attempts for CDN assets.
        // Keep dual-stack support independent from full TCP fan-out.
        cfg["tcp-concurrent"] = json!(v["tcpRace"] == true);
        cfg["disable-keep-alive"] = json!(false);
        cfg["keep-alive-idle"] = json!(30);
        cfg["keep-alive-interval"] = json!(15);
    }
    if speed {
        let mut users = vec![format!("nexus:{secret}")];
        if real {
            users.extend(ids.iter().map(|id| format!("{id}:{secret}")));
        }
        cfg["authentication"] = json!(users);
        cfg["skip-auth-prefixes"] = json!([]);
    }
    Ok(cfg)
}
#[derive(Clone)]
pub struct Api {
    base: String,
    key: String,
    http: Client,
    report: xray::Report,
    single: bool,
    real_port: Option<u16>,
    events: crate::ai::Events,
    traffic: Arc<Mutex<Traffic>>,
    manual: Option<Arc<Mutex<String>>>,
}
fn timed_request(client: &Client, url: &str) -> R<(u64, Option<std::net::SocketAddr>)> {
    let request = client
        .get(url)
        .header("Cache-Control", "no-store, no-cache")
        .timeout(Duration::from_secs(8));
    let start = std::time::Instant::now();
    let response = request.send().map_err(|e| {
        if e.is_timeout() {
            "超时"
        } else if e.is_connect() {
            "连接或 TLS 失败"
        } else {
            "响应异常"
        }
    })?;
    let ms = start.elapsed().as_millis().max(1) as u64;
    if response.status().as_u16() != 204 {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let socket = response
        .extensions()
        .get::<hyper_util::client::legacy::connect::HttpInfo>()
        .map(|info| info.local_addr());
    Ok((ms, socket))
}
// Never report a new CONNECT/TLS handshake as a reused-connection request.
fn measure_requests(client: &Client, url: &str) -> R<V> {
    let unique=format!("{url}?nx={}",uuid::Uuid::new_v4().simple());
    let (cold, socket) = timed_request(client, &unique)?;
    let mut samples = Vec::new();
    let mut reason = "连接未复用".to_string();
    if socket.is_some() {
        for _ in 0..3 {
            match timed_request(client, url) {
                Ok((ms, addr)) if addr == socket => samples.push(ms),
                Ok(_) => break,
                Err(e) => {
                    reason = e;
                    break;
                }
            }
        }
    }
    let steady = samples.len() == 3;
    let median = if steady {
        let mut sorted = samples.clone();
        sorted.sort_unstable();
        sorted[1]
    } else {
        cold
    };
    Ok(json!({"ms":cold,"median":median,"cold":cold,"warm":samples,"fallback":if steady{None}else{Some(reason)}}))
}
impl Api {
    fn req(&self, path: &str) -> RequestBuilder {
        self.http
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }
    fn flush_dns(&self) {
        // A previously resolved CDN address must not outlive a routing-policy change.
        let _ = self.http.post(format!("{}/cache/dns/flush",self.base))
            .bearer_auth(&self.key).json(&json!({})).send();
    }
    pub fn get(&self, path: &str) -> R<V> {
        self.req(path)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| "内核暂时无响应".into())
    }
    fn select(&self, id: &str) -> R<()> {
        self.http
            .put(format!("{}/proxies/NEXUS", self.base))
            .bearer_auth(&self.key)
            .json(&json!({"name":id}))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| "切换失败，请断开后重连")?;
        Ok(())
    }
    pub fn select_live(&self, id: &str) -> R<()> {
        let current = || self.summary::<Choice>("/proxies/NEXUS").map(|g| g.now);
        let before = current()?;
        if let Some(name)=&self.manual { *name.lock().unwrap()=before.clone(); }
        if before == id {
            return Ok(());
        }
        // A PUT may take effect even if its response times out.
        let _ = self.select(id);
        match current() {
            Ok(now) if now == id => {
                if let Some(name)=&self.manual { *name.lock().unwrap()=now; }
                self.flush_dns();
                return Ok(());
            },
            Ok(now) if now == before => return Err("切换未生效，仍使用原节点".into()),
            _ => {}
        }
        let _ = self.select(&before);
        if current() == Ok(before) {
            Err("未确认切换，已恢复原节点".into())
        } else {
            Err("无法确认当前节点，请断开后重连".into())
        }
    }
    pub fn delay(&self,id:&str)->V {self.delay_to(id,PING)}
    fn delay_to(&self, id: &str, target:&str) -> V {
        if id != "NEXUS"
            && (!id.starts_with("n-") || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        {
            return json!({"ms":0,"reason":"节点错误"});
        }
        if self.single {
            *self.report.lock().unwrap() = None
        }
        if let Some(port) = self.real_port {
            let result = self
                .proxy_client(id, port)
                .and_then(|client| {
                    if self.single {return measure_requests(&client,target);}
                    let url=format!("{target}?nx={}",uuid::Uuid::new_v4().simple());
                    timed_request(&client,&url).map(|(ms,_)|json!({"ms":ms}))
                });
            return match result {
                Ok(row) => row,
                Err(reason) => {
                    if self.single {
                        if let Some(detail) = *self.report.lock().unwrap() {
                            return json!({"ms":0,"reason":detail});
                        }
                    }
                    json!({"ms":0,"reason":reason})
                }
            };
        }
        let result = self
            .req(&format!("/proxies/{id}/delay"))
            .query(&[("timeout", "8000"), ("url", target), ("expected", "204")])
            .timeout(Duration::from_secs(10))
            .send();
        let reason = match result {
            Ok(res) if res.status().is_success() => {
                if let Ok(body) = res.json::<V>() {
                    if let Some(ms) = body["delay"].as_u64().filter(|v| *v > 0) {
                        return json!({"ms":ms});
                    }
                }
                "无有效响应"
            }
            Ok(res) if res.status().as_u16() == 504 => "超时",
            Ok(res) if res.status().as_u16() == 503 => "连接失败",
            Ok(_) => "检测失败",
            Err(e) if e.is_timeout() => "检测超时",
            Err(_) => "内核无响应",
        };
        if self.single {
            thread::sleep(Duration::from_millis(120));
            if let Some(detail) = *self.report.lock().unwrap() {
                return json!({"ms":0,"reason":detail});
            }
        }
        json!({"ms":0,"reason":reason})
    }
    fn routed(&self, id: &str, port: u16) -> R<Client> {
        if port == 0 || !id.starts_with("n-") {
            return Err("测速未启动".into());
        }
        self.select(id)?;
        if self.get("/proxies/NEXUS")?["now"] != id {
            return Err("测速线路选择失败".into());
        }
        self.proxy_client("nexus", port)
    }
    fn proxy_client(&self, user: &str, port: u16) -> R<Client> {
        // 独立的本机端口及 HTTP 客户端，不切换主线路，不复用上个节点的连接。
        let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))
            .map_err(|_| "测速代理配置错误")?
            .basic_auth(user, &self.key);
        let client = Client::builder()
            .no_proxy()
            .proxy(proxy)
            .redirect(reqwest::redirect::Policy::none())
            .no_gzip()
            .timeout(Duration::from_secs(24))
            .build()
            .map_err(|_| "测速初始化失败")?;
        Ok(client)
    }
    pub fn flag(&self, id: &str, port: u16) -> R<V> {
        crate::exit_ip::region(self.routed(id, port)?)
    }
    pub fn location(
        &self,
        id: &str,
        port: u16,
        extra: bool,
        sink: &tauri::ipc::Channel<V>,
    ) -> R<V> {
        crate::exit_ip::lookup(self.routed(id, port)?, extra, sink)
    }
    pub fn single_delay(&self, id: &str, port: u16, hy2: bool) -> V {
        let mut result = self.delay(id);
        if result["ms"] != 0 || !hy2 || port == 0 {return result;}
        // Do not turn an authenticated HTTP request into a kernel delay or vice versa.
        let mut alt=self.delay_to(id,"https://cp.cloudflare.com/generate_204");
        if alt["ms"]!=0 {alt["alternate"]=json!(true);return alt;}
        if let Some(detail)=*self.report.lock().unwrap(){result["reason"]=json!(detail);}
        result
    }
    pub fn bandwidth(&self, id: &str, port: u16, mb: u64, meter: &Meter) -> R<u64> {
        if !(1..=500).contains(&mb) {
            return Err("下载量应为 1–500 MB".into());
        }
        let client = self.routed(id, port)?;
        let total = mb * 1_000_000;
        let mut buf = [0u8; 65536];
        let mut got = 0u64;
        let mut first = 0;
        let mut start = std::time::Instant::now();
        meter.bytes.store(0, Ordering::Relaxed);
        while got < total {
            meter.check()?;
            let limit = (total - got).min(8_000_000);
            let mut response = client
                .get(format!("https://speed.cloudflare.com/__down?bytes={limit}"))
                .timeout(Duration::from_secs(90))
                .header("Accept-Encoding", "identity")
                .header("Cache-Control", "no-cache")
                .send()
                .map_err(|_| "Cloudflare 测速站不可达或超时")?;
            if response.status().as_u16() != 200
                || response.content_length().is_some_and(|len| len != limit)
                || response
                    .headers()
                    .get("content-type")
                    .and_then(|s| s.to_str().ok())
                    .is_some_and(|s| s.contains("html") || s.contains("json"))
            {
                return Err("Cloudflare 未返回测速数据".into());
            }
            let end = got + limit;
            while got < end {
                meter.check()?;
                let take = (end - got).min(buf.len() as u64) as usize;
                let n = response
                    .read(&mut buf[..take])
                    .map_err(|_| "测速连接中断")? as u64;
                if n == 0 {
                    return Err("测速响应提前结束".into());
                }
                if got == 0 {
                    first = n;
                    start = std::time::Instant::now();
                }
                got += n;
                meter.bytes.store(got, Ordering::Relaxed);
            }
        }
        meter.check()?;
        Ok(((got - first) as f64 / start.elapsed().as_secs_f64().max(0.001)) as u64)
    }
}
#[derive(Default)]
pub struct Meter {
    pub stop: AtomicBool,
    pub bytes: AtomicU64,
}
impl Meter {
    fn check(&self) -> R<()> {
        if self.stop.load(Ordering::Relaxed) {
            Err("已取消".into())
        } else {
            Ok(())
        }
    }
}
pub struct Engine {
    pub child: Child,
    pub xray: Option<xray::Sidecar>,
    version: String,
    pub api: Api,
    pub port: u16,
    pub system: bool,
    _job: Job,
    _folder: RunFolder,
    rule_rev: String,
    providers: Vec<(String, usize)>,
    has_backup: bool,
    alternate_error: Option<String>,
    world_gate: Option<usize>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
// Clean up even if writing the rules, spawning Mihomo or binding its job fails.
struct RunFolder(std::path::PathBuf);
impl Drop for RunFolder {
    fn drop(&mut self) {
        for n in [
            "cache.db",
            "cache.db-shm",
            "cache.db-wal",
        ].into_iter().map(String::from).chain(crate::rules::filenames()) {
            let _ = fs::remove_file(self.0.join(n));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
impl Engine {
    pub fn start(v: &V, probe: bool) -> R<Self> {
        let port = if probe {
            if v["bandwidth"] == true || v["realDelay"] == true {
                free_port()?
            } else {
                0
            }
        } else {
            v["port"]
                .as_u64()
                .filter(|p| (1024..=65535).contains(p))
                .ok_or("端口范围 1024–65535")? as u16
        };
        let mut ctl = free_port()?;
        for _ in 0..8 {
            if ctl != port { break; }
            ctl = free_port()?;
        }
        if port == ctl || (!probe && TcpListener::bind(("127.0.0.1", port)).is_err()) {
            return Err(format!("本地端口 {port} 已被占用，请在设置中更换"));
        }
        let key = uuid::Uuid::new_v4().simple().to_string();
        let mut cfg = config(v, ctl, port, &key, probe)?;
        let report = xray::Report::default();
        let hy2 = cfg["proxies"][0]["type"] == "hysteria2";
        let single = cfg["proxies"].as_array().is_some_and(|arr| arr.len() == 1);
        // Validate and load the two binaries concurrently, before opening the main port.
        let (xray, (exe, version)) = if cfg["proxies"]
            .as_array()
            .is_some_and(|a| a.iter().any(|n| n["use-xray"] == true))
        {
            thread::scope(|scope| -> R<_> {
                let core = scope.spawn(|| Kind::Mihomo.resolve());
                let side = xray::attach(&mut cfg, report.clone())?;
                Ok((side, core.join().map_err(|_| "内核加载中断")??))
            })?
        } else {
            (
                xray::attach(&mut cfg, report.clone())?,
                Kind::Mihomo.resolve()?,
            )
        };
        let events = crate::ai::Events::default();
        let http = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_millis(150))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_millis(1200))
            .build()
            .map_err(|_| "网络初始化失败")?;
        let api = Api {
            base: format!("http://127.0.0.1:{ctl}"),
            key,
            http,
            report: report.clone(),
            single,
            real_port: (probe && v["realDelay"] == true).then_some(port),
            events: events.clone(),
            traffic: Arc::default(),
            manual: (!probe && v["policy"]=="select").then(|| Arc::new(Mutex::new(text(v,"selected").to_owned()))),
        };
        let path = dir().join(uuid::Uuid::new_v4().simple().to_string());
        fs::create_dir_all(dir()).map_err(err)?;
        fs::create_dir(&path).map_err(err)?;
        let folder = RunFolder(path);
        let initial_rule = v["mode"] == "rule";
        let mut alternate_error = None;
        let (rule_rev, providers) = if probe {
            crate::rules::Mounted::default()
        } else {
            // Build both tables once; verified gates switch only new connections.
            let mut other = v.clone();
            other["mode"] = json!(if initial_rule { "all" } else { "rule" });
            let alt = match config(&other, ctl, port, &api.key, false) {
                Ok(mut c) => c["rules"].take(),
                Err(reason) => {
                    alternate_error = Some(reason);
                    V::Null
                }
            };
            crate::rules::configure(&mut cfg, &folder.0, v, alt)?
        };
        let switchable = cfg["sub-rules"].is_object();
        if !switchable && !probe && v["mode"] == "direct" {
            return Err("无法加载直连模式，请检查自定义规则和目标节点".into());
        }
        let world_gate = cfg["rules"].as_array().and_then(|rows| {
            rows.windows(3).position(|w| (w[0] == "RULE-SET,World-Domain,NEXUS" || w[0] == "RULE-SET,World-Extra,NEXUS")
                && w[1] == "MATCH,DIRECT" && w[2] == "RULE-SET,CN-IP,DIRECT").map(|i| i + 1)
        });
        let mut child = Command::new(exe)
            .arg("-d")
            .arg(&folder.0)
            .args(["-f", "-"])
            .env_remove("CLASH_CONFIG_STRING")
            .env_remove("CLASH_EXTERNAL_CONTROLLER")
            .current_dir(&folder.0)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        let job = bind(&child).map_err(|e| {
            let _ = child.kill();
            e
        })?;
        let mut e = Engine {
            child,
            xray,
            version,
            api,
            port,
            system: !probe && v["system"] == true,
            _job: job,
            _folder: folder,
            rule_rev,
            providers,
            alternate_error,
            world_gate,
            has_backup: !probe && !text(v, "aiBackup").is_empty(),
        };
        let issue = Arc::new(Mutex::new(String::new()));
        let msg = issue.clone();
        let out = e.child.stdout.take().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if !probe {
                    events.observe(&line);
                }
                if single {
                    let why = if hy2 {
                        let l = line.to_ascii_lowercase();
                        if l.contains("authenticat")
                            && (l.contains("failed") || l.contains("reject"))
                            || l.contains("auth status")
                        {
                            Some("HY2 认证失败")
                        } else if l.contains("fingerprint")
                            && (l.contains("mismatch") || l.contains("not match"))
                        {
                            Some("证书指纹不符")
                        } else if l.contains("unreachable") || l.contains("no route to host") {
                            Some("网络不可达")
                        } else if l.contains("no recent network activity")
                            || l.contains("timeout: no recent")
                        {
                            Some("QUIC 超时")
                        } else {
                            xray::classify(&line)
                        }
                    } else {
                        xray::classify(&line)
                    };
                    if let Some(why) = why {
                        report.lock().unwrap().get_or_insert(why);
                    }
                }
                if line.contains("level=fatal") || line.contains("level=error") {
                    let mut reason = "内核拒绝了配置，请检查节点参数或分流规则".to_string();
                    if let Some((_, tail)) = line.split_once("proxy ") {
                        let num = tail
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect::<String>();
                        if let Ok(n) = num.parse::<usize>() {
                            reason = format!(
                                "第 {} 个节点配置无效，请检查协议或密钥",
                                n.saturating_add(1)
                            )
                        }
                    }
                    *msg.lock().unwrap() = reason;
                }
            }
        });
        e.child
            .stdin
            .take()
            .unwrap()
            .write_all(cfg.to_string().as_bytes())
            .map_err(err)?;
        let until = std::time::Instant::now() + Duration::from_secs(6);
        while std::time::Instant::now() < until {
            thread::sleep(Duration::from_millis(12));
            if e.child.try_wait().map_err(err)?.is_some() {
                break;
            }
            if local_stream(ctl).is_ok() && e.api.get("/version").is_ok()
                && (port == 0 || local_stream(port).is_ok())
            {
                if !issue.lock().unwrap().is_empty() {
                    break;
                }
                if !e.providers.is_empty() {
                    let status=e.api.get("/providers/rules")?;
                    if let Some((name,n))=e.providers.iter().find(|(name,n)|
                        status["providers"][name]["ruleCount"].as_u64()!=Some(*n as u64)
                    ) {
                        if std::time::Instant::now()+Duration::from_millis(100)>=until {
                            let got=&status["providers"][name]["ruleCount"];
                            return Err(format!("{name} 未就绪：预期 {n}，内核 {got}，未接管系统代理"));
                        }
                        thread::sleep(Duration::from_millis(40));
                        continue;
                    }
                }
                if switchable {
                    // The controller can start accepting requests before the routes are installed.
                    let routes = e.api.get("/rules")?;
                    if routes["rules"].as_array().is_none_or(Vec::is_empty) { continue; }
                    e.apply_mode(text(v, "mode"), world_gate.map(|_| {
                        v["worldList"] == true && v["unmatched"] == "DIRECT"
                    }), routes)?;
                }
                if !probe && e.api.manual.is_some() && e.api.summary::<Choice>("/proxies/NEXUS")?.now!=v["selected"] {
                    return Err("内核选中节点不一致，未接管系统代理".into());
                }
                return Ok(e);
            }
        }
        let why = issue.lock().unwrap().clone();
        Err(if why.is_empty() {
            "内核启动失败，请检查配置和端口".into()
        } else {
            why
        })
    }
    pub fn reload(&mut self, pack: &crate::rules::Pack) -> R<(usize,usize)> {
        if self.providers.is_empty() { return Ok((0,0)); }
        let before = self.api.get("/providers/rules")?;
        let mut changed = Vec::new();
        for (name, _) in &self.providers {
            let (file, bytes, count) = pack.file(name)?;
            let path = self._folder.0.join(file);
            let current = &before["providers"][name];
            let identical = fs::read(&path).is_ok_and(|old| old == bytes);
            if identical && current["ruleCount"].as_u64() == Some(count as u64) {
                continue;
            }
            // Never expose a truncated MRS to Mihomo's file watcher.
            write_file(&path, bytes).map_err(|why| format!("{name} 写入失败：{why}"))?;
            self.api.http.put(format!("{}/providers/rules/{name}",self.api.base))
                .bearer_auth(&self.api.key).json(&json!({})).send()
                .and_then(|r|r.error_for_status()).map_err(|_|format!("{name} 热加载失败"))?;
            changed.push(name.as_str());
        }
        // File watchers can publish changes asynchronously. Require both the
        // expected count and a fresh generation for a replaced same-size list.
        let deadline = std::time::Instant::now()+Duration::from_millis(1600);
        loop {
            let after = self.api.get("/providers/rules")?;
            let mut error = None;
            for (name, _) in &self.providers {
                let expected = pack.file(name)?.2;
                let item = &after["providers"][name];
                let actual = &item["ruleCount"];
                if actual.as_u64() != Some(expected as u64) {
                    error = Some(format!("{name}：预期 {expected} 条，内核回读 {actual}"));
                    break;
                }
                let prior = &before["providers"][name];
                if changed.contains(&name.as_str()) && prior["ruleCount"] == *actual
                    && prior["updatedAt"].is_string() && prior["updatedAt"] == item["updatedAt"] {
                    error = Some(format!("{name} 条数相同，但内核未确认新文件"));
                    break;
                }
            }
            let Some(reason) = error else { break };
            if std::time::Instant::now() >= deadline { return Err(reason); }
            thread::sleep(Duration::from_millis(80));
        }
        if !changed.is_empty() { self.api.flush_dns(); }
        let changed_count = changed.len();
        for (name,count) in &mut self.providers { *count = pack.file(name)?.2; }
        self.rule_rev=pack.rev.clone();
        Ok((self.providers.len(), changed_count))
    }
    pub fn rule_counts(&self) -> V {
        self.providers.iter().map(|(name,n)| (name.clone(),json!(n))).collect()
    }
    pub fn switch_mode(&self, mode: &str, world: Option<bool>) -> R<()> {
        self.apply_mode(mode, world, self.api.get("/rules")?)
    }
    fn apply_mode(&self, mode: &str, world: Option<bool>, rows: V) -> R<()> {
        if !matches!(mode, "all" | "rule" | "direct") || (world.is_some() && self.world_gate.is_none()) {
            return Err("当前未加载此分流策略，请断开后选择预设".into());
        }
        if let Some(why) = &self.alternate_error {
            return Err(why.clone());
        }
        let gates = |rows: V| -> R<V> {
            let mut state = json!({});
            let mut read_gate = |i: usize, kind: &str, target: &str| -> R<()> {
                let r = &rows["rules"][i];
                if r["index"] != i || r["type"] != kind || r["proxy"] != target
                    || !r["extra"]["disabled"].is_boolean() {
                    return Err("内核分流开关与配置不一致，请断开后重连".into());
                }
                state[i.to_string()] = r["extra"]["disabled"].clone();
                Ok(())
            };
            read_gate(0, "SubRules", "NX-START")?;
            read_gate(1, "SubRules", "NX-LOCAL")?;
            if let Some(i) = self.world_gate {
                if !matches!(rows["rules"][i-1]["payload"].as_str(), Some("World-Domain" | "World-Extra")) {
                    return Err("内核未确认境外名单位置，请断开后重连".into());
                }
                read_gate(i, "Match", "DIRECT")?;
            }
            Ok(state)
        };
        let before = gates(rows)?;
        let read = || self.api.get("/rules").and_then(gates);
        let mut after = before.clone();
        after["0"] = json!(mode != "all");
        after["1"] = json!(mode != "direct");
        if let (Some(i), Some(enabled)) = (self.world_gate, world) {
            after[i.to_string()] = json!(!enabled);
        }
        if before == after { return Ok(()); }
        let set = |switches: &V| {
            self.api.http.patch(format!("{}/rules/disable", self.api.base))
                .bearer_auth(&self.api.key)
                .json(switches).send().and_then(|r| r.error_for_status()).is_ok()
        };
        if set(&after) && read().as_ref() == Ok(&after) {
            self.api.flush_dns();
            return Ok(());
        }
        set(&before);
        if read() == Ok(before) {
            Err("内核未确认切换，已保留原模式".into())
        } else {
            Err("无法确认路由模式，请断开后重连".into())
        }
    }
    pub fn reader(&self) -> Snapshot {
        Snapshot {
            api: self.api.clone(),
            version: self.version.clone(),
            xray: self.xray.as_ref().map(|x| x.version.clone()),
            port: self.port,
            rule_rev: self.rule_rev.clone(),
            has_backup: self.has_backup,
        }
    }
}
pub struct Snapshot {
    api: Api,
    version: String,
    xray: Option<String>,
    port: u16,
    rule_rev: String,
    has_backup: bool,
}
#[derive(Default)]
struct Traffic {
    last_use: Option<std::time::Instant>,
    reader: bool,
    sample: Option<(std::time::Instant, TrafficSample)>,
}
#[derive(serde::Deserialize,Clone,Copy)]
#[serde(rename_all="camelCase")]
struct TrafficSample { down_total:u64, up_total:u64, down:u64, up:u64 }

impl Api {
    // Only the overview needs continuous counters. Do not serialize every live
    // connection every second. Drop the stream when hidden, stopped or stale.
    fn traffic(&self) -> Option<TrafficSample> {
        let mut state=self.traffic.lock().ok()?;
        state.last_use=Some(std::time::Instant::now());
        if !state.reader {
            let weak=Arc::downgrade(&self.traffic);
            let req=self.req("/traffic").timeout(Duration::from_secs(300));
            state.reader=thread::Builder::new().name("traffic".into()).spawn(move||{
                if let Ok(response)=req.send().and_then(|r|r.error_for_status()) {
                    let mut buf=BufReader::new(response);
                    loop {
                        let mut line=String::new();
                        if !matches!(Read::by_ref(&mut buf).take(4096).read_line(&mut line),Ok(1..)){break;}
                        let Ok(row)=serde_json::from_str::<TrafficSample>(&line) else { break; };
                        let Some(shared)=weak.upgrade() else{return;};
                        let Ok(mut latest)=shared.lock() else{return;};
                        if latest.last_use.is_none_or(|t|t.elapsed()>Duration::from_secs(4)){break;}
                        latest.sample=Some((std::time::Instant::now(),row));
                    }
                }
                if let Some(shared)=weak.upgrade(){if let Ok(mut s)=shared.lock(){s.reader=false;}}
            }).is_ok();
        }
        state.sample.filter(|(t,_)|t.elapsed()<Duration::from_millis(2300)).map(|(_,s)|s)
    }
}

#[derive(serde::Deserialize)]
struct Totals {
    #[serde(rename = "downloadTotal")]
    down: u64,
    #[serde(rename = "uploadTotal")]
    up: u64,
}
#[derive(serde::Deserialize)]
struct Choice {
    now: String,
}
impl Api {
    fn summary<T: serde::de::DeserializeOwned>(&self, path: &str) -> R<T> {
        self.req(path)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json::<T>())
            .map_err(|_| "内核暂时无响应".into())
    }
}
impl Snapshot {
    // Match the *same* CONNECT by loopback source port while TLS is still open.
    // Do not confuse a simultaneous browser request to the same host with ours.
    fn route_sample(&self, tls: &native_tls::TlsConnector, host: &str) -> R<V> {
        let mut s = std::net::TcpStream::connect_timeout(
            &([127,0,0,1],self.port).into(), Duration::from_secs(1)
        ).map_err(|_| "本地代理端口不可用")?;
        let local = s.local_addr().map_err(err)?.port().to_string();
        s.set_read_timeout(Some(Duration::from_secs(7))).map_err(err)?;
        s.set_write_timeout(Some(Duration::from_secs(4))).map_err(err)?;
        let start = std::time::Instant::now();
        write!(s,"CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n").map_err(err)?;
        let mut header = Vec::new();
        for b in Read::by_ref(&mut s).take(8192).bytes() {
            header.push(b.map_err(|_| "代理应答超时或中断")?);
            if header.ends_with(b"\r\n\r\n") { break; }
        }
        if !header.ends_with(b"\r\n\r\n") || !matches!(header.get(9..12), Some(b"200")) {
            return Err("代理未建立隧道".into());
        }
        let stream = tls.connect(host, s);
        let ms = start.elapsed().as_millis();
        let mut row = json!({"host":host});
        if let Ok(live) = self.api.get("/connections") {
            if let Some(x) = live["connections"].as_array().and_then(|all| all.iter().find(|x|{
                let m=&x["metadata"];
                (m["sourcePort"]==local || m["sourcePort"].as_u64().is_some_and(|v|v.to_string()==local))
                    && m["network"]=="tcp" && m["host"]==host
            })) {
                let via = x["chains"][0].as_str().unwrap_or("");
                row["exit"]=json!(match via {"DIRECT"|"REJECT"=>via, ""=>"未捕获", _=>"PROXY"});
                row["rule"]=x["rule"].clone();
                row["match"]=x["rulePayload"].clone();
                let m=&x["metadata"];
                let mut ip=text(m,"destinationIP");
                if ip.is_empty() && via=="DIRECT" {ip=text(m,"remoteDestination");}
                if ip.parse::<std::net::IpAddr>().is_ok(){row["ip"]=json!(ip);}
            }
        }
        if let Ok(mut stream)=stream {
            row["ms"]=json!(ms);
            let mut status=String::new();
            let path = if host == "www.gstatic.com" { "/generate_204" } else { "/" };
            if write!(stream,"HEAD {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").is_ok()
                && BufReader::new(stream.take(1024)).read_line(&mut status).is_ok() && status.starts_with("HTTP/") {
                row["http"]=json!(status.split_whitespace().nth(1).and_then(|s|s.parse::<u16>().ok()));
            }
            if !row["http"].is_number(){row["error"]=json!("HTTP 响应异常");}
        } else {
            row["error"]=json!("建连超时或 TLS 验证失败");
        }
        Ok(row)
    }
    pub fn check_routes(&self) -> R<V> {
        let tls=native_tls::TlsConnector::new().map_err(|_|"无法初始化系统证书")?;
        // Fixed public targets; no user credentials, browsing history or redirects.
        let hosts=["www.baidu.com","www.qq.com","www.bilibili.com","www.baidu.hk","www.gstatic.com","example.org"];
        std::thread::scope(|scope| {
            let tls = &tls;
            let pending: Vec<_> = hosts.into_iter().map(|host| scope.spawn(move || {
                self.route_sample(tls,host).unwrap_or_else(|why|json!({"host":host,"error":why}))
            })).collect();
            let rows = pending.into_iter().map(|t|t.join().map_err(|_|"分流实测中断".to_string()))
                .collect::<R<Vec<V>>>()?;
            Ok(V::Array(rows))
        })
    }
    pub fn route_choices(&self) -> R<(String, Option<String>)> {
        let main = self.api.summary::<Choice>("/proxies/NEXUS")?.now;
        let backup = if self.has_backup {
            Some(self.api.summary::<Choice>("/proxies/AI-FAILOVER")?.now)
        } else {
            None
        };
        Ok((main, backup))
    }
    // Settings, node lists and rules do not render traffic. A five-second
    // poll must not restart the four-second-idle stream or fetch /connections.
    pub fn idle_status(&self) -> R<V> {
        let now = if let Some(selected) = &self.api.manual {
            self.api.get("/version")?;
            selected.lock().map_err(|_| "无法读取当前节点")?.clone()
        } else {
            self.api.summary::<Choice>("/proxies/NEXUS")?.now
        };
        Ok(json!({
            "running": true, "rulesRevision": self.rule_rev, "system": active(self.port),
            "versions": {"mihomo": self.version, "xray": self.xray}, "now": now
        }))
    }
    pub fn snapshot(&self, details: bool) -> R<V> {
        let now=match &self.api.manual {
            Some(n) if !details=> n.lock().map_err(|_|"无法读取当前节点")?.clone(),
            _=>self.api.summary::<Choice>("/proxies/NEXUS")?.now,
        };
        if !details {
            let (down,up,rates)=if let Some(t)=self.api.traffic(){
                (t.down_total,t.up_total,Some([t.down,t.up]))
            }else{
                let t:Totals=self.api.summary("/connections")?;
                (t.down,t.up,None)
            };
            return Ok(json!({"running":true,"rulesRevision":self.rule_rev,"versions":{"mihomo":self.version,"xray":self.xray},"system":active(self.port),"now":now,"down":down,"up":up,"rates":rates,"rows":[]}));
        }
        let c = self.api.get("/connections")?;
        let ai_now = if self.has_backup {
            self.api
                .summary::<Choice>("/proxies/AI-FAILOVER")
                .ok()
                .map(|g| g.now)
        } else {
            None
        };
        let mut ai = vec![];
        let mut rows = vec![];
        if let Some(all) = c["connections"].as_array() {
            for x in all {
                if rows.len() >= 500 && ai.len() >= 20 { break; }
                let m = &x["metadata"];
                let h = text(m, "host");
                let relevant = crate::ai::is_ai(h)
                    || (x["rule"] == "RuleSet" && matches!(text(x, "rulePayload"), "AI-World" | "AI-CN"))
                    || x["chains"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|k| k == "AI-FAILOVER"));
                if !relevant && (!details || rows.len() >= 500) {
                    continue;
                }
                let ip=if text(m,"destinationIP").is_empty()&&x["chains"][0]=="DIRECT"{&m["remoteDestination"]}else{&m["destinationIP"]};
                let row = json!({"id":x["id"],"ip":ip,"network":m["network"],"process":m["process"],"host":if h.is_empty(){&m["destinationIP"]}else{&m["host"]},"port":m["destinationPort"],"rule":x["rule"],"match":x["rulePayload"],"via":x["chains"][0],"up":x["upload"],"down":x["download"],"start":x["start"]});
                if relevant && ai.len() < 20 {
                    ai.push(row.clone())
                }
                if details && rows.len() < 500 {
                    rows.push(row)
                }
            }
        }
        Ok(
            json!({"running":true,"ai":ai,"aiErrors":self.api.events.recent(),"rulesRevision":self.rule_rev,"versions":{"mihomo":self.version,"xray":self.xray},"system":active(self.port),"now":now,"aiNow":ai_now,"down":c["downloadTotal"],"up":c["uploadTotal"],"count":c["connections"].as_array().map_or(0,Vec::len),"rows":rows}),
        )
    }
}
pub fn fetch(url: &str) -> R<V> {
    let target = reqwest::Url::parse(url).map_err(|_| "订阅地址无效")?;
    if target.scheme() != "https" {
        return Err("请使用 HTTPS 订阅地址".into());
    }
    let mut res = Client::builder()
        .https_only(true)
        .referer(false)
        .user_agent(concat!("clash.meta NexusProxy/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "网络初始化失败")?
        .get(target)
        .send()
        .map_err(|_| "无法下载订阅，请检查网络或地址")?;
    if !res.status().is_success() {
        return Err(format!("订阅服务返回 {}", res.status()));
    }
    let usage = res
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut body = String::new();
    (&mut res)
        .take(8 * 1024 * 1024 + 1)
        .read_to_string(&mut body)
        .map_err(|_| "订阅不是 UTF-8 文本")?;
    if body.len() > 8 * 1024 * 1024 {
        return Err("订阅文件超过 8 MB".into());
    }
    Ok(json!({"body":body,"usage":usage}))
}
#[cfg(test)]
mod latency_tests {
    use super::*;
    #[test]
    fn local_delay_modes() {
        let mut v = json!({"nodes":[{"name":"n-1","type":"http"},{"name":"n-2","type":"http"}],"selected":"n-1","mode":"rule","policy":"select"});
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for i in 0..100 {
                let (mut s, _) = listener.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut req = BufReader::new(&s);
                let mut line = String::new();
                assert!(req.read_line(&mut line).unwrap() > 0);
                assert!(line.starts_with("GET /generate_204 "));
                loop {
                    line.clear();
                    assert!(req.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(3));
                let code = [204, 200, 301, 403, 503][i % 5];
                write!(s,"HTTP/1.1 {code} Response\r\nContent-Length: 0\r\nLocation: /other\r\nConnection: close\r\n\r\n").unwrap();
            }
        });
        let c = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        for i in 0..100 {
            v["realDelay"] = json!(true);
            let conf = config(&v, 1234, 2345, "test", true).unwrap();
            assert_eq!(conf["authentication"].as_array().unwrap().len(), 3);
            assert!(conf["rules"]
                .as_array()
                .unwrap()
                .contains(&json!("IN-USER,n-2,n-2")));
            assert_eq!(
                conf["rules"].as_array().unwrap().last().unwrap(),
                "MATCH,REJECT"
            );
            let live = config(&v, 1234, 2345, "test", false).unwrap();
            assert!(live.get("authentication").is_none());
            v["realDelay"] = json!(false);
            let legacy = config(&v, 1234, 0, "test", true).unwrap();
            assert!(legacy.get("authentication").is_none());
            assert_eq!(legacy["mixed-port"], 0);
            let r = timed_request(&c, &format!("http://{addr}/generate_204")).map(|(ms, _)| ms);
            if i % 5 == 0 {
                assert!(r.unwrap() >= 2)
            } else {
                assert_eq!(
                    r.unwrap_err(),
                    format!("HTTP {}", [204, 200, 301, 403, 503][i % 5])
                )
            }
        }
        server.join().unwrap();
    }
}
