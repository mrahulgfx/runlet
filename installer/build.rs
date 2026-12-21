use std::{env, fs, path::PathBuf, process::Command};

// Embeds the signed runlet.exe from the main build, plus the app icon and
// version details. Build and sign Runlet first: see sign.ps1 in the repo root.
fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let payload = root.join(r"target\release\runlet.exe").canonicalize().expect(
        "target\\release\\runlet.exe is missing: run cargo build --release in the repo root first",
    );
    println!("cargo:rerun-if-changed={}", payload.display());
    println!("cargo:rustc-env=RUNLET_EXE={}", payload.display());
    // An embedded manifest keeps Windows from asking for admin rights just
    // because the file name contains "setup".
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTUAC:level='asInvoker'");

    let Some(rc) = fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin")
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join(r"x64\rc.exe"))
        .filter(|p| p.is_file())
        .max()
    else {
        println!("cargo:warning=rc.exe not found; the installer will use the default icon");
        return;
    };
    let icon = root.join(r"assets\runlet.ico").canonicalize().unwrap();
    println!("cargo:rerun-if-changed={}", icon.display());
    let icon = icon.display().to_string().replace(r"\\?\", "").replace('\\', "\\\\");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",");
    let author = env::var("CARGO_PKG_AUTHORS").unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let (script, res) = (out.join("setup.rc"), out.join("setup.res"));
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
      VALUE "FileDescription", "Runlet Setup"
      VALUE "FileVersion", "{version}"
      VALUE "LegalCopyright", "Copyright (c) 2026 {author}. MIT License."
      VALUE "OriginalFilename", "Runlet-Setup.exe"
      VALUE "ProductName", "Runlet"
      VALUE "ProductVersion", "{version}"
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
        println!("cargo:warning=rc.exe failed; the installer will use the default icon");
    }
}
