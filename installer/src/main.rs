#![windows_subsystem = "windows"]
//! Runlet-Setup.exe: installs Runlet for the current user, or removes it with
//! --uninstall. Add --quiet to skip the dialogs. Does what setup.ps1 does, plus
//! an entry in Settings > Apps.

use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::null,
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_Startup, IShellLinkW,
            SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
        },
    },
};
use windows_sys::{
    w,
    Win32::{
        Foundation::CloseHandle,
        System::{
            Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ},
            Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
        },
        UI::WindowsAndMessaging::*,
    },
};

static RUNLET: &[u8] = include_bytes!(env!("RUNLET_EXE"));
static LICENSE: &[u8] = include_bytes!("../../assets/Lucide-LICENSE.txt");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Runlet";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

type Result<T = ()> = std::result::Result<T, String>;

fn main() {
    let args: Vec<String> = env::args().collect();
    let quiet = args.iter().any(|a| a == "--quiet");
    let uninstalling = args.iter().any(|a| a == "--uninstall");
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
    let (ask, done) = if uninstalling {
        (
            "Remove Runlet from this PC?\n\nWin+R will open the Windows Run box again.".to_string(),
            "Runlet was removed.".to_string(),
        )
    } else {
        (
            format!("Install Runlet {VERSION}?\n\nRunlet installs for your account only and starts when you sign in. While it runs, Win+R opens Runlet instead of the Run box."),
            "Runlet is installed.\n\nPress Win+R to open it. To remove it, go to Settings > Apps > Installed apps.".to_string(),
        )
    };
    if !quiet && message(&ask, MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
        return;
    }
    match if uninstalling { uninstall() } else { install() } {
        Ok(()) if !quiet => _ = message(&done, MB_OK | MB_ICONINFORMATION),
        Ok(()) => {}
        Err(e) if !quiet => _ = message(&e, MB_OK | MB_ICONERROR),
        Err(_) => std::process::exit(1),
    }
}

struct Paths {
    folder: PathBuf,
    exe: PathBuf,
    license: PathBuf,
    uninstaller: PathBuf,
    links: [(PathBuf, &'static str); 2],
}

fn paths() -> Result<Paths> {
    let known = |id| unsafe {
        SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)
            .and_then(|p| p.to_string().map_err(Into::into))
            .map(PathBuf::from)
            .map_err(|e| format!("Windows could not find a user folder: {e}"))
    };
    let folder = known(&FOLDERID_LocalAppData)?.join(r"Programs\Runlet");
    Ok(Paths {
        exe: folder.join("runlet.exe"),
        license: folder.join("Lucide-LICENSE.txt"),
        uninstaller: folder.join("uninstall.exe"),
        links: [
            (known(&FOLDERID_Programs)?.join("Runlet.lnk"), ""),
            (known(&FOLDERID_Startup)?.join("Runlet.lnk"), "--background"),
        ],
        folder,
    })
}

fn install() -> Result {
    let p = paths()?;
    check_links(&p)?;
    stop_runlet();
    let fail = |what: &'static str| move |e: std::io::Error| format!("Could not {what}: {e}");
    fs::create_dir_all(&p.folder).map_err(fail("create the Runlet folder"))?;
    fs::write(&p.exe, RUNLET).map_err(fail("write runlet.exe"))?;
    fs::write(&p.license, LICENSE).map_err(fail("write the license file"))?;
    let me = env::current_exe().map_err(fail("find this installer"))?;
    if me != p.uninstaller {
        fs::copy(&me, &p.uninstaller).map_err(fail("write the uninstaller"))?;
    }
    let home = env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or(p.folder.clone());
    for (link, args) in &p.links {
        unsafe { save_link(link, &p.exe, args, &home) }
            .map_err(|e| format!("Could not create {}: {e}", link.display()))?;
    }
    let uninstall = format!("\"{}\" --uninstall", p.uninstaller.display());
    let quiet = format!("\"{}\" --uninstall --quiet", p.uninstaller.display());
    let exe = p.exe.display().to_string();
    let folder = p.folder.display().to_string();
    for (name, value) in [
        ("DisplayName", "Runlet"),
        ("DisplayVersion", VERSION),
        ("Publisher", "Rahul (mrahulgfx)"),
        ("DisplayIcon", exe.as_str()),
        ("InstallLocation", folder.as_str()),
        ("UninstallString", uninstall.as_str()),
        ("QuietUninstallString", quiet.as_str()),
        ("URLInfoAbout", "https://github.com/mrahulgfx/runlet"),
    ] {
        set_value(name, REG_SZ, &wide_bytes(value))?;
    }
    for (name, value) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", (RUNLET.len() / 1024) as u32)] {
        set_value(name, REG_DWORD, &value.to_le_bytes())?;
    }
    // Explorer caches exe icons by path; drop the stale copy so Start and the taskbar update.
    for flag in ["-ClearIconCache", "-show"] {
        _ = Command::new("ie4uinit.exe").arg(flag).creation_flags(CREATE_NO_WINDOW).status();
    }
    Command::new(&p.exe)
        .arg("--background")
        .current_dir(&home)
        .spawn()
        .map_err(fail("start Runlet"))?;
    Ok(())
}

