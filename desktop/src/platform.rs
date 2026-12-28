use serde::{Deserialize, Serialize};

use std::{
    env, fs,
    io::{self, Write},
    os::windows::{ffi::OsStrExt, io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    ptr::*,
};
use windows_sys::Win32::{
    Foundation::*,
    Networking::WinInet::*,
    Security::Cryptography::*,
    Storage::FileSystem::*,
    System::{JobObjects::*, Threading::*},
};
use winreg::{enums::*, RegKey};
pub type R<T> = Result<T, String>;
pub type Progress = Option<tauri::ipc::Channel<serde_json::Value>>;
pub fn stage(out:&Progress,step:&str,bytes:u64,total:u64) {
    if let Some(channel)=out {
        let _=channel.send(serde_json::json!({"step":step,"bytes":bytes,"total":total}));
    }
}
pub fn download(mut r:reqwest::blocking::Response,max:u64,step:&str,out:&Progress)->R<Vec<u8>>{
    use std::io::Read;
    let total=r.content_length().unwrap_or(0);
    if total>max{return Err(format!("{step}：响应超出限制"));}
    let mut buf=[0u8;32768];
    let mut data=Vec::with_capacity(total.min(4<<20) as usize);
    let mut last=std::time::Instant::now();
    stage(out,step,0,total);
    loop{
        let n=r.read(&mut buf).map_err(|_|format!("{step}：网络中断或读取超时"))?;
        if n==0{break;}
        if (data.len()+n) as u64>max{return Err(format!("{step}：响应过大"));}
        data.extend_from_slice(&buf[..n]);
        if last.elapsed().as_millis()>=250{stage(out,step,data.len() as u64,total);last=std::time::Instant::now();}
    }
    if data.is_empty()||total!=0&&data.len() as u64!=total{return Err(format!("{step}：下载不完整"));}
    stage(out,step,data.len() as u64,total);
    Ok(data)
}
// Windows can retry a refused localhost connection for seconds while the
// child is still binding. Bound each readiness attempt, not the startup budget.
pub fn local_stream(port: u16) -> io::Result<std::net::TcpStream> {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(12),
    )
}
pub fn dir() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("LocalAppData")).join("NexusProxy")
}
pub fn err(e: io::Error) -> String {
    e.to_string()
}
fn os_err() -> String {
    err(io::Error::last_os_error())
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
pub fn write_file(p: &Path, data: &[u8]) -> R<()> {
    fs::create_dir_all(dir()).map_err(err)?;
    let tmp=p.with_extension(format!("{}.new",uuid::Uuid::new_v4().simple()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;
    let written=f.write_all(data).and_then(|_|f.sync_all());
    drop(f);
    if let Err(e)=written {
        let _=fs::remove_file(&tmp);
        return Err(err(e));
    }
    if unsafe {MoveFileExW(wide(&tmp).as_ptr(),wide(p).as_ptr(),MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)}==0{
        let e=os_err();
        let _=fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

// Keep one encrypted, last-known-readable snapshot. Never overwrite an unreadable
// profile with defaults, nor rotate a corrupt file over the known good copy.
fn valid_profile(data: &serde_json::Value) -> bool {
    ["nodes", "subs", "rules"].iter().all(|k| data[*k].is_array())
}
fn decode_profile(raw: &[u8]) -> R<serde_json::Value> {
    let data = serde_json::from_slice(raw).map_err(|_| "配置格式损坏")?;
    if !valid_profile(&data) { return Err("配置缺少必要字段".into()); }
    Ok(data)
}
fn profile_bytes(p: &Path) -> R<serde_json::Value> {
    decode_profile(&protect(fs::read(p).map_err(err)?, false)?)
}
pub fn load_profile()->R<(serde_json::Value,bool)> {
    let path=dir().join("profile.dat");
    let backup=dir().join("profile.bak");
    if !path.try_exists().map_err(err)? && !backup.try_exists().map_err(err)? {
        return Ok((serde_json::Value::Null,false));
    }
    if let Ok(profile)=profile_bytes(&path){return Ok((profile,false));}
    let profile=profile_bytes(&backup).map_err(|_|"配置与备份不可读取，已禁止覆盖。请检查 Windows 用户及文件权限")?;
    if path.exists() {
        write_file(&dir().join("profile.damaged"),&fs::read(&path).map_err(err)?)?;
    }
    write_file(&path,&fs::read(&backup).map_err(err)?)?;
    Ok((profile,true))
}
pub fn save_profile(data: &serde_json::Value) -> R<()> {
    if !valid_profile(data) { return Err("不完整的配置，未保存".into()); }
    let path = dir().join("profile.dat");
    let backup = dir().join("profile.bak");
    let plain = serde_json::to_vec(data).map_err(|_| "序列化设置失败")?;
    if path.try_exists().map_err(err)? {
        let prior = fs::read(&path).map_err(err)?;
        let old = protect(prior.clone(), false).map_err(|_| "配置已损坏，请重启恢复备份")?;
        // A repeated save must not evict the last distinct backup.
        if old == plain {
            if !backup.try_exists().map_err(err)? { write_file(&backup, &prior)?; }
            return Ok(());
        }
        decode_profile(&old).map_err(|_| "现有配置不完整，已保留备份，请重启恢复")?;
        let encrypted = protect(plain, true)?;
        write_file(&backup, &prior)?;
        write_file(&path, &encrypted)
    } else {
        let encrypted = protect(plain, true)?;
        // If the primary was removed while running, keep the remaining backup.
        if !backup.try_exists().map_err(err)? { write_file(&backup, &encrypted)?; }
        write_file(&path, &encrypted)
    }
}
pub fn protect(mut data: Vec<u8>, encrypt: bool) -> R<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_mut_ptr(),
        };
        let mut out = std::mem::zeroed::<CRYPT_INTEGER_BLOB>();
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), 1, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), 1, &mut out)
        };
        if ok == 0 {
            return Err(os_err());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
pub struct Job(isize);
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0 as HANDLE);
        }
    }
}
pub fn bind(c: &Child) -> R<Job> {
    unsafe {
        let h = CreateJobObjectW(null(), null());
        if h.is_null() {
            return Err(os_err());
        }
        let job = Job(h as isize);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(h, c.as_raw_handle()) == 0
        {
            return Err(os_err());
        }
        Ok(job)
    }
}
#[derive(Serialize, Deserialize)]
struct Backup {
    pid: u32,
    server: Option<String>,
    enabled: Option<u32>,
    ours: String,
}
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_KEY: &str = r"Software\NexusProxy";
const RUN_NAME: &str = "NexusProxy";
const ADMIN_NAME: &str = "AdminLaunch";
fn preference(key: &str, name: &str) -> R<Option<String>> {
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(key, KEY_QUERY_VALUE) {
        Ok(k) => optional(&k, name),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
fn launch_path() -> R<String> {
    env::current_exe()
        .map_err(err)?
        .into_os_string()
        .into_string()
        .map_err(|_| "无法读取程序路径".into())
}
fn launch_command(path: &str) -> String {
    format!("\"{path}\" --autostart")
}
fn own_entry(value: &str) -> bool {
    value.starts_with('"') && value.ends_with("\" --autostart") && value.matches('"').count() == 2
}
fn elevated() -> bool {
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of_val(&info) as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && info.TokenIsElevated != 0
    }
}
// Store an explicit opt-out, independent of the portable executable's versioned name.
fn wants_admin(value: Option<&str>) -> bool {
    value != Some("off")
}
fn admin_default() -> R<bool> {
    Ok(wants_admin(preference(APP_KEY, ADMIN_NAME)?.as_deref()))
}
fn loopback_port(raw: &str) -> Option<u16> {
    let u = reqwest::Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "socks5" | "socks5h")
        || !matches!(u.host_str(), Some("127.0.0.1" | "localhost"))
        || !u.username().is_empty()
        || u.password().is_some()
        || !matches!(u.path(), "" | "/")
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return None;
    }
    u.port().filter(|p| *p >= 1024)
}
pub fn proxy_hints(check: &serde_json::Value) -> R<serde_json::Value> {
    let mut ports = std::collections::BTreeSet::new();
    let mut unknown = false;
    for name in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
        for raw in [
            env::var(name).ok(),
            preference("Environment", name).ok().flatten(),
        ]
        .into_iter()
        .flatten()
        {
            if raw.trim().is_empty() {
                continue;
            }
            if let Some(port) = loopback_port(&raw) {
                ports.insert(port);
            } else {
                unknown = true
            }
        }
    }
    if !check.is_null() {
        let requested = check
            .as_u64()
            .and_then(|v| u16::try_from(v).ok())
            .ok_or("端口格式错误")?;
        if unknown || ports.len() != 1 || !ports.contains(&requested) {
            return Err("代理环境发生变化，请重新检查".into());
        }
        if std::net::TcpListener::bind(("127.0.0.1", requested)).is_err() {
            return Err(format!(
                "端口 {requested} 仍在使用或不可用。请先退出占用该端口的代理，再试一次。"
            ));
        }
        if active(requested) {
            return Err("Windows 系统代理仍指向此端口，请先在原客户端关闭系统代理".into());
        }
    }
    Ok(serde_json::json!({"ports":ports,"unknown":unknown}))
}
pub fn startup(d: &serde_json::Value) -> R<serde_json::Value> {
    let path = launch_path()?;
    let command = launch_command(&path);
    if !d.is_null() {
        let enable = d["enabled"].as_bool().ok_or("启动设置无效")?;
        let admin_value = if enable { "on" } else { "off" }.to_string();
        let (key, name, value) = match d["option"].as_str() {
            Some("auto") => {
                if enable && command.encode_utf16().count() >= 260 {
                    return Err("路径过长，请将程序移至较短的固定路径".into());
                }
                if preference(RUN_KEY, RUN_NAME)?.is_some_and(|x| !own_entry(&x)) {
                    return Err("存在其他同名启动项，已保留原设置".into());
                }
                (RUN_KEY, RUN_NAME, &command)
            }
            Some("admin") => (APP_KEY, ADMIN_NAME, &admin_value),
            _ => return Err("未知启动选项".into()),
        };
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let store = enable || name == ADMIN_NAME;
        if store {
            let (k, _) = root
                .create_subkey_with_flags(key, KEY_SET_VALUE)
                .map_err(err)?;
            k.set_value(name, value).map_err(err)?;
        } else if preference(key, name)?.is_some() {
            root.open_subkey_with_flags(key, KEY_SET_VALUE)
                .map_err(err)?
                .delete_value(name)
                .map_err(err)?;
        }
        if preference(key, name)?.as_ref() != store.then_some(value) {
            return Err("Windows 启动选项未生效".into());
        }
    }
    let entry = preference(RUN_KEY, RUN_NAME)?;
    Ok(serde_json::json!({"auto":entry.as_ref()==Some(&command),
        "other":entry.is_some_and(|x|own_entry(&x)&&x!=command),
        "admin":admin_default()?,
        "elevated":elevated()}))
}
// Request standard Windows consent only for this executable, never an external path.
pub fn request_admin_launch() -> bool {
    let Ok(path) = launch_path() else {
        return false;
    };
    if env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--admin-requested")
        || !admin_default().unwrap_or(false)
        || elevated()
    {
        return false;
    }
    let verb = wide(Path::new("runas"));
    let arg = wide(Path::new("--admin-requested"));
    let file = wide(Path::new(&path));
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            arg.as_ptr(),
            null(),
            1,
        )
    };
    result as isize > 32
}
#[cfg(test)]
mod launch_tests {
    use super::*;
    #[test]
    fn proxy_and_admin_defaults() {
        assert!(wants_admin(None) && wants_admin(Some("on")) && !wants_admin(Some("off")));
        assert_eq!(loopback_port("http://127.0.0.1:22312/"), Some(22312));
        assert_eq!(loopback_port("socks5://localhost:17890"), Some(17890));
        for addr in [
            "http://user:pass@localhost:9999",
            "http://localhost.example:4567",
            "http://127.0.0.1:80",
            "https://127.0.0.1:9999",
            "http://127.0.0.1:17890/a",
        ] {
            assert_eq!(loopback_port(addr), None)
        }
    }
    #[test]
    fn quoted_paths() {
        for i in 0..100 {
            let path = format!(r"C:\我的软件 {i}\NexusProxy.exe");
            let cmd = launch_command(&path);
            assert!(own_entry(&cmd));
            assert_eq!(cmd, format!("\"{path}\" --autostart"));
            assert!(!own_entry(&format!("{cmd} --other")));
            assert!(!own_entry(&path));
        }
    }
}
fn internet() -> R<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_READ | KEY_WRITE,
        )
        .map_err(err)
}
fn notify() {
    unsafe {
        for x in [INTERNET_OPTION_SETTINGS_CHANGED, INTERNET_OPTION_REFRESH] {
            InternetSetOptionW(null(), x, null(), 0);
        }
    }
}
fn backup() -> PathBuf {
    dir().join("restore.json")
}
fn optional<T: winreg::types::FromRegValue>(k: &RegKey, key: &str) -> R<Option<T>> {
    match k.get_value(key) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
pub fn runtime_handle() -> io::Result<fs::File> {
    fs::create_dir_all(dir())?;
    fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir().join("proxy.lock"))
}
fn proxy_lock()->R<fs::File>{
    let f=runtime_handle().map_err(err)?;
    f.lock().map_err(err)?;
    Ok(f)
}
pub fn restore(pid: Option<u32>) -> R<()> {
    let _lock=proxy_lock()?;
    restore_locked(pid)
}
fn restore_locked(pid:Option<u32>)->R<()> {
    let p = backup();
    if !p.try_exists().map_err(err)? {
        return Ok(());
    }
    let data=fs::read(&p).map_err(err)?;
    let raw=if data.starts_with(b"{"){data}else{protect(data,false)?};
    let b:Backup=serde_json::from_slice(&raw).map_err(|_|"系统代理备份损坏")?;
    if pid.is_some_and(|v| v != b.pid) {
        return Ok(());
    }
    let k = internet()?;
    if optional::<String>(&k, "ProxyServer")?.as_deref() == Some(&b.ours) {
        if optional::<u32>(&k, "ProxyEnable")? == Some(1) {
            if let Some(n) = b.enabled {
                k.set_value("ProxyEnable", &n).map_err(err)?
            } else {
                k.delete_value("ProxyEnable").map_err(err)?
            }
        }
        if let Some(s) = b.server {
            k.set_value("ProxyServer", &s).map_err(err)?
        } else {
            k.delete_value("ProxyServer").map_err(err)?
        }
        notify()
    }
    fs::remove_file(p).map_err(err)
}
pub fn active(port: u16) -> bool {
    internet().is_ok_and(|k| {
        k.get_value::<u32, _>("ProxyEnable").ok() == Some(1)
            && k.get_value::<String, _>("ProxyServer").ok() == Some(format!("127.0.0.1:{port}"))
    })
}
pub fn apply(port: u16) -> R<()> {
    let _lock=proxy_lock()?;
    restore_locked(None)?;
    let k = internet()?;
    if optional::<String>(&k, "AutoConfigURL")?.is_some_and(|s| !s.is_empty()) {
        return Err("Windows 已配置 PAC 脚本，请改用仅本地端口模式".into());
    }
    let pid = std::process::id();
    let b = Backup {
        pid,
        server: optional(&k, "ProxyServer")?,
        enabled: optional(&k, "ProxyEnable")?,
        ours: format!("127.0.0.1:{port}"),
    };
    if b.server.as_ref() == Some(&b.ours) && b.enabled == Some(1) {
        return Err("系统代理已经指向此端口，请更换端口".into());
    }
    static GUARD: std::sync::Mutex<Option<Child>> = std::sync::Mutex::new(None);
    let mut guard = GUARD.lock().map_err(|_| "代理恢复助手不可用")?;
    let running = match guard.as_mut() {
        Some(child) => child.try_wait().map_err(err)?.is_none(),
        None => false,
    };
    if !running {
        let c = Command::new(env::current_exe().map_err(err)?)
            .arg("--guard")
            .arg(pid.to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(err)?;
        *guard = Some(c);
    }
    drop(guard);
    write_file(&backup(), &protect(serde_json::to_vec(&b).unwrap(),true)?)?;
    if let Err(e) = k
        .set_value("ProxyServer", &b.ours)
        .and_then(|_| k.set_value("ProxyEnable", &1u32))
    {
        restore_locked(None)?;
        return Err(err(e));
    }
    notify();
    if !active(port) {
        restore_locked(Some(pid))?;
        return Err("Windows 未保留新的代理设置，请检查其他代理或组策略".into());
    }
    Ok(())
}
pub fn guard(pid: u32) {
    unsafe {
        let p = OpenProcess(0x00100000, 0, pid);
        if !p.is_null() {
            WaitForSingleObject(p, INFINITE);
            CloseHandle(p);
        }
        for _ in 0..5 {
            if restore(Some(pid)).is_ok() {break;}
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    }
}
