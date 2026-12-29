use crate::{kernels::Kind, platform::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use std::{
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
#[derive(Deserialize)]
struct Catalog { rev: String, date: String, sets: Vec<Resource> }
#[derive(Deserialize)]
struct Resource {
    id: String, file: String, path: String, key: String, title: String, min: usize, count: usize,
}
static CATALOG: std::sync::LazyLock<Catalog> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../../shared/routeSets.json")).expect("bundled routing catalog")
});
impl Resource {
    fn ip(&self) -> bool { self.path.starts_with("geoip/") }
    fn kind(&self) -> &'static str { if self.ip() { "ipcidr" } else { "domain" } }
    fn filename(&self) -> String { format!("{}.mrs", self.file) }
    fn builtin(&self) -> &'static [u8] {
        match self.file.as_str() {
            "geosite" => include_bytes!("../../rules/geosite.mrs"),
            "geoip" => include_bytes!("../../rules/geoip.mrs"),
            "ai-world" => include_bytes!("../../rules/ai-world.mrs"),
            "ai-cn" => include_bytes!("../../rules/ai-cn.mrs"),
            "world" => include_bytes!("../../rules/world.mrs"),
            "private" => include_bytes!("../../rules/private.mrs"),
            "gfw" => include_bytes!("../../rules/gfw.mrs"),
            "telegram" => include_bytes!("../../rules/telegram.mrs"),
            "google" => include_bytes!("../../rules/google.mrs"),
            "facebook" => include_bytes!("../../rules/facebook.mrs"),
            "twitter" => include_bytes!("../../rules/twitter.mrs"),
            "netflix" => include_bytes!("../../rules/netflix.mrs"),
            "google-domain" => include_bytes!("../../rules/google-domain.mrs"),
            "greatfire" => include_bytes!("../../rules/greatfire.mrs"),
            _ => unreachable!("unknown bundled rule file"),
        }
    }
}
pub fn filenames() -> impl Iterator<Item=String> { CATALOG.sets.iter().map(Resource::filename) }
fn resource(name: &str) -> R<&'static Resource> {
    CATALOG.sets.iter().find(|s| s.id == name).ok_or_else(|| format!("未知规则集：{name}"))
}
fn mount(providers: &mut V, id: &str) -> R<()> {
    let s=resource(id)?;
    providers[id]=json!({"type":"file","behavior":s.kind(),"format":"mrs","path":format!("./{}",s.filename())});
    Ok(())
}
static UPDATE: Mutex<()> = Mutex::new(());
// Mihomo reports the big-endian entry count from the MRS v1 header.
// Dumping a domain trie to text can yield fewer lines than that count.
fn mrs_count(bytes: &[u8], name: &str) -> R<usize> {
    let mut header = [0_u8; 13];
    let mut stream = ruzstd::decoding::StreamingDecoder::new_with_max_window_size(bytes, 32 << 20)
        .map_err(|_| format!("{name} 压缩格式无效"))?;
    stream.read_exact(&mut header).map_err(|_| format!("{name} 规则头不完整"))?;
    if &header[..4] != b"MRS\x01" || header[4] != u8::from(resource(name)?.ip()) {
        return Err(format!("{name} 规则类型或版本不匹配"));
    }
    let n = u64::from_be_bytes(header[5..13].try_into().unwrap());
    let min = resource(name)?.min as u64;
    if !(min..=8_000_000).contains(&n) {
        return Err(format!("{name} 声明条数异常：{n}"));
    }
    Ok(n as usize)
}

