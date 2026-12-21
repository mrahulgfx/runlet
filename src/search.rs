#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub target: String,
    pub kind: &'static str,
    keywords: String,
}

impl Item {
    fn new(name: &str, target: &str, kind: &'static str, aliases: &str) -> Self {
        Self {
            name: name.into(),
            target: target.into(),
            kind,
            keywords: format!("{name} {aliases}").trim_end().to_lowercase(),
        }
    }
    pub fn raw(query: &str) -> Self {
        Self::new(query, query, "Run", "")
    }
}

pub fn defaults() -> Vec<Item> {
    [
        ("Terminal", "wt.exe", "Command", "wt windows shell"),
        ("File Explorer", "explorer.exe", "Command", "explorer files"),
        (
            "Settings",
            "ms-settings:",
            "Settings",
            "windows preferences",
        ),
        ("Downloads", "shell:Downloads", "Folder", "downloads"),
        (
            "Task Manager",
            "taskmgr.exe",
            "Command",
            "taskmgr processes",
        ),
        ("Notepad", "notepad.exe", "Command", "notepad text editor"),
        ("Command Prompt", "cmd.exe", "Command", "cmd console"),
        (
            "Windows PowerShell",
            "powershell.exe",
            "Command",
            "powershell ps",
        ),
        ("Calculator", "calc.exe", "Command", "calc math"),
        ("Control Panel", "control.exe", "Command", "control"),
        (
            "Device Manager",
            "devmgmt.msc",
            "Command",
            "devmgmt hardware",
        ),
        ("Services", "services.msc", "Command", "services"),
        ("System Information", "msinfo32.exe", "Command", "msinfo32"),
        ("Registry Editor", "regedit.exe", "Command", "regedit"),
        (
            "Disk Management",
            "diskmgmt.msc",
            "Command",
            "diskmgmt drives",
        ),
        (
            "Network Connections",
            "ncpa.cpl",
            "Command",
            "ncpa adapters",
        ),
        ("Documents", "shell:Personal", "Folder", "documents"),
        ("Desktop", "shell:Desktop", "Folder", "desktop"),
        ("Startup", "shell:Startup", "Folder", "startup"),
        ("Temporary files", "%TEMP%", "Folder", "temp"),
        ("Bluetooth", "ms-settings:bluetooth", "Settings", "devices"),
        (
            "Display",
            "ms-settings:display",
            "Settings",
            "screen resolution",
        ),
        ("Sound", "ms-settings:sound", "Settings", "audio volume"),
        (
            "Wi-Fi",
            "ms-settings:network-wifi",
            "Settings",
            "wifi network",
        ),
        (
            "Installed apps",
            "ms-settings:appsfeatures",
            "Settings",
            "uninstall programs",
        ),
        (
            "Windows Update",
            "ms-settings:windowsupdate",
            "Settings",
            "updates",
        ),
    ]
    .into_iter()
    .map(|(n, t, k, a)| Item::new(n, t, k, a))
    .collect()
}

// The worker initializes COM before enumerating the Windows AppsFolder.
pub unsafe fn apps() -> Result<Vec<Item>, String> {
    use windows::Win32::UI::Shell::*;
    unsafe fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
        let ptr = item.GetDisplayName(kind).ok()?;
        let value = ptr.to_string().ok();
        windows_sys::Win32::System::Com::CoTaskMemFree(ptr.0.cast());
        value.filter(|s| !s.is_empty())
    }
    let err = |_: windows::core::Error| "Start menu unavailable".to_owned();
    let folder: IShellItem =
        SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).map_err(err)?;
    let iter: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).map_err(err)?;
    let mut items = Vec::new();
    loop {
        let mut slot = [None];
        iter.Next(&mut slot, None).map_err(err)?;
        let [Some(item)] = slot else { break };
        if let (Some(label), Some(id)) = (
            name(&item, SIGDN_NORMALDISPLAY),
            name(&item, SIGDN_PARENTRELATIVEPARSING),
        ) {
            items.push(Item::new(
                &label,
                &format!(r"shell:AppsFolder\{id}"),
                "App",
                "",
            ));
        }
    }
    Ok(items)
}
pub fn results(items: &[Item], input: &str) -> Vec<Item> {
    let query = input.trim();
    if query.is_empty() {
        return items.iter().take(6).cloned().collect();
    }
    let q = query.to_lowercase();
    let mut hits: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let words = &item.keywords;
            let score = if words == &q || words.split_whitespace().any(|w| w == q) {
                0
            } else if words.starts_with(&q) {
                1
            } else if q
                .split_whitespace()
                .all(|part| words.split_whitespace().any(|w| w.starts_with(part)))
            {
                2
            } else if words.contains(&q) {
                3
            } else if q.len() >= 3 && q.chars().all(char::is_alphanumeric) {
                let mut letters = words.chars();
                if !q.chars().all(|c| letters.any(|l| l == c)) {
                    return None;
                }
                4
            } else {
                return None;
            };
            Some((score, item))
        })
        .collect();
    hits.sort_by_key(|(score, item)| (*score, item.name.len()));
    let mut out = Vec::new();
    if hits.first().is_some_and(|(score, _)| *score >= 3) {
        out.push(Item::raw(query));
    }
    out.extend(hits.into_iter().map(|(_, i)| i.clone()));
    if !out.first().is_some_and(|i| i.kind == "Run") {
        out.insert(1.min(out.len()), Item::raw(query));
    }
    out
}

pub fn split_command(text: &str) -> Result<(&str, &str), &'static str> {
    let s = text.trim();
    if let Some(rest) = s.strip_prefix('"') {
        let (file, args) = rest.split_once('"').ok_or("Missing closing quote")?;
        if file.is_empty() {
            return Err("Enter a program or path");
        }
        return Ok((file, args.trim_start()));
    }
    if s.is_empty() {
        return Err("Enter a command");
    }
    if s.starts_with("https://") || s.starts_with("http://") || std::path::Path::new(s).exists() {
        return Ok((s, ""));
    }
    let (file, args) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
    // Never shorten a missing path like C:\Program Files\... to C:\Program.
    if !args.is_empty() && file.contains(['\\', '/']) && !std::path::Path::new(file).is_file() {
        return Err("Check the path or quote the executable name");
    }
    Ok((file, args))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn find() {
        let mut items = defaults();
        items.push(Item::new("Rusty Files", "id", "App", ""));
        for (q, name) in [
            ("taskmgr", "Task Manager"),
            ("ma ta", "Task Manager"),
            ("RUS FI", "Rusty Files"),
            ("cmd", "Command Prompt"),
            ("wifi", "Wi-Fi"),
        ] {
            assert_eq!(results(&items, q)[0].name, name);
        }
        assert!(results(&items, "rsty")
            .iter()
            .any(|i| i.name == "Rusty Files"));
        for q in [
            "%appdata%",
            "cmd /c echo ok",
            "https://example.org",
            "unknown.exe",
        ] {
            assert_eq!(results(&items, q)[0].target, q);
        }
    }
    #[test]
    fn arguments() {
        assert_eq!(
            split_command(r#""C:\My App\run.exe" "some file""#),
            Ok((r"C:\My App\run.exe", r#""some file""#))
        );
        assert!(split_command(r"C:\MissingRunletTest Directory\app.exe").is_err());
        assert_eq!(split_command("cmd /k dir"), Ok(("cmd", "/k dir")));
        assert!(split_command("\"oops").is_err());
    }
}
