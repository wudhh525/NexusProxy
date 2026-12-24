use crate::platform::R;
use reqwest::blocking::Client;
use serde_json::{json, Value as V};
use std::{io::Read, net::IpAddr, time::Duration};

pub(crate) fn read(c: &Client, url: &str) -> R<V> {
    let response = c
        .get(url)
        .timeout(Duration::from_secs(7))
        .header("Cache-Control", "no-cache")
        .send()
        .map_err(|_| "请求未完成")?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    serde_json::from_reader(response.take(131072)).map_err(|_| "响应无效".into())
}
fn score(v: &V) -> Option<u64> {
    v.as_u64().filter(|v| *v <= 100)
}
fn ip(v: &V) -> R<IpAddr> {
    v.as_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "没有有效的出口地址".into())
}
fn query(c: &Client) -> R<(IpAddr, V)> {
    if let Ok(d) = read(c, "https://api.ipquery.io/?format=json") {
        if let Ok(addr) = ip(&d["ip"]) {
            let loc = &d["location"];
            let isp = &d["isp"];
            let r = &d["risk"];
            return Ok((
                addr,
                json!({"source":"IPQuery","ip":addr.to_string(),"country":loc["country"],"code":loc["country_code"],"city":loc["city"],"region":loc["state"],"asn":isp["asn"],"org":isp["org"],"isp":isp["isp"],"risk":score(&r["risk_score"]),"vpn":r["is_vpn"].as_bool(),"proxy":r["is_proxy"].as_bool(),"tor":r["is_tor"].as_bool(),"dc":r["is_datacenter"].as_bool(),"mobile":r["is_mobile"].as_bool()}),
            ));
        }
    }
    let d = read(c, "https://ipwho.is/").map_err(|_| "出口位置服务未响应")?;
    let addr = ip(&d["ip"])?;
    let net = &d["connection"];
    Ok((
        addr,
        json!({"source":"IPwho.is","ip":addr.to_string(),"country":d["country"],"code":d["country_code"],"city":d["city"],"region":d["region"],"asn":net["asn"],"org":net["org"],"isp":net["isp"]}),
    ))
}
pub fn region(client: Client) -> R<V> {
    let (_, row) = query(&client)?;
    let code = row["code"]
        .as_str()
        .filter(|s| s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .ok_or("出口地区未知")?;
    Ok(
        json!({"code":code.to_ascii_uppercase(),"city":row["city"].as_str().unwrap_or("").chars().take(60).collect::<String>()}),
    )
}
fn secondary(c: &Client, addr: IpAddr) -> R<V> {
    let data = read(c, &format!("https://proxycheck.io/v3/{addr}"))?;
    let item = data
        .as_object()
        .and_then(|m| {
            m.iter()
                .find(|(k, _)| k.parse::<IpAddr>().ok() == Some(addr))
        })
        .map(|(_, v)| v)
        .ok_or("未返回匹配的出口，可能已限额")?;
    let d = &item["detections"];
    Ok(
        json!({"type":item["network"]["type"],"risk":score(&d["risk"]),"vpn":d["vpn"].as_bool(),"proxy":d["proxy"].as_bool(),"tor":d["tor"].as_bool(),"dc":d["hosting"].as_bool(),"anonymous":d["anonymous"].as_bool(),"country":item["location"]["country_code"]}),
    )
}
fn registry(c: &Client, addr: IpAddr) -> R<String> {
    let d = read(
        c,
        &format!("https://stat.ripe.net/data/rir/data.json?resource={addr}&lod=2"),
    )?;
    let mut countries = d["data"]["rirs"]
        .as_array()
        .ok_or("无登记记录")?
        .iter()
        .filter_map(|v| v["country"].as_str())
        .filter(|s| {
            s.len() == 2
                && s.chars().all(|ch| ch.is_ascii_uppercase())
                && !matches!(*s, "ZZ" | "EU" | "AP" | "XX")
        });
    let code = countries.next().ok_or("无登记地")?;
    if countries.any(|v| v != code) {
        return Err("多地登记".into());
    }
    Ok(code.into())
}
pub fn lookup(client: Client, extra: bool, sink: &tauri::ipc::Channel<V>) -> R<V> {
    let (addr, mut out) = query(&client)?;
    if extra {
        let _ = sink.send(out.clone());
        std::thread::scope(|scope| {
            let cross = scope.spawn(|| secondary(&client, addr));
            match registry(&client, addr) {
                Ok(cc) => out["registry"] = json!(cc),
                Err(e) => out["registryError"] = json!(e),
            }
            match cross.join().unwrap_or_else(|_| Err("查询中断".into())) {
                Ok(second) => out["second"] = second,
                Err(e) => out["secondError"] = json!(e),
            }
        });
    }
    Ok(out)
}
