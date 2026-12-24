use std::{ffi::OsString, fs::OpenOptions, io::Write, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::UI::Controls::Dialogs::*;

pub fn save(owner: isize, text: &str, config: bool) -> Result<bool, String> {
    if text.is_empty() || text.len() > 8 * 1024 * 1024 {
        return Err("导出内容为空或超过 8 MB，请分批导出".into());
    }
    let mut path = vec![0u16; 32768];
    let title: Vec<u16> = (if config { "导出完整配置\0" } else { "保存节点分享文本\0" }).encode_utf16().collect();
    let filter: Vec<u16> = (if config { "JSON 配置 (*.json)\0*.json\0\0" } else { "UTF-8 文本 (*.txt)\0*.txt\0\0" }).encode_utf16().collect();
    let ext: Vec<u16> = (if config { "json\0" } else { "txt\0" }).encode_utf16().collect();
    for (slot, unit) in path.iter_mut().zip((if config { "NexusProxy-config.json" } else { "NexusProxy-nodes.txt" }).encode_utf16()) {
        *slot = unit;
    }
    // The caller never supplies a path. Keep the UTF-16 buffers alive throughout the native dialog.
    unsafe {
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner = owner as _;
        dialog.lpstrFilter = filter.as_ptr();
        dialog.nFilterIndex = 1;
        dialog.lpstrFile = path.as_mut_ptr();
        dialog.nMaxFile = path.len() as u32;
        dialog.lpstrDefExt = ext.as_ptr();
        dialog.lpstrTitle = title.as_ptr();
        dialog.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_NODEREFERENCELINKS;
        if GetSaveFileNameW(&mut dialog) == 0 {
            return if CommDlgExtendedError() == 0 { Ok(false) } else { Err("无法打开保存窗口".into()) };
        }
    }
    let end = path.iter().position(|v| *v == 0).ok_or("路径过长")?;
    let dest = PathBuf::from(OsString::from_wide(&path[..end]));
    if !dest.extension().is_some_and(|x| x.eq_ignore_ascii_case(if config { "json" } else { "txt" }))
        || dest.file_name().is_none_or(|x| x.to_string_lossy().contains(':')) {
        return Err("请使用所选格式对应的新文件名".into());
    }
    let mut f = OpenOptions::new().write(true).create_new(true).open(&dest)
        .map_err(|_| "无法新建文件，请换一个未使用的文件名或目录")?;
    if f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).is_err() {
        drop(f);
        let _ = std::fs::remove_file(dest);
        return Err("写入失败，请检查剩余空间".into());
    }
    Ok(true)
}
