use std::path::Path;
use std::process::Command;

pub const SYSTEM_IMAGE_ASSOC_KEY: &str =
    r"HKCU\Software\Classes\SystemFileAssociations\image\shell\ZView";
pub const DIR_SHELL_KEY: &str = r"HKCU\Software\Classes\Directory\shell\ZView";
pub const DIR_BG_SHELL_KEY: &str = r"HKCU\Software\Classes\Directory\Background\shell\ZView";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn build_registration_entries(exe: &Path) -> Vec<(String, String, String)> {
    let exe_str = exe.to_string_lossy();
    let icon_val = format!("\"{exe_str}\",0");
    let file_cmd = format!("\"{exe_str}\" \"%1\"");
    let dir_bg_cmd = format!("\"{exe_str}\" \"%V\"");

    vec![
        (
            SYSTEM_IMAGE_ASSOC_KEY.to_string(),
            String::new(),
            "Open with ZView".to_string(),
        ),
        (
            SYSTEM_IMAGE_ASSOC_KEY.to_string(),
            "Icon".to_string(),
            icon_val.clone(),
        ),
        (
            format!(r"{SYSTEM_IMAGE_ASSOC_KEY}\command"),
            String::new(),
            file_cmd.clone(),
        ),
        (
            DIR_SHELL_KEY.to_string(),
            String::new(),
            "Open folder in ZView".to_string(),
        ),
        (DIR_SHELL_KEY.to_string(), "Icon".to_string(), icon_val.clone()),
        (
            format!(r"{DIR_SHELL_KEY}\command"),
            String::new(),
            file_cmd,
        ),
        (
            DIR_BG_SHELL_KEY.to_string(),
            String::new(),
            "Open folder in ZView".to_string(),
        ),
        (DIR_BG_SHELL_KEY.to_string(), "Icon".to_string(), icon_val),
        (
            format!(r"{DIR_BG_SHELL_KEY}\command"),
            String::new(),
            dir_bg_cmd,
        ),
    ]
}

pub fn is_registered() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("reg.exe")
            .args(["query", SYSTEM_IMAGE_ASSOC_KEY])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn register(exe_override: Option<&Path>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe_override.unwrap_or(&current);
        for (key, name, data) in build_registration_entries(exe) {
            let mut cmd = Command::new("reg.exe");
            cmd.arg("add").arg(&key);
            if name.is_empty() {
                cmd.arg("/ve");
            } else {
                cmd.arg("/v").arg(&name);
            }
            cmd.args(["/t", "REG_SZ", "/d", &data, "/f"])
                .creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(format!("reg add failed for {key}"));
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe_override;
        Err("Windows Explorer context menu is only supported on Windows".to_string())
    }
}

pub fn unregister() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        for key in [SYSTEM_IMAGE_ASSOC_KEY, DIR_SHELL_KEY, DIR_BG_SHELL_KEY] {
            let out = Command::new("reg.exe")
                .args(["delete", key, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            let _ = out;
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Windows Explorer context menu is only supported on Windows".to_string())
    }
}

pub fn encode_double_null_utf16(path: &Path) -> Vec<u16> {
    let raw = path.to_string_lossy();
    let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let mut wide: Vec<u16> = clean.encode_utf16().collect();
    wide.push(0);
    wide.push(0);
    wide
}

pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;

        const FO_DELETE: u32 = 3;
        const FOF_SILENT: u16 = 0x0004;
        const FOF_NOCONFIRMATION: u16 = 0x0010;
        const FOF_ALLOWUNDO: u16 = 0x0040;
        const FOF_NOERRORUI: u16 = 0x0400;

        #[repr(C)]
        struct ShFileOpStructW {
            hwnd: *mut c_void,
            w_func: u32,
            p_from: *const u16,
            p_to: *const u16,
            f_flags: u16,
            f_any_operations_aborted: i32,
            h_name_mappings: *mut c_void,
            lpsz_progress_title: *const u16,
        }

        #[link(name = "shell32")]
        extern "system" {
            fn SHFileOperationW(lp_file_op: *mut ShFileOpStructW) -> i32;
        }

        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let from_wide = encode_double_null_utf16(&abs);
        let mut op = ShFileOpStructW {
            hwnd: std::ptr::null_mut(),
            w_func: FO_DELETE,
            p_from: from_wide.as_ptr(),
            p_to: std::ptr::null(),
            f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI,
            f_any_operations_aborted: 0,
            h_name_mappings: std::ptr::null_mut(),
            lpsz_progress_title: std::ptr::null(),
        };
        let rc = unsafe { SHFileOperationW(&mut op) };
        if rc == 0 && op.f_any_operations_aborted == 0 {
            Ok(())
        } else {
            Err(format!("SHFileOperationW failed with code {rc}"))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Recycle Bin is only supported on Windows".to_string())
    }
}

pub fn handle_cli_flags(args: &[String]) -> Option<i32> {
    if args.iter().any(|a| a == "--register-context") {
        if let Err(e) = register(None) {
            eprintln!("Failed to register context menu: {e}");
            return Some(1);
        }
        println!("ZView Explorer context menu registered.");
        return Some(0);
    }
    if args.iter().any(|a| a == "--unregister-context") {
        if let Err(e) = unregister() {
            eprintln!("Failed to unregister context menu: {e}");
            return Some(1);
        }
        println!("ZView Explorer context menu removed.");
        return Some(0);
    }
    None
}

pub fn reveal_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let arg = format!("/select,{}", path.display());
        let _ = Command::new("explorer.exe").arg(arg).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            let _ = Command::new("xdg-open").arg(parent).spawn();
        }
    }
}