#[derive(Serialize, Deserialize)]
pub struct Pack {
    pub rev: String,
    #[serde(skip)]
    incomplete: bool,
    date: String,
    domains: Vec<u8>,
    ips: Vec<u8>,
    #[serde(default)]
    world: Vec<u8>,
    #[serde(default)]
    ai: Vec<u8>,
    #[serde(default)]
    mainland: Vec<u8>,
    #[serde(default)]
    extra: std::collections::BTreeMap<String, Vec<u8>>,
    #[serde(skip)]
    counts: std::collections::BTreeMap<String, usize>,
}
impl Pack {
    // Retain the legacy data keys so existing encrypted caches are readable.
    fn slot(&mut self, id: &str) -> &mut Vec<u8> {
        match id {
            "CN-Domain" => &mut self.domains, "CN-IP" => &mut self.ips,
            "World-Domain" => &mut self.world, "AI-World" => &mut self.ai, "AI-CN" => &mut self.mainland,
            _ => self.extra.entry(id.to_owned()).or_default(),
        }
    }
    fn builtin() -> Self {
        let mut p = Self { rev: CATALOG.rev.clone(), date: CATALOG.date.clone(),
            incomplete: false, domains: vec![], ips: vec![], world: vec![], ai: vec![], mainland: vec![],
            extra: Default::default(), counts: Default::default() };
        for s in &CATALOG.sets {
            *p.slot(&s.id) = s.builtin().to_vec();
            p.counts.insert(s.id.clone(), s.count);
        }
        p
    }
    fn load() -> (Self, bool) {
        let file = dir().join("china-rules.dat");
        if !file.exists() { return (Self::builtin(), false); }
        let data = fs::read(file).ok().and_then(|b| protect(b, false).ok())
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok());
        if let Some(mut p) = data {
            for s in &CATALOG.sets {
                if p.slot(&s.id).is_empty() {
                    *p.slot(&s.id) = s.builtin().to_vec();
                    p.incomplete = true;
                }
            }
            if p.refresh_counts().is_ok() { return (p, false); }
        }
        (Self::builtin(), true)
    }
    fn refresh_counts(&mut self) -> R<()> {
        for s in &CATALOG.sets {
            let n = mrs_count(self.slot(&s.id), &s.id)?;
            self.counts.insert(s.id.clone(), n);
        }
        Ok(())
    }
    pub fn file(&self, name: &str) -> R<(String, &[u8], usize)> {
        let s = resource(name)?;
        let bytes = match name {
            "CN-Domain" => &self.domains, "CN-IP" => &self.ips, "World-Domain" => &self.world,
            "AI-CN" => &self.mainland, "AI-World" => &self.ai,
            _ => self.extra.get(name).ok_or("缺少扩展规则")?,
        };
        Ok((s.filename(), bytes, self.counts[name]))
    }
    fn info(&self, warning: bool) -> V {
        let mut out=json!({"rev":self.rev,"date":self.date,"incomplete":self.incomplete,
            "fallback":warning,"builtin":self.rev==CATALOG.rev && !self.incomplete});
        for s in &CATALOG.sets {
            out[&s.key]=json!(self.counts[&s.id]);
            if let Ok((_, data, _)) = self.file(&s.id) {
                out["sizes"][&s.id] = json!(data.len());
            }
        }
        out
    }
    fn copy(&self, path: &Path, names: &[String]) -> R<()> {
        for name in names {
            let (file, bytes, _) = self.file(name)?;
            fs::write(path.join(file), bytes).map_err(err)?;
        }
        Ok(())
    }
}
pub type Mounted = (String, Vec<(String, usize)>);
pub fn configure(cfg: &mut V, folder: &Path, settings: &V, mut other: V) -> R<Mounted> {
    let normal = settings["mode"] == "rule";
    let mut providers = json!({});
    append(&mut cfg["rules"], &mut providers, settings, normal, other.is_array())?;
    if other.is_array() {
        append(&mut other, &mut providers, settings, !normal, true)?;
        // Keep normal rules flat so /connections exposes the actual match.
        let current=cfg["rules"].take();
        let (mut domestic,global)=if normal{(current,other)}else{(other,current)};
        cfg["sub-rules"] = json!({"NX-START":global,"NX-LOCAL":["MATCH,DIRECT"]});
        let rows = domestic.as_array_mut().unwrap();
        rows.insert(0, json!("SUB-RULE,(OR,((NETWORK,udp),(NETWORK,tcp))),NX-LOCAL"));
        rows.insert(0, json!("SUB-RULE,(OR,((NETWORK,tcp),(NETWORK,udp))),NX-START"));
        cfg["rules"]=domestic;
    }
    // Windows CONNECT/SOCKS often supplies only a hostname. Keep the CN-IP
    // fallback independent of the selected proxy's DNS and foreign CDN view.
    // Explicit domain/AI rules still precede the IP fallback in the route table.
    let domestic = json!(["system", "223.5.5.5", "119.29.29.29"]);
    let remote = json!(["https://1.1.1.1/dns-query#NEXUS", "https://8.8.8.8/dns-query#NEXUS"]);
    let mut policy = json!({"+.local":["system"], "+.lan":["system"]});
    if providers.get("CN-Domain").is_some() {
        policy["rule-set:CN-Domain"] = domestic.clone();
    }
    policy["rule-set:LAN-Domain"] = json!(["system"]);
    let local_lookup = (providers.get("World-Domain").is_some() || providers.get("World-Extra").is_some())
        && settings["cnLookup"] != "proxy";
    if local_lookup {
        for id in ["World-Domain","World-Extra","GreatFire-Domain","Google-Domain","AI-World"] {
            if providers.get(id).is_some() { policy[format!("rule-set:{id}")] = remote.clone(); }
        }
    }
    // No DNS listener or system DNS change. Proxy-only lookups remain opt-in.
    cfg["dns"] = json!({
        "enable":true, "ipv6":cfg["ipv6"], "enhanced-mode":"redir-host", "cache-algorithm":"arc",
        "proxy-server-nameserver":domestic, "direct-nameserver":domestic,
        "direct-nameserver-follow-policy":false,
        "nameserver": if local_lookup { &domestic } else { &remote },
        "nameserver-policy": policy
    });
    if providers.as_object().unwrap().is_empty() {
        return Ok(Mounted::default());
    }
    let (p, _) = Pack::load();
    let names: Vec<_> = providers.as_object().unwrap().keys().cloned().collect();
    p.copy(folder, &names)?;
    let mut mounted = Vec::new();
    for name in names {
        let count = p.file(&name)?.2;
        mounted.push((name, count));
    }
    cfg["rule-providers"] = providers;
    Ok((p.rev, mounted))
}
fn append(base: &mut V, providers: &mut V, settings: &V, normal: bool, switchable: bool) -> R<()> {
    let rules = base.as_array_mut().ok_or("分流配置错误")?;
    let last = rules.pop().ok_or("缺少兜底规则")?;
    mount(providers, "LAN-Domain")?;
    let pos = rules.iter().position(|r| r == "DOMAIN-SUFFIX,lan,DIRECT").ok_or("局域网规则未就绪")?;
    rules.insert(pos + 1, json!("RULE-SET,LAN-Domain,DIRECT"));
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
            mount(providers, "AI-CN")?;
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
        mount(providers, "AI-World")?;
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
        mount(providers, "CN-Domain")?;
        mount(providers, "CN-IP")?;
        rules.push(json!("RULE-SET,CN-Domain,DIRECT"));
        // Honor known domestic destinations first (including IPs resolved
        // by earlier rules). Avoid a blocking DoH query for known foreign sites.
        rules.push(json!("RULE-SET,CN-IP,DIRECT,no-resolve"));
        let world_only = last == "MATCH,DIRECT" && settings["worldList"] == true;
        if last == "MATCH,NEXUS" || world_only {
            // Never trigger DNS just to classify a service IP. Domestic matches win.
            if settings["serviceIPs"] == true {
                for id in ["Telegram-IP","Google-IP","Meta-IP","X-IP","Netflix-IP"] {
                    mount(providers, id)?;
                    rules.push(json!(format!("RULE-SET,{id},NEXUS,no-resolve")));
                }
            }
            let compact = ["Google-Domain", "GreatFire-Domain", "World-Extra"];
            let ids: &[&str] = if settings["compactWorld"] == true { &compact } else { &["World-Domain"] };
            for id in ids {
                mount(providers, id)?;
                rules.push(json!(format!("RULE-SET,{id},NEXUS")));
            }
            // The early DIRECT gate stops unlisted hosts *before* the resolving
            // CN-IP rule. Disabling it restores mainland bypass without a reload.
            if switchable {
                rules.push(json!("MATCH,DIRECT"));
                rules.push(json!("RULE-SET,CN-IP,DIRECT"));
                rules.push(json!("MATCH,NEXUS"));
                return Ok(());
            }
            if !world_only {
                rules.push(json!("RULE-SET,CN-IP,DIRECT"));
            }
        }
    }
    rules.push(last);
    Ok(())
}
fn validate(core: &Path, folder: &Path, set: &Resource, file: &str) -> R<()> {
    let kind = set.kind();
    // A failed conversion must never reuse the previous provider's text.
    let out = folder.join("verify.txt");
    if out.try_exists().map_err(err)? { fs::remove_file(&out).map_err(err)?; }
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
    if fs::metadata(&out).map_err(err)?.len() > 64 * 1024 * 1024 {
        return Err("规则异常膨胀".into());
    }
    let data = fs::read_to_string(out).map_err(err)?;
    let n = data.lines().count();
    if n < set.min
        || data
            .lines()
            .any(|v| matches!(v, "+" | "+." | "*" | "0.0.0.0/0" | "::/0"))
    {
        return Err("规则数量或范围异常，保留原规则".into());
    }
    Ok(())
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
pub fn action(op:&str,out:&Progress,commit:impl FnOnce(&Pack,&Pack,&dyn Fn()->R<()>)->R<(usize,usize)>)->R<V>{
    let _lock=UPDATE.try_lock().map_err(|_|"正在更新规则")?;
    let file=dir().join("china-rules.dat");
    let (old,fallback)=Pack::load();
    let finish = |next: &Pack, persist: &dyn Fn()->R<()>| -> R<V> {
        let (mounted, changed) = commit(&old, next, persist)?;
        let mut result = next.info(false);
        result["mounted"] = json!(mounted);
        result["changed"] = json!(changed);
        Ok(result)
    };
    if op=="reset"{
        let base=Pack::builtin();
        return finish(&base,&||if file.exists(){fs::remove_file(&file).map_err(err)}else{Ok(())});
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
    if rev == old.rev && !fallback && !old.incomplete {
        return finish(&old,&||Ok(()));
    }
    let date = meta["commit"]["committer"]["date"]
        .as_str()
        .filter(|s| s.len() == 20 && s.ends_with('Z'))
        .ok_or("规则日期格式异常")?;
    if date < old.date.as_str() {
        return Err("远程版本早于本地，已保留现有规则".into());
    }
    let base = format!("https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/{rev}/geo");
    let mut pack = Pack::builtin();
    pack.rev = rev.into();
    pack.date = date.into();
    for (i, s) in CATALOG.sets.iter().enumerate() {
        let step = format!("{}/{} {}", i+1, CATALOG.sets.len(), s.title);
        *pack.slot(&s.id) = get(&c,&format!("{base}/{}.mrs",s.path),8<<20,&step,out)?;
    }
    stage(out,"核对 MRS 文件头和规则类型",0,0);
    pack.refresh_counts()?;
    let (core, _) = Kind::Mihomo.resolve()?;
    let folder = dir().join(uuid::Uuid::new_v4().simple().to_string());
    fs::create_dir(&folder).map_err(err)?;
    let ok = (|| -> R<()> {
        let names: Vec<_> = CATALOG.sets.iter().map(|s|s.id.clone()).collect();
        pack.copy(&folder, &names)?;
        for (index, name) in names.iter().enumerate() {
            let (file, bytes, _) = pack.file(name)?;
            let step = format!("内核校验 {name} · {}/{}", index + 1, names.len());
            stage(out, &step, 0, 0);
            if !fallback && !old.incomplete && bytes == old.file(name)?.1 { continue; }
            validate(&core, &folder, resource(name)?, &file)
                .map_err(|reason|format!("{name}：{reason}"))?;
        }
        Ok(())
    })();
    for name in filenames().chain(std::iter::once("verify.txt".to_string())) {
        let _ = fs::remove_file(folder.join(name));
    }
    let _ = fs::remove_dir(&folder);
    ok?;
    stage(out,"切换规则并回读生效条数",0,0);
    let data=protect(serde_json::to_vec(&pack).map_err(|_|"规则打包失败")?,true)?;
    finish(&pack,&||write_file(&file,&data))
}
