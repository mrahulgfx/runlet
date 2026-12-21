<p align="center">
  <img src="assets/runlet-icon.png" width="112" alt="Runlet icon: an orange command prompt on a dark rounded tile">
</p>

<h1 align="center">Runlet</h1>

<p align="center">A fast, native Win+R launcher for Windows 11, written in Rust.</p>

Runlet takes over the Win+R shortcut and opens a search palette instead of the classic Run box. Type part of an app name, a command, a path, a URL or a setting, and press Enter. It is a single small executable with no runtime, no installer framework and no admin rights.

## Features

- **Win+R opens Runlet.** The palette appears centred on the monitor you are using and takes keyboard focus straight away.
- **Search everything you would run.** Start menu apps (including Store apps), common commands like `cmd` and `taskmgr`, folders like Downloads, settings pages like Bluetooth or Wi-Fi, and anything you type directly: paths, `%ENV%` variables, URLs and commands with arguments.
- **Real app icons.** Results show each app's own Windows icon, loaded on demand and cached in memory.
- **Always current.** The app list refreshes in the background each time the palette opens, so newly installed apps show up without a restart.
- **Keyboard first.** Arrow keys to move, Enter to open, and shortcuts for running as typed or as administrator.
- **Private.** No command history, no telemetry, no network access. Runlet does not store keystrokes.
- **Respects Windows.** The Windows Run dialog stays installed; Runlet only redirects the shortcut while it is running.

## Install

1. Download `Runlet-0.1.0.zip` from the [latest release](https://github.com/mrahulgfx/runlet/releases/latest) and extract it.
2. Double-click `Install.cmd`.

That copies Runlet to `%LOCALAPPDATA%\Programs\Runlet`, adds a Start menu shortcut and a Startup shortcut so it starts when you sign in, and starts it in the background. No administrator rights are needed.

To remove it, run `Uninstall.cmd` from the same folder. It removes the installed copy and both shortcuts.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Win+R | Open Runlet |
| Up / Down, mouse wheel | Move the selection |
| Enter or click | Open the selected result |
| Ctrl+Enter | Run exactly what you typed, through Windows ShellExecute |
| Ctrl+Shift+Enter | Open the selected result as administrator |
| Ctrl+Backspace | Delete the previous word or path segment |
| Esc | Hide the palette |

Quote executable paths that contain spaces when passing arguments, for example `"C:\My Tools\app.exe" --flag`. Choose **Quit Runlet** in the palette (or press Alt+F4) to hand Win+R back to Windows until the next sign-in.

## Verify the download

`runlet.exe` is signed by **Rahul (mrahulgfx)** and timestamped. The signing certificate is self-signed, so Windows on other PCs shows "Unknown publisher" and SmartScreen may warn on first run. The signature still proves the file has not been changed since it was signed.

To check it, right-click `runlet.exe`, choose **Properties**, then **Digital Signatures**, or run:

```powershell
Get-AuthenticodeSignature .\runlet.exe | Format-List Status, SignerCertificate
```

The signer's thumbprint should be `3BB8FF7AC98470D29F2A80A5C3E727C1A8300477`, the certificate published in this repository at [signing/mrahulgfx-codesign.cer](signing/mrahulgfx-codesign.cer). Each release also lists the SHA-256 hash of its zip.

## Build from source

Requires Rust with the MSVC toolchain on Windows 10 or 11. The Windows SDK is optional; when it is present, the build embeds the app icon and version details.

```powershell
cargo build --release
cargo test
cargo clippy --all-targets
```

Then run `target\release\runlet.exe` for a portable session, or `Install.cmd` to install the build you just made. `sign.ps1` signs the release build with the maintainer's certificate.

## How it works

- A low-level keyboard hook on its own thread watches only the R key and claims Win+R when no other modifier is held.
- Start menu apps come from the Windows AppsFolder through the Shell API, on a background thread.
- The palette is a plain Win32 window drawn with GDI into an off-screen bitmap. The rounded corners, border and shadow are anti-aliased per pixel, because Windows 11's native rounding is limited to a small radius.
- Launching goes through `ShellExecuteW`, the same path Windows Run uses, with the `runas` verb for administrator launches.

## Credits

- Interface icons are a subset of [Lucide](https://lucide.dev) (lucide-static 0.468.0), under the [ISC license](assets/Lucide-LICENSE.txt).
- The app icon was generated with ChatGPT.

## License

[MIT](LICENSE) © 2026 Rahul (mrahulgfx)
