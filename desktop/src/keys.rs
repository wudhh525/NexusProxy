use crate::platform::R;
use std::sync::Mutex;
use tauri::{ipc::Channel, AppHandle};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

static KEYS: Mutex<Vec<String>> = Mutex::new(Vec::new());
fn register(app: &AppHandle, bindings: &[String], sink: &Channel<String>) -> R<()> {
    for (idx, value) in bindings.iter().enumerate() {
        if value.is_empty() {
            continue;
        }
        let key = value
            .parse::<Shortcut>()
            .map_err(|_| format!("无效快捷键：{value}"))?;
        let channel = sink.clone();
        let action = ["on", "off", "toggle", "window"][idx];
        app.global_shortcut()
            .on_shortcut(key, move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = channel.send(action.to_string());
                }
            })
            .map_err(|_| format!("{value} 已被占用或系统不支持，请换一个快捷键"))?;
    }
    Ok(())
}
#[tauri::command]
pub async fn shortcuts(app: AppHandle, bindings: Vec<String>, sink: Channel<String>) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || {
        if bindings.len() != 4 {
            return Err("快捷键数量不正确".into());
        }
        let mut ids = std::collections::HashSet::new();
        for b in bindings.iter().filter(|x| !x.is_empty()) {
            let key = b
                .parse::<Shortcut>()
                .map_err(|_| format!("快捷键无效：{b}"))?;
            if !ids.insert(key.id()) {
                return Err("各快捷键不能重复".into());
            }
        }
        let mut old = KEYS.try_lock().map_err(|_| "快捷键正在设置")?;
        app.global_shortcut()
            .unregister_all()
            .map_err(|_| "未能注销旧快捷键")?;
        if let Err(e) = register(&app, &bindings, &sink) {
            let _ = app.global_shortcut().unregister_all();
            if register(&app, &old, &sink).is_err() {
                return Err(format!("{e}；旧组合恢复失败，请重新保存"));
            }
            return Err(e);
        }
        *old = bindings;
        Ok(())
    })
    .await
    .map_err(|_| "快捷键任务异常")?
}
