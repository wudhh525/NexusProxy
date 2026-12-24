use crate::{kernels::Kind, platform::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
const REV: &str = "72a5474a02fc0877e3471fb9fe37c6c9ddc012cd";
static UPDATE: Mutex<()> = Mutex::new(());
#[derive(Serialize, Deserialize)]
pub struct Pack {
    pub rev: String,
    date: String,
    domains: Vec<u8>,
    ips: Vec<u8>,
    #[serde(default)]
    world: Vec<u8>,
    #[serde(default)]
    world_count: usize,
    domain_count: usize,
    ip_count: usize,
    #[serde(default)]
    ai: Vec<u8>,
    #[serde(default)]
    mainland: Vec<u8>,
    #[serde(default)]
    ai_count: usize,
    #[serde(default)]
    mainland_count: usize,
}
impl Pack {
    fn builtin() -> Self {
        Self {
            rev: REV.into(),
            date: "2026-12-22T03:27:53Z".into(),
            domains: include_bytes!("../../rules/geosite.mrs").to_vec(),
            ips: include_bytes!("../../rules/geoip.mrs").to_vec(),
            world: include_bytes!("../../rules/world.mrs").to_vec(),
            world_count: 26855,
            domain_count: 110177,
            ip_count: 5427,
            ai: include_bytes!("../../rules/ai-world.mrs").to_vec(),
            mainland: include_bytes!("../../rules/ai-cn.mrs").to_vec(),
            ai_count: 250,
            mainland_count: 140,
        }
    }
    fn load() -> (Self, bool) {
        let file = dir().join("china-rules.dat");
        if !file.exists() {
            return (Self::builtin(), false);
        }
        let data = fs::read(file)
            .ok()
            .and_then(|b| protect(b, false).ok())
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok());
        if let Some(mut p) = data {
            if p.world.is_empty() {
                // Upgrade a four-file cache without replacing its newer CN lists.
                p.world = include_bytes!("../../rules/world.mrs").to_vec();
                p.world_count = 26855;
            }
            if p.ai.is_empty() || p.mainland.is_empty() {
                let b = Self::builtin();
                p.ai = b.ai;
                p.mainland = b.mainland;
                p.ai_count = b.ai_count;
                p.mainland_count = b.mainland_count;
            }
            (p, false)
        } else {
            (Self::builtin(), true)
        }
    }
    pub fn count(&self,name:&str)->usize{
        match name{"CN-IP"=>self.ip_count,"CN-Domain"=>self.domain_count,"World-Domain"=>self.world_count,"AI-CN"=>self.mainland_count,"AI-World"=>self.ai_count,_=>0}
    }
    fn info(&self, warning: bool) -> V {
        json!({"rev":self.rev,"ai":self.ai_count,"mainland":self.mainland_count,"date":self.date,"domains":self.domain_count,"world":self.world_count,"ips":self.ip_count,"fallback":warning,"builtin":self.rev==REV})
    }
    pub fn copy(&self, path: &Path) -> R<()> {
        fs::write(path.join("ai-world.mrs"), &self.ai).map_err(err)?;
        fs::write(path.join("ai-cn.mrs"), &self.mainland).map_err(err)?;
        fs::write(path.join("world.mrs"), &self.world).map_err(err)?;
        fs::write(path.join("cn-domain.mrs"), &self.domains).map_err(err)?;
        fs::write(path.join("cn-ip.mrs"), &self.ips).map_err(err)
    }
}
pub fn configure(cfg: &mut V, folder: &Path, settings: &V, mut other: V) -> R<String> {
    let normal = settings["mode"] == "rule";
    let mut providers = json!({});
    append(&mut cfg["rules"], &mut providers, settings, normal)?;
    if other.is_array() {
        append(&mut other, &mut providers, settings, !normal)?;
        // Keep normal rules flat so /connections exposes the actual match.
        let current=cfg["rules"].take();
        let (mut domestic,global)=if normal{(current,other)}else{(other,current)};
        cfg["sub-rules"] = json!({"NX-START":global});
        domestic.as_array_mut().unwrap().insert(0,json!("SUB-RULE,(OR,((NETWORK,tcp),(NETWORK,udp))),NX-START"));
        cfg["rules"]=domestic;
    }
    // Unmatched CONNECT/SOCKS hostnames use protected DNS for the CN-IP lookup.
    // Bind no DNS listener, leave Windows DNS settings alone.
    let local=json!(["system","223.5.5.5","119.29.29.29"]);
    cfg["dns"]=json!({"enable":true,"ipv6":cfg["ipv6"],"enhanced-mode":"redir-host","cache-algorithm":"arc",
        "proxy-server-nameserver":local,"direct-nameserver":local,"direct-nameserver-follow-policy":false,
        "nameserver":["https://1.1.1.1/dns-query#NEXUS","https://8.8.8.8/dns-query#NEXUS"],
        "nameserver-policy":{"+.local":["system"],"+.lan":["system"]}});
    if providers.get("CN-Domain").is_some(){cfg["dns"]["nameserver-policy"]["rule-set:CN-Domain"]=local;}
    if providers.as_object().unwrap().is_empty() {
        return Ok(String::new());
    }
    let (p, _) = Pack::load();
    p.copy(folder)?;
    cfg["rule-providers"] = providers;
    Ok(p.rev)
}
fn append(base: &mut V, providers: &mut V, settings: &V, normal: bool) -> R<()> {
    let rules = base.as_array_mut().ok_or("分流配置错误")?;
    let last = rules.pop().ok_or("缺少兜底规则")?;
    if settings["globalAI"] == true {
        let dest = if settings["aiBackup"].as_str().is_some_and(|s| !s.is_empty()) {
            "AI-FAILOVER"
        } else {
            settings["aiTarget"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("NEXUS")
        };
        if normal {
            providers["AI-CN"] =
                json!({"type":"file","behavior":"domain","format":"mrs","path":"./ai-cn.mrs"});
            // Explicitly exclude mainland providers whose international sites occur in both lists.
            for name in [
                "deepseek.com",
                "deepseek.cn",
                "kimi.ai",
                "moonshot.ai",
                "kimi.com",
                "moonshot.cn",
                "qwen.ai",
                "qwen.com",
                "qwenlm.ai",
                "dashscope.aliyuncs.com",
                "dashscope-intl.aliyuncs.com",
                "minimax.io",
                "minimaxi.com",
                "bigmodel.cn",
                "z.ai",
                "doubao.com",
                "coze.cn",
                "volces.com",
                "kling.ai",
                "hunyuan.tencent.com",
                "yuanbao.tencent.com",
                "ernie.baidu.com",
                "yiyan.baidu.com",
                "xfyun.cn",
                "siliconflow.cn",
                "siliconflow.com",
            ] {
                rules.push(json!(format!("DOMAIN-SUFFIX,{name},DIRECT")))
            }
            rules.push(json!("RULE-SET,AI-CN,DIRECT"));
        }
        providers["AI-World"] =
            json!({"type":"file","behavior":"domain","format":"mrs","path":"./ai-world.mrs"});
        rules.push(json!(format!("RULE-SET,AI-World,{dest}")));
        for name in [
            "openai.azure.com",
            "services.ai.azure.com",
            "aiplatform.googleapis.com",
            "gemini.google.com",
            "aistudio.google.com",
            "generativelanguage.googleapis.com",
            "cloudcode-pa.googleapis.com",
            "api.githubcopilot.com",
            "agent.ai",
            "replit.com",
            "replicate.com",
            "replicate.delivery",
            "together.ai",
            "together.xyz",
            "fireworks.ai",
            "fal.ai",
            "fal.run",
            "runwayml.com",
            "stability.ai",
            "leonardo.ai",
            "character.ai",
            "notion.ai",
            "augmentcode.com",
            "sourcegraph.com",
            "continue.dev",
            "aider.chat",
            "langsmith.com",
            "vercel.ai",
            "agentskills.io",
            "openai.fm",
            "chatgpt.livekit.cloud",
        ] {
            rules.push(json!(format!("DOMAIN-SUFFIX,{name},{dest}")))
        }
        // Do not match general purpose runtimes (node, python), browsers, shells or VS Code.
        for app in [
            "ChatGPT.exe",
            "Codex.exe",
            "codex-x86_64-pc-windows-msvc.exe",
            "Claude.exe",
            "ClaudeCode.exe",
            "Cursor.exe",
            "Windsurf.exe",
            "Kiro.exe",
            "Antigravity.exe",
            "Gemini.exe",
            "Perplexity.exe",
            "OpenCode.exe",
            "OpenClaw.exe",
            "aider.exe",
            "cline.exe",
            "LM Studio.exe",
            "AnythingLLM.exe",
            "ollama.exe",
            "Copilot.exe",
            "GitHub.Copilot.LanguageServer.exe",
            "Zed.exe",
            "Devin.exe",
            "Manus.exe",
        ] {
            rules.push(json!(format!("PROCESS-NAME,{app},{dest}")))
        }
    }
    if normal && settings["chinaRules"] == true {
        providers["CN-Domain"] =
            json!({"type":"file","behavior":"domain","format":"mrs","path":"./cn-domain.mrs"});
        providers["CN-IP"] =
            json!({"type":"file","behavior":"ipcidr","format":"mrs","path":"./cn-ip.mrs"});
        rules.push(json!("RULE-SET,CN-Domain,DIRECT"));
        // Honor known domestic destinations first (including IPs resolved
        // by earlier rules). Avoid a blocking DoH query for known foreign sites.
        rules.push(json!("RULE-SET,CN-IP,DIRECT,no-resolve"));
        if last == "MATCH,NEXUS" {
            providers["World-Domain"] =
                json!({"type":"file","behavior":"domain","format":"mrs","path":"./world.mrs"});
            rules.push(json!("RULE-SET,World-Domain,NEXUS"));
            // CONNECT/SOCKS hostnames absent from both datasets need IP fallback.
            rules.push(json!("RULE-SET,CN-IP,DIRECT"));
        }
    }
    rules.push(last);
    Ok(())
}
fn validate(core: &Path, folder: &Path, kind: &str, file: &str) -> R<usize> {
    let mut ch = Command::new(core)
        .args(["convert-ruleset", kind, "mrs", file, "verify.txt"])
        .current_dir(folder)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(err)?;
    let _job = bind(&ch).map_err(|e| {
        let _ = ch.kill();
        e
    })?;
    let start = Instant::now();
    loop {
        if let Some(status) = ch.try_wait().map_err(err)? {
            if !status.success() {
                return Err("Mihomo 拒绝了新版规则，保留原规则".into());
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = ch.kill();
            return Err("规则校验超时".into());
        }
        thread::sleep(Duration::from_millis(40))
    }
    let out = folder.join("verify.txt");
    if fs::metadata(&out).map_err(err)?.len() > 64 * 1024 * 1024 {
        return Err("规则异常膨胀".into());
    }
    let data = fs::read_to_string(out).map_err(err)?;
    let n = data.lines().count();
    if n < (if file.starts_with("ai-") { 50 } else { 1000 })
        || data
            .lines()
            .any(|v| matches!(v, "+" | "+." | "*" | "0.0.0.0/0" | "::/0"))
    {
        return Err("规则数量或范围异常，保留原规则".into());
    }
    Ok(n)
}
fn get(c: &reqwest::blocking::Client, url: &str, limit: u64,step:&str,out:&Progress) -> R<Vec<u8>> {
    stage(out,step,0,0);
    let r = c
        .get(url)
        .send()
        .map_err(|e| format!("{step}：{}，保留原规则", if e.is_timeout(){"GitHub 请求超时"}else{"GitHub 连接失败"}))?;
    if !r.status().is_success() {
        return Err(format!("GitHub 返回 {}，已保留本地规则", r.status()));
    }
    download(r,limit,step,out)
}
pub fn action(op:&str,out:&Progress,commit:impl FnOnce(&Pack,&Pack,&dyn Fn()->R<()>)->R<()>)->R<V>{
    let _lock=UPDATE.try_lock().map_err(|_|"正在更新规则")?;
    let file=dir().join("china-rules.dat");
    let (old,fallback)=Pack::load();
    if op=="reset"{
        let base=Pack::builtin();
        commit(&old,&base,&||if file.exists(){fs::remove_file(&file).map_err(err)}else{Ok(())})?;
        return Ok(base.info(false));
    }
    if op!="update" {return Ok(old.info(fallback));}
    let c = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent(concat!("NexusProxy/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "更新连接初始化失败")?;
    let releases: V = serde_json::from_slice(&get(
        &c,
        "https://api.github.com/repos/MetaCubeX/meta-rules-dat/commits?sha=meta&per_page=1",
        8 * 1024 * 1024,"检查规则版本",out,
    )?)
    .map_err(|_| "GitHub 版本信息异常")?;
    let meta=&releases[0];
    let rev = meta["sha"]
        .as_str()
        .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("缺少有效规则版本")?;
    if rev == old.rev && !fallback {
        commit(&old,&old,&||Ok(()))?;
        return Ok(old.info(false));
    }
    let date = meta["commit"]["committer"]["date"]
        .as_str()
        .filter(|s| s.len() == 20 && s.ends_with('Z'))
        .ok_or("规则日期格式异常")?;
    if date < old.date.as_str() {
        return Err("远程版本早于本地，已保留现有规则".into());
    }
    let base = format!("https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/{rev}/geo");
    let mut pack = Pack {
        rev: rev.into(),
        date: date.into(),
        domains: get(&c, &format!("{base}/geosite/cn.mrs"), 8 * 1024 * 1024,"1/5 国内域名",out)?,
        ips: get(&c, &format!("{base}/geoip/cn.mrs"), 2 * 1024 * 1024,"2/5 国内 IP",out)?,
        ai: get(
            &c,
            &format!("{base}/geosite/category-ai-!cn.mrs"),
            2 * 1024 * 1024,"3/5 国际 AI",out,
        )?,
        mainland: get(
            &c,
            &format!("{base}/geosite/category-ai-cn.mrs"),
            2 * 1024 * 1024,"4/5 国内 AI",out,
        )?,
        world: get(&c, &format!("{base}/geosite/geolocation-!cn.mrs"), 8 * 1024 * 1024,"5/5 境外域名",out)?,
        world_count: 0,
        ai_count: 0,
        mainland_count: 0,
        domain_count: 0,
        ip_count: 0,
    };
    stage(out,"内核验证规则格式与覆盖范围",0,0);
    let (core, _) = Kind::Mihomo.resolve()?;
    let folder = dir().join(uuid::Uuid::new_v4().simple().to_string());
    fs::create_dir(&folder).map_err(err)?;
    let ok = (|| -> R<()> {
        pack.copy(&folder)?;
        pack.ai_count = validate(&core, &folder, "domain", "ai-world.mrs")?;
        pack.mainland_count = validate(&core, &folder, "domain", "ai-cn.mrs")?;
        pack.domain_count = validate(&core, &folder, "domain", "cn-domain.mrs")?;
        pack.world_count = validate(&core, &folder, "domain", "world.mrs")?;
        pack.ip_count = validate(&core, &folder, "ipcidr", "cn-ip.mrs")?;
        Ok(())
    })();
    for name in [
        "verify.txt",
        "world.mrs",
        "ai-world.mrs",
        "ai-cn.mrs",
        "cn-domain.mrs",
        "cn-ip.mrs",
    ] {
        let _ = fs::remove_file(folder.join(name));
    }
    let _ = fs::remove_dir(&folder);
    ok?;
    stage(out,"切换规则并回读生效条数",0,0);
    let data=protect(serde_json::to_vec(&pack).map_err(|_|"规则打包失败")?,true)?;
    commit(&old,&pack,&||write_file(&file,&data))?;
    Ok(pack.info(false))
}
