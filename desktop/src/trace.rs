use crate::platform::{dir, protect, R};
use reqwest::blocking::Client;
use serde_json::{json, Value as V};
use std::{
    fs,
    io::{BufRead, BufReader},
    net::{IpAddr, ToSocketAddrs},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
static BUSY: Mutex<()> = Mutex::new(());
static STOP: AtomicBool = AtomicBool::new(false);
pub fn stop() {
    STOP.store(true, Ordering::Release)
}
fn public(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            a != 0
                && a < 224
                && !ip.is_private()
                && !ip.is_link_local()
                && !ip.is_loopback()
                && !ip.is_documentation()
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 198 && (b == 18 || b == 19))
                && !(a == 192 && b == 0 && c == 0)
                && !(a == 192 && b == 88 && c == 99)
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            s[0] & 0xe000 == 0x2000
                && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] < 0x200))
                && s[0] != 0x2002
                && s[0] != 0x3fff
        }
    }
}
fn target(id: &str) -> R<IpAddr> {
    let data = protect(
        fs::read(dir().join("profile.dat")).map_err(|_| "未读取到已保存节点")?,
        false,
    )?;
    let prefs: V = serde_json::from_slice(&data).map_err(|_| "本地配置读取失败")?;
    let node = prefs["nodes"]
        .as_array()
        .and_then(|v| v.iter().find(|n| n["id"] == id))
        .ok_or("节点已变更，请刷新")?;
    let host = node["cfg"]["server"].as_str().ok_or("缺少入口地址")?;
    let family = node["cfg"]["ip-version"].as_str().unwrap_or("");
    let ip = (host, 0)
        .to_socket_addrs()
        .map_err(|_| "入口域名无法解析")?
        .find(|ip| {
            if ip.is_ipv6() {
                prefs["ipv6"] != false && family != "ipv4"
            } else {
                family != "ipv6"
            }
        })
        .ok_or("没有符合 IPv6 设置的入口地址")?
        .ip();
    if ip.is_multicast() || ip.is_unspecified() || ip == std::net::Ipv4Addr::BROADCAST {
        return Err("入口地址无效".into());
    }
    Ok(ip)
}
fn hop(line: &str) -> Option<V> {
    let mut words = line.split_whitespace();
    let index = words
        .next()?
        .parse::<usize>()
        .ok()
        .filter(|x| (1..=30).contains(x))?;
    let mut times = vec![];
    let mut address = None;
    for token in words {
        let raw = token.split('%').next()?;
        if let Ok(v) = raw.parse::<IpAddr>() {
            address = Some(v);
            break;
        }
        if times.len() == 3 {
            continue;
        }
        if token == "*" {
            times.push(V::Null)
        } else if let Ok(v) = token
            .trim_start_matches('<')
            .trim_end_matches("ms")
            .parse::<u32>()
        {
            times.push(json!(if token.starts_with('<') { 0 } else { v }))
        }
    }
    if times.is_empty() && address.is_none() {
        return None;
    }
    Some(json!({"index":index,"times":times,"ip":address,"public":address.is_some_and(public)}))
}
fn path() -> R<PathBuf> {
    let mut buf = [0u16; 1024];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return Err("系统目录不可用".into());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("tracert.exe"))
}
fn hops(ip: IpAddr, mut emit: impl FnMut(&V) -> bool) -> R<Vec<V>> {
    let mut child = Command::new(path()?)
        .args([
            "-d",
            "-h",
            "30",
            "-w",
            "600",
            if ip.is_ipv4() { "-4" } else { "-6" },
        ])
        .arg(ip.to_string())
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "无法启动 Windows tracert")?;
    let _job = crate::platform::bind(&child).ok();
    let (tx, rx) = mpsc::channel();
    let stream = child.stdout.take().unwrap();
    thread::spawn(move || {
        for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            if let Some(row) = hop(&String::from_utf8_lossy(&line)) {
                if tx.send(row).is_err() {
                    break;
                }
            }
        }
    });
    let start = Instant::now();
    let mut rows = vec![];
    while start.elapsed() < Duration::from_secs(70) && !STOP.load(Ordering::Acquire) {
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(row) => {
                if !emit(&row) {
                    stop();
                    break;
                }
                rows.push(row)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if rows.is_empty() && !STOP.load(Ordering::Acquire) {
        return Err("未收到路由信息，请检查系统 ICMP 或防火墙设置".into());
    }
    Ok(rows)
}
fn locate(client: &Client, ip: IpAddr) -> R<V> {
    if !public(ip) {
        return Err("非公网".into());
    }
    let data = crate::exit_ip::read(client, &format!("https://api.ipquery.io/{ip}?format=json"))?;
    if data["ip"].as_str().and_then(|v| v.parse::<IpAddr>().ok()) != Some(ip) {
        return Err("地址不匹配".into());
    }
    let net = &data["isp"];
    let loc = &data["location"];
    Ok(
        json!({"asn":net["asn"],"org":net["org"],"isp":net["isp"],"code":loc["country_code"],"country":loc["country"],"city":loc["city"],"region":loc["state"]}),
    )
}
#[tauri::command]
pub async fn trace_node(id: String, lookup: bool, sink: tauri::ipc::Channel<V>) -> R<V> {
    tauri::async_runtime::spawn_blocking(move||->R<V>{
        let _guard=BUSY.try_lock().map_err(|_|"上次追踪尚未结束，请稍后重试")?;
        STOP.store(false,Ordering::Release);
        let ip=target(&id)?;
        let mut rows=hops(ip,|row|sink.send(row.clone()).is_ok())?;
        let reached=rows.iter().any(|r|r["ip"]==ip.to_string());
        if lookup {
            let c=Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(3)).build().map_err(|_|"归属查询不可用")?;
            let mut cache=std::collections::HashMap::new();
            let mut failed=0;
            let start=Instant::now();
            for r in &mut rows{
                if STOP.load(Ordering::Acquire)||failed>=3||start.elapsed()>Duration::from_secs(26){break}
                if r["public"]!=true{continue}
                let Some(addr)=r["ip"].as_str().and_then(|a|a.parse::<IpAddr>().ok()) else{continue};
                let geo=cache.entry(addr).or_insert_with(||match locate(&c,addr){
                    Ok(g)=>g,Err(e)=>{failed+=1;if e=="HTTP 429"{failed=3}V::Null}
                });
                r["geo"]=geo.clone();
                if sink.send(r.clone()).is_err(){stop();break}
            }
        }
        Ok(json!({"rows":rows,"reached":reached,"v6":ip.is_ipv6(),"stopped":STOP.load(Ordering::Acquire)}))
    }).await.map_err(|_|"追踪任务中断")?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_parser() {
        let a = hop(" 1   <1 ms    11 ms     *   192.168.1.1").unwrap();
        assert_eq!(a["times"], json!([0, 11, null]));
        assert_eq!(a["public"], false);
        assert_eq!(hop("  9  *   *   *  请求超时。").unwrap()["ip"], V::Null);
        assert_eq!(
            hop("  3   8 ms   24 ms   10 ms   2001:db8::1").unwrap()["ip"],
            "2001:db8::1"
        );
        for ip in [
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "127.0.0.1",
            "10.3.1.1",
            "100.64.0.2",
            "172.31.2.3",
            "192.168.0.1",
            "192.0.2.1",
        ] {
            assert!(!public(ip.parse().unwrap()))
        }
        assert!(public("1.1.1.1".parse().unwrap()));
        assert!(public("2606:4700:4700::1111".parse().unwrap()));
    }
    #[test]
    #[ignore]
    fn local_only() {
        let got = hops("127.0.0.1".parse().unwrap(), |_| true).unwrap();
        assert_eq!(got[0]["ip"], "127.0.0.1");
    }
}
