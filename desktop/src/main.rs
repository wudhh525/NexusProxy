#![windows_subsystem = "windows"]
mod ai;
mod certificate;
mod engine;
mod export;
mod exit_ip;
mod kernels;
mod keys;
mod platform;
mod rules;
mod trace;
mod xray;
use engine::*;
use platform::*;
use serde_json::{json, Value as V};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};
#[derive(Default)]
struct Session {
    active: Option<Engine>,
    probe: Option<Engine>,
    problem: String,
    meter: Arc<Meter>,
    keep: bool,
    launch: Option<V>,
    restarts: Vec<std::time::Instant>,
    failures: u8,
    generation: u64,
}
type Shared = Arc<Mutex<Session>>;
fn show(a: &AppHandle) {
    if let Some(w) = a.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.eval("window.nexusVisible?.(true)");
    }
}
fn stop(s: &mut Session) -> R<()> {
    // Keep the active session and its recovery plan intact if Windows refuses
    // the restore. A local-only session must not restore another owner's backup.
    restore(Some(std::process::id()))?;
    s.launch = None;
    s.failures = 0;
    s.restarts.clear();
    s.active = None;
    Ok(())
}
#[tauri::command]
async fn probe_exit(d: V, sink: tauri::ipc::Channel<V>) -> R<V> {
    tauri::async_runtime::spawn_blocking(move || -> R<V> {
        let id = d["selected"].as_str().ok_or("请先选择节点")?;
        if d["nodes"].as_array().map_or(0, Vec::len) != 1 || d["nodes"][0]["name"] != id {
            return Err("仅可检查单条线路".into());
        }
        let probe = Engine::start(&d, true)?;
        let mut report = match probe
            .api
            .location(id, probe.port, d["extra"] == true, &sink)
        {
            Ok(v) => v,
            Err(e) => json!({"error":e}),
        };
        if d["quality"] == true {
            let _ = sink.send(report.clone());
            if d["realDelay"] == true {
                let sample = probe.api.delay(id);
                report["cold"] = sample["cold"].clone();
                report["samples"] = if let Some(warm) = sample["warm"].as_array() {
                    V::Array(
                        (0..3)
                            .map(|i| {
                                if let Some(ms) = warm.get(i) {
                                    json!({"ms":ms})
                                } else {
                                    json!({"ms":0,"reason":sample["fallback"]})
                                }
                            })
                            .collect(),
                    )
                } else {
                    json!([sample])
                };
            } else {
                report["samples"] = V::Array((0..3).map(|_| probe.api.delay(id)).collect());
            }
        }
        return Ok(report);
    })
    .await
    .map_err(|_| "出口查询中断")?
}
fn run(state: Shared, op: String, d: V, progress:Progress) -> R<V> {
    if op == "proxyHints" {
        return proxy_hints(&d);
    }
    if op == "stopTrace" {
        trace::stop();
        return Ok(V::Null);
    }
    if op == "startup" {
        return startup(&d);
    }
    if op == "rulepack" {
        return rules::action(d.as_str().unwrap_or("info"),&progress,|old,next,persist|{
            let mut session=state.lock().map_err(|_|"代理状态不可用")?;
            if let Some(e)=session.active.as_mut(){
                match e.reload(next).and_then(|counts|persist().map(|_|counts)) {
                    Ok(counts) => Ok(counts),
                    Err(reason) => {
                        if let Err(rollback) = e.reload(old) {
                            return Err(format!("{reason}；回退未确认：{rollback}。请断开重连"));
                        }
                        Err(format!("{reason}，已回读确认原规则"))
                    }
                }
            } else {
                persist()?;
                Ok((0,0))
            }
        });
    }
    if op == "rulesLicense" {
        return Ok(json!(concat!(include_str!("../../rules/LICENSE"),"\n\nruzstd\n",include_str!("../ruzstd-LICENSE.txt"))));
    }
    if op == "kernel" {
        return kernels::control(d,&progress);
    }
    if op == "xlicense" {
        return Ok(json!(include_str!("../../xray-LICENSE.txt")));
    }
    if op == "fetch" {
        return fetch(d.as_str().unwrap_or(""));
    }
    if op == "license" {
        return Ok(json!(include_str!("../../mihomo-LICENSE.txt")));
    }
    if op == "probe" {
        let meter = Arc::new(Meter::default());
        let old = {
            let mut s = state.lock().unwrap();
            s.meter = meter.clone();
            s.probe.take()
        };
        drop(old);
        let engine = Engine::start(&d, true)?;
        let mut s = state.lock().unwrap();
        if !Arc::ptr_eq(&meter, &s.meter) || meter.stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("检测已取消".into());
        }
        s.probe = Some(engine);
        return Ok(V::Null);
    }
    if op == "end" {
        let old = {
            let mut s = state.lock().unwrap();
            s.meter = Arc::default();
            s.probe.take()
        };
        drop(old);
        return Ok(V::Null);
    }
    if matches!(op.as_str(), "aiCheck" | "checkRoutes") {
        let (port, generation, reader) = {
            let s = state.lock().unwrap();
            let e = s.active.as_ref().ok_or("请先开启代理")?;
            (e.port, s.generation, e.reader())
        };
        let before = reader.route_choices()?;
        let result = if op=="checkRoutes" { reader.check_routes()? }
            else { ai::diagnose(port, d.as_str().unwrap_or(""))? };
        let after = reader.route_choices()?;
        let s = state.lock().unwrap();
        if before != after || s.active.is_none() || s.generation != generation {
            return Err("诊断中线路发生改变，请重测".into());
        }
        return Ok(result);
    }
    if op == "running" {
        return Ok(json!(state.lock().unwrap().active.is_some()));
    }
    if op == "status" {
        let (reader, generation) = {
            let mut s = state.lock().unwrap();
            let Some(e) = s.active.as_ref() else {
                return Ok(json!({"running":false,"error":std::mem::take(&mut s.problem)}));
            };
            (e.reader(), s.generation)
        };
        let mut snap = if d == "idle" { reader.idle_status()? } else { reader.snapshot(d == true)? };
        let mut s = state.lock().unwrap();
        if s.generation != generation || s.active.is_none() {
            return Err("线路已切换".into());
        }
        snap["generation"] = json!(generation);
        if d == "idle" { snap["ruleCounts"] = s.active.as_ref().unwrap().rule_counts(); }
        if let Some(plan) = &s.launch {
            for key in ["mode", "worldList", "unmatched", "chinaRules"] {
                snap[key] = plan[key].clone();
            }
        }
        snap["error"] = json!(std::mem::take(&mut s.problem));
        return Ok(snap);
    }
    if op == "check" {
        let api = state
            .lock()
            .unwrap()
            .active
            .as_ref()
            .ok_or("代理未运行")?
            .api
            .clone();
        return Ok(json!(api.delay("NEXUS")));
    }
    if op == "cancelSpeed" || op == "progress" {
        let mut s = state.lock().unwrap();
        if op == "cancelSpeed" {
            s.meter
                .stop
                .store(true, std::sync::atomic::Ordering::Relaxed);
            // Close the isolated probe so pending HTTP reads wake immediately.
            // Never stop the active proxy, and don't wait while holding the lock.
            let probe = s.probe.take();
            drop(s);
            drop(probe);
            return Ok(V::Null);
        }
        return Ok(json!(s
            .meter
            .bytes
            .load(std::sync::atomic::Ordering::Relaxed)));
    }
    if op == "bandwidth" || op == "singleDelay" || op == "flag" {
        let (api, port, meter) = {
            let guard = state.lock().unwrap();
            let e = guard.probe.as_ref().ok_or("检测未启动")?;
            (e.api.clone(), e.port, guard.meter.clone())
        };
        let id = d["id"].as_str().ok_or("没有指定节点")?;
        if op == "flag" {
            return api.flag(id, port);
        }
        if op == "singleDelay" {
            return Ok(api.single_delay(id, port, d["hy2"] == true));
        }
        return Ok(json!(api.bandwidth(
            id,
            port,
            d["mb"].as_u64().unwrap_or(0),
            &meter
        )?));
    }
    if op == "delay" {
        let api = state
            .lock()
            .unwrap()
            .probe
            .as_ref()
            .ok_or("检测已停止")?
            .api
            .clone();
        return Ok(json!(api.delay(d.as_str().unwrap_or(""))));
    }
    let mut s = state.lock().unwrap();

    match op.as_str() {
        "load" => {
            let (profile,recovered)=load_profile()?;
            if recovered {s.problem.push_str("已从上次加密备份恢复设置，损坏的原件已保留");}
            s.keep=profile["keepAlive"]!=false;
            return Ok(profile);
        }
        "save" => {
            save_profile(&d)?;
            s.keep = d["keepAlive"] == true;
        }
        // Keep the system proxy pointing at the same port during a user-confirmed
        // pin change. Commit the profile only after the new core is ready.
        "savePin" => {
            let previous = s.launch.as_ref().ok_or("代理已断开，请重新保存")?;
            let next = &d["plan"];
            if s.active.is_none() || ["port","system","mode","selected","policy","worldList","unmatched","chinaRules"].iter()
                .any(|k| previous[*k] != next[*k]) {
                return Err("当前线路已变化，请重新打开节点编辑".into());
            }
            let previous = previous.clone();
            s.active = None;
            s.generation += 1;
            s.failures = 0;
            let started = Engine::start(next, false).and_then(|engine| {
                save_profile(&d["profile"]).map_err(|_|"写入配置失败，请检查磁盘和权限")?;
                Ok(engine)
            });
            match started {
                Ok(engine) => {
                    s.active = Some(engine);
                    s.launch = Some(next.clone());
                    s.problem.clear();
                }
                Err(reason) => {
                    match Engine::start(&previous, false) {
                        Ok(old) => {
                            s.active = Some(old);
                            return Err(format!("{reason}，已恢复原线路，未保存新指纹"));
                        }
                        Err(_) => {
                            s.launch = None;
                            restore(Some(std::process::id()))?;
                            return Err(format!("{reason}，原内核未能重启，代理已停止，请检查端口"));
                        }
                    }
                }
            }
        }
        "start" => {
            if s.active.is_some() {
                return Err("请先断开当前连接".into());
            }
            let e = Engine::start(&d, false)?;
            if e.system {
                apply(e.port)?
            }
            s.keep = d["keepAlive"] == true;
            s.failures = 0;
            s.restarts.clear();
            s.launch = Some(d);
            s.generation += 1;
            s.active = Some(e);
            s.problem.clear();
        }
        "stop" => stop(&mut s)?,
        "routeMode" => {
            let mode = d.as_str().or_else(|| d["mode"].as_str()).ok_or("模式无效")?;
            let world = d["worldList"].as_bool();
            s.active.as_ref().ok_or("代理未运行")?.switch_mode(mode, world)?;
            if let Some(cfg) = s.launch.as_mut() {
                cfg["mode"] = json!(mode);
                if let Some(enabled) = world {
                    cfg["worldList"] = json!(enabled);
                    cfg["unmatched"] = json!(if enabled { "DIRECT" } else { "NEXUS" });
                }
            }
        }
        "select" => {
            s.active
                .as_ref()
                .ok_or("代理未运行")?
                .api
                .select_live(d.as_str().ok_or("缺少节点")?)?;
            if let Some(cfg) = s.launch.as_mut() {
                cfg["selected"] = d;
            }
        }

        _ => return Err("操作不存在".into()),
    }
    Ok(V::Null)
}
#[tauri::command]
async fn update_task(state:tauri::State<'_,Shared>,op:String,data:V,progress:tauri::ipc::Channel<V>)->R<V>{
    if !matches!(op.as_str(),"kernel"|"rulepack"){return Err("更新类型无效".into());}
    let st=state.inner().clone();
    tauri::async_runtime::spawn_blocking(move||run(st,op,data,Some(progress))).await.map_err(|_|"更新任务中断")?
}
#[tauri::command]
async fn rpc(app: AppHandle, state: tauri::State<'_, Shared>, op: String, data: V) -> R<V> {
    if op == "show" {
        show(&app);
        return Ok(V::Null);
    }
    if op == "hy2Fingerprint" {
        return certificate::read(data).await;
    }
    if op == "exportFile" || op == "exportConfig" {
        let config = op == "exportConfig";
        let owner = app.get_webview_window("main").ok_or("窗口已关闭")?
            .hwnd().map_err(|_| "窗口不可用")?.0 as isize;
        return tauri::async_runtime::spawn_blocking(move || {
            export::save(owner, data.as_str().unwrap_or(""), config).map(V::Bool)
        }).await.map_err(|_| "文件导出异常".to_string())?;
    }
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run(st, op, data, None))
        .await
        .map_err(|_| "后台任务异常".to_string())?
}
fn main() {
    let mut args = std::env::args().skip(1);
    let action = args.next();
    if action.as_deref() == Some("--uninstall-runtime") {
        std::process::exit(kernels::uninstall_runtime());
    }
    if action.as_deref() == Some("--guard") {
        if let Some(pid) = args.next().and_then(|v| v.parse().ok()) {
            guard(pid)
        }
        return;
    }
    let st = Shared::default();
    if request_admin_launch() {
        return;
    }
    // Ordinary opens share this handle with the recovery guard. Only the
    // uninstall cleanup opens it exclusively. Do not race that cleanup.
    let _runtime = runtime_handle();
    if matches!(&_runtime, Err(e) if e.raw_os_error() == Some(32)) { return; }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .manage(st.clone())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            rpc,
            update_task,
            keys::shortcuts,
            probe_exit,
            trace::trace_node
        ])
        .setup(move |app| {
            if let Err(e) = restore(None) {
                st.lock().unwrap().problem = format!("上次代理恢复失败：{e}")
            }
            let open = MenuItem::with_id(app, "open", "打开星枢代理", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app,"toggle","连接当前节点",true,None::<&str>)?;
            let disconnect = MenuItem::with_id(app, "stop", "断开代理", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "quit", "恢复网络并退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &disconnect, &exit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("NexusProxy · 星枢代理")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show(tray.app_handle())
                    }
                })
                .on_menu_event(|a, event| match event.id.as_ref() {
                    "open" => show(a),
                    "toggle" => {
                        if let Some(view)=a.get_webview_window("main"){let _=view.eval("window.nexusToggle?.()");}
                    },
                    "stop" | "quit" => {
                        let app=a.clone();
                        let state=a.state::<Shared>().inner().clone();
                        let quit=event.id.as_ref()=="quit";
                        tauri::async_runtime::spawn_blocking(move||{
                            let failed={
                                let mut s=state.lock().unwrap_or_else(|e|e.into_inner());
                                if let Err(e)=stop(&mut s){s.problem=e;true}else{false}
                            };
                            if failed {show(&app)}
                            else if quit {app.exit(0);return;}
                            if let Some(w)=app.get_webview_window("main"){let _=w.eval("window.nexusSync?.()");}
                        });
                    }
                    _ => {}
                })
                .build(app)?;

            thread::spawn(move || {
                let mut ticks = 0u32;
                loop {
                    thread::sleep(Duration::from_millis(900));
                    let mut s = st.lock().unwrap();
                    let Some(engine) = s.active.as_mut() else {
                        continue;
                    };
                    let dead = !matches!(engine.child.try_wait(), Ok(None))
                        || engine
                            .xray
                            .as_mut()
                            .is_some_and(|x| !matches!(x.child.try_wait(), Ok(None)));
                    ticks = ticks.wrapping_add(1);
                    if !dead {
                        if ticks % 12 != 0 || !s.keep {
                            continue;
                        }
                        let generation = s.generation;
                        let api = s.active.as_ref().unwrap().api.clone();
                        drop(s);
                        let healthy = api.get("/version").is_ok();
                        s = st.lock().unwrap();
                        if s.active.is_none() || s.generation != generation || !s.keep {
                            continue;
                        }
                        s.failures = if healthy {
                            0
                        } else {
                            s.failures.saturating_add(1)
                        };
                        if s.failures < 3 {
                            continue;
                        }
                    }
                    s.failures = 0;
                    s.restarts
                        .retain(|t| t.elapsed() < Duration::from_secs(120));
                    let recover = s.keep
                        && s.restarts.len() < 3
                        && s.active
                            .as_ref()
                            .is_some_and(|e| !e.system || active(e.port));
                    s.active = None;
                    if recover {
                        s.restarts.push(std::time::Instant::now());
                        if let Some(Ok(next)) =
                            s.launch.as_ref().map(|cfg| Engine::start(cfg, false))
                        {
                            s.active = Some(next);
                            s.generation += 1;
                            s.problem = "内核异常，后台保活已恢复连接，请检查线路".into();
                            continue;
                        }
                    }
                    s.launch = None;
                    s.restarts.clear();
                    s.problem = match restore(Some(std::process::id())) {
                        Ok(_) => "内核异常，已停止代理并恢复网络设置".into(),
                        Err(e) => format!("网络恢复失败：{e}"),
                    };
                }
            });
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = w.state::<Shared>();
                // Never block the WebView message pump on a starting/stopping child.
                let hide=state.try_lock().map(|s|s.keep||s.active.is_some()||s.probe.is_some()).unwrap_or(true);
                if hide {
                    api.prevent_close();
                    if w.hide().is_ok(){
                        if let Some(view)=w.app_handle().get_webview_window("main"){
                            let _=view.eval("window.nexusVisible?.(false)");
                        }
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("NexusProxy")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let mut s = app.state::<Shared>().inner().lock().unwrap();
                let _ = stop(&mut s);
                s.probe = None;
            }
        })
}
