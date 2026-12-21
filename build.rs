use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    // Native edit controls need ComCtl32 v6 to display a cue banner.
    if cfg!(target_env = "msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
        embed_icon();
    }
}

// Compile assets/runlet.ico into the exe as icon resource 1, using the Windows
// SDK's rc.exe so no extra crate is needed. Without the SDK the build still
// works, just with the default icon.
fn embed_icon() {
    println!("cargo:rerun-if-changed=assets/runlet.ico");
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let Some(rc) = fs::read_dir(&kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join(r"x64\rc.exe"))
        .filter(|p| p.is_file())
        .max()
    else {
        println!("cargo:warning=rc.exe not found; Runlet will use the default icon");
        return;
    };
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join(r"assets\runlet.ico");
    let script = out.join("runlet.rc");
    let res = out.join("runlet.res");
    let icon = icon.display().to_string().replace('\\', "\\\\");
    // Version details shown in the exe's Properties and in Task Manager.
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",");
    let author = env::var("CARGO_PKG_AUTHORS").unwrap();
    let description = env::var("CARGO_PKG_DESCRIPTION").unwrap();
    fs::write(
        &script,
        format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "{author}"
      VALUE "FileDescription", "Runlet"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "runlet"
      VALUE "LegalCopyright", "Copyright (c) 2026 {author}. MIT License."
      VALUE "OriginalFilename", "runlet.exe"
      VALUE "ProductName", "Runlet"
      VALUE "ProductVersion", "{version}"
      VALUE "Comments", "{description}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    let ok = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&script)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg={}", res.display());
    } else {
        println!("cargo:warning=rc.exe failed; Runlet will use the default icon");
    }
}
