use crate::platform::R;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::blocking::Client;
use serde_json::{json, Value as V};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

pub const SUFFIXES: &[&str] = &[
    "chatgpt.com",
    "openai.com",
    "oaistatic.com",
    "oaiusercontent.com",
    "chat.com",
];
pub fn is_ai(host: &str) -> bool {
    let raw = host.trim_end_matches('.');
    if raw.is_empty() || !raw.contains('.') { return false; }
    let lower;
    let h = if raw.bytes().any(|b| b.is_ascii_uppercase()) {
        lower = raw.to_ascii_lowercase();
        lower.as_str()
    } else { raw };
    matches!(
        h,
        "generativelanguage.googleapis.com"
            | "cloudcode-pa.googleapis.com"
            | "aiplatform.googleapis.com"
    ) || sites().iter().any(|(_, s)| h == *s)
        || SUFFIXES
            .iter()
            .any(|suffix| h == *suffix || h.strip_suffix(suffix).is_some_and(|p| p.ends_with('.')))
}
#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<V>>>);
impl Events {
    pub fn observe(&self, line: &str) {
        if !line.contains("level=warning") && !line.contains("level=error") {
            return;
        }
        let s = line.to_ascii_lowercase();
        let Some(host) = s
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-')
            .find(|w| is_ai(w))
        else {
            return;
        };
        let reason = if s.contains("timeout") || s.contains("deadline exceeded") {
            "连接超时"
        } else if s.contains("reset") || s.contains("forcibly closed") {
            "连接被重置"
        } else if s.contains("no such host") || s.contains("resolve") {
            "域名解析失败"
        } else if s.contains("refused") {
            "连接被拒绝"
        } else if s.contains("eof") {
            "对端提前关闭"
        } else if s.contains("unreachable") {
            "网络不可达"
        } else if s.contains("certificate") {
            "证书验证异常"
        } else {
            "内核报告连接异常"
        };
        let mut events = self.0.lock().unwrap();
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        events.insert(0, json!({"host":host,"reason":reason,"time":time}));
        events.truncate(12);
    }
    pub fn recent(&self) -> Vec<V> {
        self.0.lock().unwrap().clone()
    }
}
// Only public fixed endpoints. Never forward application headers, cookies or credentials.
pub fn sites() -> &'static Vec<(&'static str, &'static str)> {
    static SITES: std::sync::OnceLock<Vec<(&'static str, &'static str)>> =
        std::sync::OnceLock::new();
    SITES.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/aiSites.json")).expect("bundled sites")
    })
}
pub fn site(host: &str) -> Option<&'static str> {
    sites().iter().find(|(_, h)| *h == host).map(|(_, h)| *h)
}
fn accepted(h: &reqwest::header::HeaderMap, key: &str) -> bool {
    let value = |key: &str| h.get(key).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !value("upgrade").eq_ignore_ascii_case("websocket")
        || !value("connection")
            .split(',')
            .any(|v| v.trim().eq_ignore_ascii_case("upgrade"))
    {
        return false;
    }
    let challenge = format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = ring::digest::digest(
        &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
        challenge.as_bytes(),
    );
    value("sec-websocket-accept") == STANDARD.encode(digest.as_ref())
}
fn classify(code: u16, upgrade: bool, valid: bool) -> (&'static str, bool) {
    match code {
        101 if upgrade && valid => ("升级握手通过", true),
        101 => ("升级响应不完整", false),
        401 | 403 => ("请求被拒绝或需登录", false),
        429 => ("请求被限流", false),
        500..=599 => ("服务或上游错误", false),
        _ if upgrade => ("HTTP 可达，未升级", false),
        200..=299 => ("公开入口可达", true),
        300..=399 => ("重定向，未跟随", false),
        _ => ("仅收到 HTTP 响应", false),
    }
}
fn probe(client: &Client, name: &str, host: &str, upgrade: bool) -> V {
    let start = Instant::now();
    let mut tries = 0;
    let (status, note, passed) = loop {
        tries += 1;
        let path = match host {
            "generativelanguage.googleapis.com" => "/v1beta/models",
            "api.openai.com" => "/v1/models",
            _ => "/",
        };
        let mut req = client.get(format!("https://{host}{path}"));
        let key = STANDARD.encode(uuid::Uuid::new_v4().as_bytes());
        if upgrade {
            req = req
                .version(reqwest::Version::HTTP_11)
                .header("Connection", "Upgrade")
                .header("Upgrade", "websocket")
                .header("Sec-WebSocket-Version", "13")
                .header("Sec-WebSocket-Key", &key);
        }
        match req.send() {
            Ok(res) => {
                let status = res.status().as_u16();
                let (note, passed) =
                    classify(status, upgrade, upgrade && accepted(res.headers(), &key));
                break (Some(status), note, passed);
            }
            Err(e) if tries == 1 && (e.is_connect() || e.is_timeout()) => {
                thread::sleep(Duration::from_millis(280));
            }
            Err(e) if e.is_timeout() => break (None, "连接超时", false),
            Err(e) if e.is_connect() => break (None, "代理连接或 TLS 握手失败", false),
            Err(_) => break (None, "未收到有效响应", false),
        }
    };
    json!({"name":name,"host":host,"kind":if upgrade{"WebSocket"}else{"HTTPS"},"status":status,"note":note,"passed":passed,"tries":tries,"ms":start.elapsed().as_millis() as u64})
}
pub fn diagnose(port: u16, choice: &str) -> R<V> {
    let selected = if choice.is_empty() {
        "chatgpt.com"
    } else {
        choice
    };
    let mut jobs = vec![];
    for &(name, host) in sites() {
        if selected != "all" && selected != host {
            continue;
        }
        jobs.push((name, host, false));
        if host == "gemini.google.com" {
            jobs.push(("Gemini API", "generativelanguage.googleapis.com", false));
            jobs.push(("Gemini Code Assist", "cloudcode-pa.googleapis.com", false));
        }
        if host == "chatgpt.com" {
            if selected != "all" {
                jobs.push(("OpenAI API", "api.openai.com", false));
            }
            jobs.push(("Codex", "chatgpt.com", true));
            jobs.push(("ChatGPT", "ws.chatgpt.com", true));
        }
    }
    if jobs.is_empty() {
        return Err("未知 AI 入口".into());
    }
    let proxy =
        reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).map_err(|_| "代理端口无效")?;
    let client = Client::builder()
        .no_proxy()
        .proxy(proxy)
        // The WebSocket probes use HTTP/1.1 Upgrade, not extended CONNECT.
        .http1_only()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(16))
        .build()
        .map_err(|_| "诊断客户端创建失败")?;
    let mut out = Vec::new();
    thread::scope(|s| -> R<()> {
        let workers = jobs.len().min(4);
        let mut handles = vec![];
        for i in 0..workers {
            let jobs = &jobs;
            let c = client.clone();
            handles.push(s.spawn(move || {
                let mut res = vec![];
                for j in (i..jobs.len()).step_by(workers) {
                    let (name, host, up) = jobs[j];
                    res.push((j, probe(&c, name, host, up)))
                }
                res
            }));
        }
        for job in handles {
            out.extend(job.join().map_err(|_| "检测中断")?);
        }
        Ok(())
    })?;
    out.sort_by_key(|(idx, _)| *idx);
    Ok(V::Array(out.into_iter().map(|(_, v)| v).collect()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_and_upgrade() {
        let mut h = reqwest::header::HeaderMap::new();
        h.insert("connection", "Upgrade".parse().unwrap());
        h.insert("upgrade", "websocket".parse().unwrap());
        h.insert(
            "sec-websocket-accept",
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".parse().unwrap(),
        );
        assert!(accepted(&h, "dGhlIHNhbXBsZSBub25jZQ=="));
        assert!(!accepted(&h, "invalid"));
        assert!(classify(101, true, true).1);
        assert!(!classify(101, true, false).1);
        assert!(!classify(200, true, false).1);
        for code in [301, 401, 403, 429, 500, 503] {
            assert!(!classify(code, false, false).1)
        }
        assert_eq!(sites().len(), 20);
        assert!(site("bad.invalid").is_none())
    }
}
