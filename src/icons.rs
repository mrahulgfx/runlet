use super::*;
use windows_sys::Win32::UI::Shell::{
    SHGetFileInfoW, SHParseDisplayName, SHFILEINFOW, SHGFI_ICON, SHGFI_PIDL,
};

// Resolve only catalog items, never paths entered in the search box.
pub unsafe fn load(target: &str) -> Option<usize> {
    let path=match target{
        "calc.exe"=>r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned(),
        "powershell.exe"=>format!(r"{}\System32\WindowsPowerShell\v1.0\powershell.exe",std::env::var("SystemRoot").ok()?),
        "regedit.exe"=>format!(r"{}\regedit.exe",std::env::var("SystemRoot").ok()?),
        "wt.exe"=>r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_owned(),
        "notepad.exe"=>r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App".to_owned(),
        "explorer.exe"=>format!(r"{}\explorer.exe",std::env::var("SystemRoot").ok()?),
        "ms-settings:"=>r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel".to_owned(),
        name if name.starts_with("shell:")=>name.to_owned(),
        name if name.ends_with(".exe")||name.ends_with(".msc")||name.ends_with(".cpl")=>format!(r"{}\System32\{}",std::env::var("SystemRoot").ok()?,name),
        _=>return None,
    };
    let mut pidl = null_mut();
    if SHParseDisplayName(wide(&path).as_ptr(), null_mut(), &mut pidl, 0, null_mut()) < 0 {
        return None;
    }
    let mut info = SHFILEINFOW::default();
    SHGetFileInfoW(
        pidl.cast(),
        0,
        &mut info,
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_PIDL,
    );
    CoTaskMemFree(pidl.cast());
    (!info.hIcon.is_null()).then_some(info.hIcon as usize)
}
