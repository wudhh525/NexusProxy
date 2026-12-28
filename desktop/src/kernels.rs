use crate::platform::*;
use reqwest::{blocking::Client, redirect::Policy};
use semver::Version;
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Mihomo,
    Xray,
}
use Kind::*;
static UPDATING: Mutex<()> = Mutex::new(());
fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
// Keep the exact verified file open with FILE_SHARE_READ only. A changed file ID,
// version or expected digest is never accepted from the cache.
type Verified = (fs::File, (u32, u32, u32, u64), String);
static M_LOCK: Mutex<Option<Verified>> = Mutex::new(None);
static X_LOCK: Mutex<Option<Verified>> = Mutex::new(None);
fn verified(path: &Path, expected: &str, slot: &Mutex<Option<Verified>>) -> bool {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    };
    let mut cached = slot.lock().unwrap();
    let Ok(mut file) = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return false;
    };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return false;
    }
    let id = (
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        (info.nFileSizeHigh as u64) << 32 | info.nFileSizeLow as u64,
    );
    if id.3 > 200_000_000 {
        return false;
    }
    if (id.1 != 0 || id.2 != 0)
        && cached
            .as_ref()
            .is_some_and(|(_, old, h)| *old == id && h == expected)
    {
        return true;
    }
    let mut hash = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hash.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    if format!("{:x}", hash.finalize()) != expected {
        return false;
    }
    *cached = Some((file, id, expected.into()));
    true
}
fn stable(s: &str) -> R<Version> {
    let v = Version::parse(s).map_err(|_| "版本格式异常")?;
    if !v.pre.is_empty() || !v.build.is_empty() || s != v.to_string() {
        return Err("只接受正式版本".into());
    }
    Ok(v)
}
// Called only by the installed uninstaller, before any UI, startup or proxy changes.
// Never enumerate by wildcard outside our own versioned runtime files.
pub fn uninstall_runtime() -> i32 {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT};

    fn plain(meta: &fs::Metadata) -> bool {
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
    }
    fn versioned(name: &str, prefix: &str, suffix: &str) -> bool {
        name.strip_prefix(prefix).and_then(|v| v.strip_suffix(suffix))
            .is_some_and(|v| stable(v).is_ok())
    }
    fn files(path: &Path, pick: impl Fn(&str) -> bool) -> std::io::Result<Vec<PathBuf>> {
        let mut found = vec![];
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_name().to_str().is_some_and(&pick) {
                let meta = entry.metadata()?;
                if meta.is_file() && plain(&meta) { found.push(entry.path()); }
            }
        }
        Ok(found)
    }
    fn cleanup(root: &Path) -> std::io::Result<()> {
        let mut remove = files(root, |n| versioned(n,"mihomo-",".exe") || versioned(n,"xray-",".exe"))?;
        let cache = root.join("updates");
        if cache.try_exists()? && plain(&cache.symlink_metadata()?) && cache.is_dir() {
            remove.extend(files(&cache, |n| versioned(n,"NexusProxy-","-Setup-x64.exe"))?);
        }
        remove.extend(files(root, |n| matches!(n,
            "mihomo-channel.dat" | "mihomo-channel.bak" | "xray-channel.dat" | "xray-channel.bak"))?);
        // Check for running older portable cores before removing any component.
        for p in &remove {
            fs::OpenOptions::new().write(true).share_mode(0)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(p)?;
        }
        for p in remove { fs::remove_file(p)?; }
        if cache.symlink_metadata().is_ok_and(|m| m.is_dir() && plain(&m)) {
            let _ = fs::remove_dir(cache); // empty only
        }
        Ok(())
    }
    let root = dir();
    let installed = root.with_file_name("Programs").join("NexusProxy");
    if std::env::current_exe().ok().as_ref() != Some(&installed.join("NexusProxy.exe"))
        || !installed.join("Uninstall.exe").is_file() { return 4; }
    match root.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 0,
        Ok(m) if m.is_dir() && plain(&m) => (),
        _ => return 4,
    }
    // Exclusive sharing also protects the proxy recovery helper and portable copies.
    let guard = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
        .share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(root.join("proxy.lock"));
    let Ok(_guard) = guard else { return 2; };
    if !matches!(root.join("restore.json").try_exists(), Ok(false)) { return 3; }
    if cleanup(&root).is_err() { return 4; }
    0
}
struct Release {
    version: String,
    url: String,
    size: u64,
    digest: String,
    notes: String,
}
fn client() -> R<Client> {
    Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(150))
        .redirect(Policy::custom(|r| {
            if r.previous().len() < 5
                && r.url().scheme() == "https"
                && matches!(
                    r.url().host_str(),
                    Some(
                        "github.com"
                            | "api.github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "github-releases.githubusercontent.com"
                    )
                )
            {
                r.follow()
            } else {
                r.stop()
            }
        }))
        .user_agent(concat!("NexusProxy/",env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "无法创建更新连接".into())
}
fn request(c: &Client, url: &str, max: u64, out:&Progress) -> R<Vec<u8>> {
    let r = c
        .get(url)
        .timeout(Duration::from_secs(if max < 5_000_000 { 25 } else { 150 }))
        .send()
        .map_err(|_| "连接 GitHub 失败，请检查网络或代理")?;
    if !r.status().is_success() {
        return Err(format!("GitHub 返回 {}，请稍后重试", r.status().as_u16()));
    }
    download(r,max,if max>5_000_000{"下载内核"}else{"读取版本信息"},out)
}
impl Kind {
    fn id(self) -> &'static str {
        if self == Mihomo {
            "mihomo"
        } else {
            "xray"
        }
    }
    fn repo(self) -> &'static str {
        if self == Mihomo {
            "MetaCubeX/mihomo"
        } else {
            "XTLS/Xray-core"
        }
    }
    fn builtin(self) -> (&'static str, &'static str, &'static [u8]) {
        match self {
            Mihomo => (
                "1.19.35",
                "c9fd94ddd922bbf0151d046f3b3db4f4be02da9f8bfc32cf288acde0cd507f27",
                include_bytes!("../../core.gz"),
            ),
            Xray => (
                "26.11.9",
                "1ca7a2cf61ba2c5d20b21a80d405b57933939751081cb289f07bd8ddf7cc3185",
                include_bytes!("../../xcore.gz"),
            ),
        }
    }
    fn state(self) -> PathBuf {
        dir().join(format!("{}-channel.dat", self.id()))
    }
    fn exe(self, v: &str) -> PathBuf {
        dir().join(format!("{}-{v}.exe", self.id()))
    }
    fn slot(self) -> &'static Mutex<Option<Verified>> {
        if self == Mihomo {
            &M_LOCK
        } else {
            &X_LOCK
        }
    }
    fn selected(self) -> R<String> {
        let f = self.state();
        let base = self.builtin().0;
        if !f.exists() {
            return Ok(base.into());
        }
        let data = protect(fs::read(f).map_err(err)?, false)?;
        let (id, v, h): (String, String, String) =
            serde_json::from_slice(&data).map_err(|_| "内核记录异常")?;
        if id != self.id()
            || stable(&v)? <= stable(base)?
            || !verified(&self.exe(&v), &h, self.slot())
        {
            return Err("更新内核校验失败".into());
        }
        Ok(v)
    }
    pub fn resolve(self) -> R<(PathBuf, String)> {
        // An active connection, a probe and the rule validator can cold-start
        // together. Only one may extract a given core: after verification its
        // open FILE_SHARE_READ handle deliberately blocks a second replacement.
        static M_READY: Mutex<()> = Mutex::new(());
        static X_READY: Mutex<()> = Mutex::new(());
        let gate = match self { Mihomo => &M_READY, Xray => &X_READY };
        let _guard = gate.lock().map_err(|_| "内核初始化中断，请重新启动应用")?;
        let (base, h, gz) = self.builtin();
        if let Ok(v) = self.selected() {
            if v != base {
                return Ok((self.exe(&v), v));
            }
        }
        let p = self.exe(base);
        if !verified(&p, h, self.slot()) {
            let mut data = vec![];
            flate2::read::GzDecoder::new(gz)
                .read_to_end(&mut data)
                .map_err(err)?;
            if sha(&data) != h {
                return Err("内置内核完整性校验失败".into());
            }
            write_file(&p, &data)?;
            if !verified(&p, h, self.slot()) {
                return Err("内核落盘校验失败".into());
            }
        }
        Ok((p, base.into()))
    }
    fn latest(self, c: &Client,out:&Progress) -> R<Release> {
        let repo = self.repo();
        let data = request(
            c,
            &format!("https://api.github.com/repos/{repo}/releases/latest"),
            4 * 1024 * 1024,out,
        )?;
        let r: V = serde_json::from_slice(&data).map_err(|_| "GitHub 响应不是发布信息")?;
        if r["prerelease"] != false || r["draft"] != false {
            return Err("非稳定版，未安装".into());
        }
        let version = r["tag_name"]
            .as_str()
            .and_then(|s| s.strip_prefix('v'))
            .ok_or("版本信息异常")?
            .to_owned();
        stable(&version)?;
        let assets = r["assets"].as_array().ok_or("未找到发布文件")?;
        let names = if self == Mihomo {
            vec![
                format!("mihomo-windows-amd64-compatible-v{version}.zip"),
                format!("mihomo-windows-amd64-v1-v{version}.zip"),
            ]
        } else {
            vec!["Xray-windows-64.zip".into()]
        };
        for name in names {
            if let Some(a) = assets.iter().find(|a| a["name"] == name) {
                let url = format!("https://github.com/{repo}/releases/download/v{version}/{name}");
                let size = a["size"]
                    .as_u64()
                    .filter(|n| (1_000_000..=100_000_000).contains(n))
                    .ok_or("发布包大小异常")?;
                let digest = a["digest"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("sha256:"))
                    .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or("缺少官方 SHA-256，未安装")?
                    .to_ascii_lowercase();
                if a["browser_download_url"] != url || a["state"] != "uploaded" {
                    return Err("发布来源或状态异常".into());
                }
                return Ok(Release {
                    version,
                    url,
                    size,
                    digest,
                    notes:r["body"].as_str().unwrap_or("").chars().take(6000).collect(),
                });
            }
        }
        Err("官方未提供匹配的 Windows x64 兼容包".into())
    }
    fn unpack(self, c: &Client, r: &Release,out:&Progress) -> R<Vec<u8>> {
        let data = request(c, &r.url, r.size,out)?;
        stage(out,"验证发布包 SHA-256 并解压",0,0);
        if data.len() as u64 != r.size || sha(&data) != r.digest {
            return Err("发布包 SHA-256 不匹配，已取消".into());
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| "无效的 ZIP 文件")?;
        let name = if self == Xray {
            "xray.exe"
        } else if r.url.contains("-compatible-") {
            "mihomo-windows-amd64-compatible.exe"
        } else {
            "mihomo-windows-amd64-v1.exe"
        };
        let exe = archive
            .by_name(name)
            .map_err(|_| "压缩包中未找到预期内核")?;
        let n = exe.size();
        if !(1_000_000..=200_000_000).contains(&n) {
            return Err("内核大小异常".into());
        }
        let mut b = Vec::new();
        exe.take(n + 1)
            .read_to_end(&mut b)
            .map_err(|_| "解压失败")?;
        if b.len() != n as usize || !b.starts_with(b"MZ") {
            return Err("无效的 Windows 内核文件".into());
        }
        Ok(b)
    }
    fn verify(self, p: &Path, version: &str) -> R<()> {
        for test in [false, true] {
            let args: &[&str] = match (self, test) {
                (Mihomo, false) => &["-v"],
                (Xray, false) => &["version"],
                (Mihomo, true) => &["-t", "-f", "-"],
                (Xray, true) => &["run", "-test", "-format", "json", "-config", "stdin:"],
            };
            let mut ch = Command::new(p)
                .args(args)
                .current_dir(dir())
                .env_remove("CLASH_CONFIG_STRING")
                .creation_flags(0x08000000)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(err)?;
            let _job = bind(&ch).map_err(|e| {
                let _ = ch.kill();
                e
            })?;
            let mut stdin = ch.stdin.take().unwrap();
            if test {
                stdin
                    .write_all(if self == Mihomo {
                        br#"{"rules":["MATCH,DIRECT"]}"#
                    } else {
                        br#"{"outbounds":[{"protocol":"blackhole"}]}"#
                    })
                    .map_err(err)?
            }
            drop(stdin);
            let start = Instant::now();
            while ch.try_wait().map_err(err)?.is_none() {
                if start.elapsed() > Duration::from_secs(10) {
                    let _ = ch.kill();
                    return Err("内核自检超时".into());
                }
                thread::sleep(Duration::from_millis(40))
            }
            let result = ch.wait_with_output().map_err(err)?;
            let info = String::from_utf8_lossy(&result.stdout);
            if !result.status.success()
                || (!test
                    && (!info.to_lowercase().starts_with(self.id())
                        || !info
                            .split_whitespace()
                            .any(|s| s.trim_start_matches('v') == version)
                        || !info.contains("windows/amd64") && !info.contains("windows amd64")))
            {
                return Err("内核版本、架构或配置自检失败，已保留原版本".into());
            }
        }
        Ok(())
    }
    fn install(self, c: &Client, r: &Release,out:&Progress) -> R<()> {
        let bytes = self.unpack(c,r,out)?;
        let file = self.exe(&r.version);
        let digest=sha(&bytes);
        let candidate=Mutex::new(None);
        stage(out,"校验落盘文件与内核版本",0,0);
        if !verified(&file,&digest,&candidate) {
            write_file(&file,&bytes)?;
            if !verified(&file,&digest,&candidate){return Err("内核落盘校验失败，未启动".into());}
        }
        drop(bytes);
        // Hold the checked file handle throughout self-test and state commit.
        self.verify(&file,&r.version)?;
        if self.state().exists() && self.selected().is_ok(){
            write_file(&self.state().with_extension("bak"),&fs::read(self.state()).map_err(err)?)?;
        }
        let meta = serde_json::to_vec(&(self.id(), &r.version, digest)).unwrap();
        write_file(&self.state(), &protect(meta, true)?)
    }
}
pub fn signed_manifest(bytes:&[u8])->R<V>{
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let envelope:V=serde_json::from_slice(bytes).map_err(|_|"不是有效的发布清单")?;
    let decode=|k:&str|STANDARD.decode(envelope[k].as_str().unwrap_or("")).map_err(|_|"清单编码错误");
    let raw=decode("data")?;
    let sig=decode("signature")?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED,include_bytes!("../updates.pub"))
        .verify(&raw,&sig).map_err(|_|"发布签名无效，拒绝下载")?;
    let m:V=serde_json::from_slice(&raw).map_err(|_|"清单数据不完整")?;
    if m["platform"]!="windows-x64"||m["product"]!="app.nexusproxy.win"||!m["bytes"].as_u64().is_some_and(|n|(1_000_000..=150_000_000).contains(&n)){
        return Err("不是适用当前应用的发布包".into());
    }
    stable(m["version"].as_str().unwrap_or(""))?;
    Ok(m)
}
fn app_update(data:&V,out:&Progress)->R<V>{
    let feed=reqwest::Url::parse(data["feed"].as_str().unwrap_or("")).map_err(|_|"请配置 HTTPS 清单地址")?;
    if feed.scheme()!="https" || feed.password().is_some() || !feed.username().is_empty() || feed.fragment().is_some(){return Err("需要有效的 HTTPS 发布清单地址".into());}
    let c=Client::builder().https_only(true).referer(false).redirect(Policy::limited(4))
        .connect_timeout(Duration::from_secs(10)).timeout(Duration::from_secs(180))
        .user_agent(concat!("NexusProxy/",env!("CARGO_PKG_VERSION"))).build().map_err(|_|"连接初始化失败")?;
    let get=|url:reqwest::Url,step:&str,limit,sec|{
        stage(out,step,0,0);
        let r=c.get(url).timeout(Duration::from_secs(sec)).send().map_err(|_|format!("{step}：连接失败或超时"))?;
        if !r.status().is_success(){return Err(format!("{step}：HTTP {}",r.status().as_u16()));}
        download(r,limit,step,out)
    };
    let m=signed_manifest(&get(feed.clone(),"检查应用发布签名",128*1024,20)?)?;
    let latest=m["version"].as_str().ok_or("缺少版本号")?;
    let current=env!("CARGO_PKG_VERSION");
    let available=stable(latest)?>stable(current)?;
    let mut result=json!({"current":current,"latest":latest,"available":available,"notes":m["notes"]});
    if available && data["action"]=="update" {
        let name=format!("NexusProxy-{latest}-Setup-x64.exe");
        let addr=feed.join(&name).map_err(|_|"下载地址错误")?;
        let size=m["bytes"].as_u64().ok_or("缺少文件大小")?;
        let bytes=get(addr,"下载应用安装包",size,180)?;
        if bytes.len() as u64!=size || sha(&bytes)!=m["sha256"]{return Err("应用更新文件校验失败，已保留原版本".into());}
        let dest=dir().join("updates");
        fs::create_dir_all(&dest).map_err(err)?;
        let path=dest.join(&name);
        write_file(&path,&bytes)?;
        drop(bytes);
        if !verified(&path,m["sha256"].as_str().unwrap_or(""),&Mutex::new(None)){return Err("安装包写入校验失败".into());}
        result["path"]=json!(path);
    }
    Ok(result)
}
pub fn control(data: V,out:&Progress) -> R<V> {
    if data["kind"]=="app"{return app_update(&data,out);}
    let k = match data["kind"].as_str() {
        Some("mihomo") => Mihomo,
        Some("xray") => Xray,
        _ => return Err("未知内核".into()),
    };
    let op = data["action"].as_str().unwrap_or("");
    let _lock = UPDATING.try_lock().map_err(|_| "已有更新任务，请稍候")?;
    let base = k.builtin().0;
    let backup=k.state().with_extension("bak");
    if op=="rollback" {
        let prev=fs::read(&backup).map_err(|_|"无可用的上个版本")?;
        let (id,v,h):(String,String,String)=serde_json::from_slice(&protect(prev.clone(),false)?).map_err(|_|"回退记录损坏")?;
        let checked=Mutex::new(None);
        if id!=k.id() || stable(&v)?<=stable(base)? || !verified(&k.exe(&v),&h,&checked){return Err("历史内核校验失败，已保留当前版本".into());}
        k.verify(&k.exe(&v),&v)?;
        write_file(&k.state(),&prev)?;
        let _=fs::remove_file(&backup);
    }
    if op == "reset" && k.state().exists() {
        fs::remove_file(k.state()).map_err(err)?;
    }
    let selected = k.selected();
    let invalid = selected.is_err();
    let mut current = selected.unwrap_or_else(|_| base.into());
    let mut latest = String::new();
    let mut installed = false;
    let mut notes=String::new();
    if matches!(op, "check" | "update") {
        let c = client()?;
        let r = k.latest(&c,out)?;
        notes=r.notes.clone();
        latest = r.version.clone();
        if op == "update" && stable(&latest)? > stable(&current)? {
            k.install(&c, &r,out)?;
            current = latest.clone();
            installed = true;
        }
    }
    let available = !latest.is_empty() && stable(&latest)? > stable(&current)?;
    Ok(
        json!({"notes":notes,"previous":backup.exists()&&k.state().exists(),"current":current,"base":base,"latest":latest,"installed":installed,"available":available,"invalid":invalid&&!installed}),
    )
}

