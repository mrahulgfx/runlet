<div align="center">

<img src="assets/runlet-icon.png" width="96" alt="Runlet icon: an orange command prompt on a dark rounded tile">

# Runlet

**A fast, native Win+R launcher for Windows 11, written in Rust.**

[![Latest release](https://img.shields.io/github/v/release/mrahulgfx/runlet?style=flat-square&color=f28a3c&label=release)](https://github.com/mrahulgfx/runlet/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-2b2d31?style=flat-square)](LICENSE)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-2b2d31?style=flat-square)](#install)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-2b2d31?style=flat-square)](#build-from-source)

[**Download**](https://github.com/mrahulgfx/runlet/releases/latest) · [Features](#features) · [Shortcuts](#keyboard-shortcuts) · [Verify](#verify-the-download) · [Build](#build-from-source)

<br>

<img src="assets/screenshot.png" width="640" alt="The Runlet palette searching for &quot;term&quot;, with Terminal selected at the top and Task Manager, Character Map, Installed apps and Temporary files below">

</div>

<br>

Runlet takes over the <kbd>Win</kbd>+<kbd>R</kbd> shortcut and opens a search palette instead of the classic Run box. Type part of an app name, a command, a path, a URL or a setting, and press <kbd>Enter</kbd>.

It is a single executable of about 450 KB, with no runtime, no installer framework and no admin rights.

## Features

- **Win+R opens Runlet.** The palette appears centred on the monitor you are using and takes keyboard focus straight away.
- **Search everything you would run.** Start menu apps (including Store apps), commands like `cmd` and `taskmgr`, folders like Downloads, settings pages like Bluetooth or Wi-Fi, and anything you type: paths, `%ENV%` variables, URLs and commands with arguments.
- **Real app icons.** Each result shows the app's own Windows icon, loaded on demand and cached in memory.
- **Always current.** The app list refreshes in the background each time the palette opens, so new installs show up without a restart.
- **Keyboard first.** Arrow keys to move, Enter to open, plus shortcuts to run exactly what you typed or run as administrator.
- **Private.** No command history, no telemetry, no network access. Runlet does not store keystrokes.
- **Respects Windows.** The Windows Run dialog stays installed. Runlet only redirects the shortcut while it is running.

## Install

1. Download **`Runlet-Setup-0.1.0.exe`** from the [latest release](https://github.com/mrahulgfx/runlet/releases/latest).
2. Run it and choose **OK**.

Setup installs Runlet for your account in `%LOCALAPPDATA%\Programs\Runlet`, adds a Start menu shortcut and a Startup shortcut so it starts when you sign in, and starts it in the background. No administrator rights are needed.

To remove it, open **Settings** > **Apps** > **Installed apps**, find Runlet and choose **Uninstall**.

Prefer no installer? Download `Runlet-0.1.0.zip` instead, extract it and double-click `Install.cmd`. `Uninstall.cmd` removes it.

> [!NOTE]
> The release files are signed with a self-signed certificate, so Windows SmartScreen may warn on first run. Choose **More info**, then **Run anyway**. To confirm the file is genuine first, see [Verify the download](#verify-the-download).

## Keyboard shortcuts

| Keys | Action |
|---|---|
| <kbd>Win</kbd>+<kbd>R</kbd> | Open Runlet |
| <kbd>↑</kbd> <kbd>↓</kbd> or mouse wheel | Move the selection |
| <kbd>Enter</kbd> or click | Open the selected result |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Run exactly what you typed, through Windows ShellExecute |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Enter</kbd> | Open the selected result as administrator |
| <kbd>Ctrl</kbd>+<kbd>Backspace</kbd> | Delete the previous word or path segment |
| <kbd>Esc</kbd> | Hide the palette |

Quote executable paths that contain spaces when passing arguments, for example `"C:\My Tools\app.exe" --flag`.

Choose **Quit Runlet** in the palette, or press <kbd>Alt</kbd>+<kbd>F4</kbd>, to hand <kbd>Win</kbd>+<kbd>R</kbd> back to Windows until the next sign-in.

## Verify the download

`Runlet-Setup-0.1.0.exe` and `runlet.exe` are signed by **Rahul (mrahulgfx)** and timestamped by DigiCert. The certificate is self-signed, so Windows on other PCs shows "Unknown publisher". The signature still proves the file has not been changed since it was signed.

Right-click the file, choose **Properties**, then the **Digital Signatures** tab, or run:

```powershell
Get-AuthenticodeSignature .\Runlet-Setup-0.1.0.exe | Format-List Status, SignerCertificate
```

The signer thumbprint should be:

```text
3BB8FF7AC98470D29F2A80A5C3E727C1A8300477
```

That is the certificate published in this repository at [`signing/mrahulgfx-codesign.cer`](signing/mrahulgfx-codesign.cer). Each release also lists the SHA-256 hash of every file.

## Build from source

Requires Rust with the MSVC toolchain on Windows 10 or 11. The Windows SDK is optional; when it is present, the build embeds the app icon and version details.

```powershell
cargo build --release
cargo test
cargo clippy --all-targets
```

Then run `target\release\runlet.exe` for a portable session, or `Install.cmd` to install the build you just made.

To build the installer, which embeds the release build of `runlet.exe`:

```powershell
cargo build --release --manifest-path installer\Cargo.toml
```

It is written to `installer\target\release\Runlet-Setup.exe`. `sign.ps1` signs `runlet.exe`, or any file passed with `-File`, with the maintainer's certificate. Sign `runlet.exe` before building the installer, so the installer carries the signed copy.

<details>
<summary><strong>How it works</strong></summary>

<br>

- A low-level keyboard hook on its own thread watches only the R key and claims <kbd>Win</kbd>+<kbd>R</kbd> when no other modifier is held.
- Start menu apps come from the Windows AppsFolder through the Shell API, on a background thread.
- The palette is a plain Win32 window drawn with GDI into an off-screen bitmap. The rounded corners, border and shadow are anti-aliased per pixel, because Windows 11's native rounding is limited to a small radius.
- Launching goes through `ShellExecuteW`, the same path Windows Run uses, with the `runas` verb for administrator launches.

| File | What it holds |
|---|---|
| [`src/main.rs`](src/main.rs) | Window, keyboard hook and launching |
| [`src/search.rs`](src/search.rs) | Built-in entries, the Start menu app list and result ranking |
| [`src/view.rs`](src/view.rs) | Drawing, rounded corners and shadow |
| [`src/icons.rs`](src/icons.rs) | Loading each result's Windows icon |
| [`build.rs`](build.rs) | Embeds the manifest, app icon and version details |
| [`installer/`](installer/src/main.rs) | `Runlet-Setup.exe`: installs, registers in Settings > Apps, and uninstalls |

</details>

## Credits

- Interface icons are a subset of [Lucide](https://lucide.dev) (lucide-static 0.468.0), under the [ISC license](assets/Lucide-LICENSE.txt).
- The app icon was generated with ChatGPT.
- Built with [Claude Code](https://claude.com/claude-code). Claude (Anthropic) co-wrote the app, the installer and this README with Rahul.

## License

[MIT](LICENSE) © 2026 Rahul (mrahulgfx)