fn uninstall() -> Result {
    let p = paths()?;
    check_links(&p)?;
    stop_runlet();
    for path in p.links.iter().map(|(l, _)| l).chain([&p.exe, &p.license]) {
        if path.exists() {
            fs::remove_file(path).map_err(|e| format!("Could not remove {}: {e}", path.display()))?;
        }
    }
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
    // A running exe cannot delete itself, so a hidden shell removes the
    // uninstaller and the then-empty folder once this process has exited.
    if p.uninstaller.exists() {
        _ = Command::new("cmd.exe")
            .raw_arg(format!(
                "/c ping -n 3 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"",
                p.uninstaller.display(),
                p.folder.display()
            ))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    Ok(())
}

// Refuse to touch a Runlet.lnk that another app put there.
fn check_links(p: &Paths) -> Result {
    for (link, _) in &p.links {
        if let Some(target) = unsafe { link_target(link) } {
            if !target.eq_ignore_ascii_case(&p.exe.display().to_string()) {
                return Err(format!("Another application owns {}", link.display()));
            }
        }
    }
    Ok(())
}

// Ask a running Runlet to quit (it exits on WM_CLOSE) and wait for it.
fn stop_runlet() {
    unsafe {
        let window = FindWindowW(w!("Runlet.Palette.1"), null());
        if window.is_null() {
            return;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(window, WM_CLOSE, 0, 0);
        if !process.is_null() {
            WaitForSingleObject(process, 5000);
            CloseHandle(process);
        }
    }
}

unsafe fn save_link(link: &Path, exe: &Path, args: &str, home: &Path) -> windows::core::Result<()> {
    let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    shell.SetPath(&HSTRING::from(&*exe.to_string_lossy()))?;
    shell.SetArguments(&HSTRING::from(args))?;
    shell.SetWorkingDirectory(&HSTRING::from(&*home.to_string_lossy()))?;
    // Naming the icon makes the Start menu re-read it instead of a cached copy.
    shell.SetIconLocation(&HSTRING::from(&*exe.to_string_lossy()), 0)?;
    shell.cast::<IPersistFile>()?.Save(&HSTRING::from(&*link.to_string_lossy()), true)
}

unsafe fn link_target(link: &Path) -> Option<String> {
    if !link.exists() {
        return None;
    }
    let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    shell.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(&*link.to_string_lossy()), STGM_READ).ok()?;
    let mut buf = [0u16; 1024];
    shell.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

fn set_value(name: &str, kind: u32, data: &[u8]) -> Result {
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide(name).as_ptr(),
            kind,
            data.as_ptr().cast(),
            data.len() as u32,
        )
    };
    match status {
        0 => Ok(()),
        e => Err(format!("Could not register Runlet in Settings > Apps (error {e})")),
    }
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            w!("Runlet Setup"),
            style | MB_SETFOREGROUND,
        )
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn wide_bytes(s: &str) -> Vec<u8> {
    wide(s).iter().flat_map(|c| c.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn wide_strings_end_with_null() {
        assert_eq!(super::wide("ab"), [97, 98, 0]);
        assert_eq!(super::wide_bytes("a"), [97, 0, 0, 0]);
    }
}