#[cfg(test)]
mod speed_checks {
    use super::*;
    #[test]
    fn repeated_verification() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(uuid::Uuid::new_v4().simple().to_string());
        fs::create_dir_all(&root).unwrap();
        let items = [Mihomo, Xray].map(|k| {
            let (_, h, gz) = k.builtin();
            let file = root.join(k.id());
            std::io::copy(
                &mut flate2::read::GzDecoder::new(gz),
                &mut fs::File::create(&file).unwrap(),
            )
            .unwrap();
            (file, h, Mutex::new(None))
        });
        for (p, h, lock) in &items {
            assert!(verified(p, h, lock));
            assert!(!verified(p, "bad", lock));
        }
        let mut old = vec![];
        let mut new = vec![];
        for _ in 0..100 {
            let start = Instant::now();
            for (p, h, _) in &items {
                assert_eq!(sha(&fs::read(p).unwrap()), *h);
            }
            old.push(start.elapsed().as_nanos());
            let start = Instant::now();
            for (p, h, lock) in &items {
                assert!(verified(p, h, lock));
            }
            new.push(start.elapsed().as_nanos());
        }
        for (path, _, slot) in items {
            assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
            drop(slot);
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(root).unwrap();
        old.sort();
        new.sort();
        println!(
            "100 verification iterations old/new median ns: {} / {}; p95 {} / {}",
            old[49], new[49], old[94], new[94]
        );
    }
}
