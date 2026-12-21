#![windows_subsystem = "windows"]
mod icons;
mod search;
mod view;
use search::*;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            Com::*,
            Environment::ExpandEnvironmentStringsW,
            LibraryLoader::GetModuleHandleW,
            Threading::{AttachThreadInput, GetCurrentThreadId},
        },
        UI::{
            Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::ShellExecuteW,
            WindowsAndMessaging::*,
        },
    },
};

const OPEN: u32 = WM_APP + 1;
const READY: u32 = WM_APP + 2;
const ICONS: u32 = WM_APP + 3;
const WIDTH: i32 = 620;
const HEIGHT: i32 = TOP + 6 * ROW + 56;
const TOP: i32 = 120;
const ROW: i32 = 57;
// Transparent margin around the card for the soft shadow.
const PAD: i32 = 28;

#[derive(Default)]
struct Model {
    icons: std::collections::HashMap<String, usize>,
    requests: Option<mpsc::Sender<String>>,
    catalog: Option<mpsc::Sender<Result<Vec<Item>, String>>>,
    loading: bool,
    items: Vec<Item>,
    hits: Vec<Item>,
    query: String,
    selected: usize,
    status: String,
    error: String,
    edit: HWND,
    edit_font: HFONT,
    brush: HBRUSH,
}
impl Model {
    fn height(&self) -> i32 {
        TOP + self.hits.len().min(6) as i32 * ROW + 56
    }
    fn start(&self) -> usize {
        self.selected.saturating_sub(5)
    }
    fn prefetch(&mut self) {
        let Some(tx) = &self.requests else { return };
        for item in self.hits.iter().skip(self.start()).take(6) {
            if item.kind != "Run" && !self.icons.contains_key(&item.target) {
                self.icons.insert(item.target.clone(), 0);
                let _ = tx.send(item.target.clone());
            }
        }
    }
    fn update(&mut self) {
        self.hits = results(&self.items, &self.query);
        self.selected = 0;
        self.error.clear();
        self.prefetch();
    }
}
thread_local! {
    static UI:RefCell<Model>=RefCell::new(Model::default());
    static WINDOW:Cell<HWND>=const { Cell::new(null_mut()) };
    static HELD:Cell<bool>=const { Cell::new(false) };
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn win_r(win: bool, ctrl: bool, shift: bool, alt: bool) -> bool {
    win && !ctrl && !shift && !alt
}

#[test]
fn only_plain_win_r() {
    for bits in 0..16 {
        assert_eq!(
            win_r(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0),
            bits == 1
        );
    }
}
unsafe fn down(v: u16) -> bool {
    GetAsyncKeyState(v as i32) < 0
}

// Keep the hook off the UI thread. Only the R key needs inspection.
unsafe extern "system" fn shortcut(code: i32, msg: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && (*(data as *const KBDLLHOOKSTRUCT)).vkCode == VK_R as u32 {
        if matches!(msg as u32, WM_KEYUP | WM_SYSKEYUP) {
            if HELD.replace(false) {
                return 1;
            }
        } else if HELD.get() {
            return 1;
        } else if win_r(
            down(VK_LWIN) || down(VK_RWIN),
            down(VK_CONTROL),
            down(VK_SHIFT),
            down(VK_MENU),
        ) {
            HELD.set(true);
            // Mask the lone Win release so Start stays closed.
            keybd_event(0xe8, 0, 0, 0);
            keybd_event(0xe8, 0, KEYEVENTF_KEYUP, 0);
            PostMessageW(WINDOW.get(), OPEN, 0, 0);
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, msg, data)
}
fn centered(area: RECT, width: i32, height: i32) -> (i32, i32) {
    (
        area.left + (area.right - area.left - width) / 2,
        area.top + (area.bottom - area.top - height) / 2,
    )
}

#[test]
fn stays_centered_when_results_shrink() {
    let work = RECT {
        left: -1920,
        top: 40,
        right: 0,
        bottom: 1080,
    };
    for rows in 1..=6 {
        let h = TOP + rows * ROW + 56;
        let (x, y) = centered(work, WIDTH, h);
        assert_eq!(x + WIDTH / 2, -960);
        assert!((y + h / 2 - 560).abs() <= 1);
    }
}

unsafe fn position(hwnd: HWND, anchor: HWND) {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST);
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return;
    }
    let mut dx = 0;
    let mut dy = 0;
    let dpi = if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 {
        dx
    } else {
        GetDpiForWindow(hwnd)
    } as i32;
    let width = (WIDTH + 2 * PAD) * dpi / 96;
    let height = (UI.with_borrow(Model::height) + 2 * PAD) * dpi / 96;
    // Only the outer strips use per-pixel alpha. The edit control's GDI drawing
    // has no alpha, so it must stay in the opaque middle.
    let glass = (PAD + view::RADIUS) * dpi / 96;
    let margins = MARGINS {
        cxLeftWidth: glass,
        cxRightWidth: glass,
        cyTopHeight: glass,
        cyBottomHeight: glass,
    };
    DwmExtendFrameIntoClientArea(hwnd, &margins);
    let (x, y) = centered(info.rcWork, width, height);
    SetWindowPos(
        hwnd,
        null_mut(),
        x,
        y,
        width,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    InvalidateRect(hwnd, null(), 0);
}
unsafe fn layout_edit(dpi: i32) {
    let scale = |v: i32| v * dpi / 96;
    let edit = UI.with_borrow(|m| m.edit);
    if edit.is_null() {
        return;
    }
    let font = view::font(scale(21), 400, "Segoe UI Variable Text");
    MoveWindow(
        edit,
        scale(62 + PAD),
        scale(28 + PAD),
        scale(478),
        scale(31),
        1,
    );
    SendMessageW(edit, WM_SETFONT, font as usize, 1);
    let old = UI.with_borrow_mut(|m| std::mem::replace(&mut m.edit_font, font));
    if !old.is_null() {
        DeleteObject(old);
    }
}
// Re-read the Start menu (~0.3 s, off thread) so new installs appear without a restart.
fn reload_apps(hwnd: HWND) {
    let tx = UI
        .with_borrow_mut(|m| (!std::mem::replace(&mut m.loading, true)).then(|| m.catalog.clone()));
    let Some(Some(tx)) = tx else { return };
    let id = hwnd as usize;
    thread::spawn(move || unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let _ = tx.send(apps());
        PostMessageW(id as HWND, READY, 0, 0);
        CoUninitialize();
    });
}
fn word_start(text: &[u16], caret: usize) -> usize {
    let sep = |c: &u16| matches!(*c, 0x20 | 0x09 | 0x5c | 0x2f);
    let before = &text[..caret.min(text.len())];
    let end = before.iter().rposition(|c| !sep(c)).map_or(0, |i| i + 1);
    before[..end].iter().rposition(sep).map_or(0, |i| i + 1)
}

#[test]
fn ctrl_backspace_stops_at_words_and_paths() {
    for (text, start) in [
        ("cmd /k dir", 7),
        (r"C:\Users\me\", 9),
        ("abc   ", 0),
        ("", 0),
    ] {
        let t: Vec<u16> = text.encode_utf16().collect();
        assert_eq!(word_start(&t, t.len()), start, "{text}");
    }
}
// The plain EDIT control types a box character for Ctrl+Backspace.
unsafe fn delete_word(edit: HWND) {
    let (mut start, mut end) = (0u32, 0u32);
    SendMessageW(
        edit,
        EM_GETSEL,
        &raw mut start as usize,
        &raw mut end as isize,
    );
    if start == end {
        let mut buf = vec![0; 32768];
        let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32) as usize;
        start = word_start(&buf[..n], end as usize) as u32;
    }
    SendMessageW(edit, EM_SETSEL, start as usize, end as isize);
    SendMessageW(edit, EM_REPLACESEL, 1, w!("") as isize);
}
unsafe fn show(hwnd: HWND) {
    reload_apps(hwnd);
    let edit = UI.with_borrow(|m| m.edit);
    let previous = GetForegroundWindow();
    position(hwnd, previous);
    // Windows refuses SetForegroundWindow from a background app, which left the
    // palette visible but without keyboard focus. Sharing the focused app's input
    // queue for the switch is allowed.
    let theirs = GetWindowThreadProcessId(previous, null_mut());
    let ours = GetCurrentThreadId();
    let attached = theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, 1) != 0;
    ShowWindow(hwnd, SW_SHOW);
    BringWindowToTop(hwnd);
    SetForegroundWindow(hwnd);
    SetFocus(edit);
    if attached {
        AttachThreadInput(ours, theirs, 0);
    }
    SendMessageW(edit, EM_SETSEL, 0, -1);
}
unsafe fn launch(hwnd: HWND, raw: bool, admin: bool) {
    let item = UI.with_borrow(|m| {
        if raw {
            Some(Item::raw(m.query.trim()))
        } else {
            m.hits.get(m.selected).cloned()
        }
    });
    let Some(item) = item else { return };
    match execute(&item, admin) {
        Ok(()) => {
            ShowWindow(hwnd, SW_HIDE);
            SetWindowTextW(UI.with_borrow(|m| m.edit), w!(""));
        }
        Err(e) => {
            UI.with_borrow_mut(|m| m.error = e);
            InvalidateRect(hwnd, null(), 0);
        }
    }
}
unsafe fn execute(item: &Item, admin: bool) -> Result<(), String> {
    let mut target = item.target.clone();
    if item.kind != "App" && target.contains('%') {
        let mut buf = vec![0; 32768];
        let n =
            ExpandEnvironmentStringsW(wide(&target).as_ptr(), buf.as_mut_ptr(), buf.len() as u32);
        if n == 0 || n as usize > buf.len() {
            return Err("Cannot expand this path".into());
        }
        target = String::from_utf16_lossy(&buf[..n as usize - 1]);
    }
    let (file, args) = if item.kind == "Run" {
        split_command(&target)?
    } else {
        (target.as_str(), "")
    };
    let params = wide(args);
    let result = ShellExecuteW(
        WINDOW.get(),
        if admin { w!("runas") } else { null() },
        wide(file).as_ptr(),
        if args.is_empty() {
            null()
        } else {
            params.as_ptr()
        },
        null(),
        SW_SHOWNORMAL,
    ) as isize;
    match result {
        33.. => Ok(()),
        2 | 3 => Err("Not found. Check the command or path.".into()),
        5 if admin => Err("Administrator access was cancelled or denied".into()),
        5 => Err("Access denied".into()),
        _ => Err(format!("Windows could not open this item ({result})")),
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            DestroyWindow(hwnd);
        }
        WM_DESTROY => PostQuitMessage(0),
        OPEN => show(hwnd),
        WM_ACTIVATE if wp as u16 == 0 => {
            ShowWindow(hwnd, SW_HIDE);
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, view::WHITE);
            SetBkColor(wp as HDC, view::FIELD);
            return UI.with_borrow(|m| m.brush as isize);
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE as usize => {
            let mut buf = vec![0; 32768];
            let n = GetWindowTextW(lp as HWND, buf.as_mut_ptr(), buf.len() as i32);
            UI.with_borrow_mut(|m| {
                m.query = String::from_utf16_lossy(&buf[..n as usize]);
                m.update();
            });
            position(hwnd, hwnd);
        }
        WM_DPICHANGED => {
            layout_edit(wp as u16 as i32);
            PostMessageW(hwnd, WM_DISPLAYCHANGE, 0, 0);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE if IsWindowVisible(hwnd) != 0 => position(hwnd, hwnd),
        WM_ERASEBKGND => return 1,
        WM_PAINT => view::paint(hwnd),
        WM_LBUTTONDOWN => {
            let x = (lp as u16 as i32) * 96 / GetDpiForWindow(hwnd) as i32 - PAD;
            let y = (lp as u32 >> 16) as i32 * 96 / GetDpiForWindow(hwnd) as i32 - PAD;
            // A click on the shadow counts as a click outside the palette.
            let outside = x < 0 || y < 0 || x > WIDTH || y > UI.with_borrow(Model::height);
            if outside || (x > WIDTH - 68 && y < 76) {
                ShowWindow(hwnd, SW_HIDE);
            } else if x > WIDTH - 110 && y > UI.with_borrow(Model::height) - 49 {
                DestroyWindow(hwnd);
            } else if (TOP..TOP + 6 * ROW).contains(&y) {
                let hit = UI.with_borrow_mut(|m| {
                    let i = m.start() + ((y - TOP) / ROW) as usize;
                    if i >= m.hits.len() {
                        return false;
                    }
                    m.selected = i;
                    true
                });
                if hit {
                    launch(hwnd, false, false);
                }
            } else if y < 76 {
                SetFocus(UI.with_borrow(|m| m.edit));
            }
        }
        WM_MOUSEWHEEL => navigate(hwnd, (wp as i32 >> 16) < 0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
unsafe fn navigate(hwnd: HWND, next: bool) {
    UI.with_borrow_mut(|m| {
        let len = m.hits.len().max(1);
        m.selected = (m.selected + if next { 1 } else { len - 1 }) % len;
        m.error.clear();
        m.prefetch();
    });
    InvalidateRect(hwnd, null(), 0);
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let class = w!("Runlet.Palette.1");
        let other = FindWindowW(class, null());
        if !other.is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(other, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(other, OPEN, 0, 0);
            return;
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // Resource 1 is assets/runlet.ico, embedded by build.rs.
            hIcon: LoadIconW(instance, 1 as _),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let scale = |x: i32| x * GetDpiForSystem() as i32 / 96;
        let (width, height) = (scale(WIDTH + 2 * PAD), scale(HEIGHT + 2 * PAD));
        view::load_icons();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_APPWINDOW,
            class,
            w!("Runlet"),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            panic!("{}", std::io::Error::last_os_error());
        }
        WINDOW.set(hwnd);
        // Hand the taskbar and Alt+Tab both sizes explicitly, not just the class icon.
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetricsForDpi(metric, GetDpiForSystem());
            let icon = LoadImageW(instance, 1 as _, IMAGE_ICON, size, size, LR_SHARED);
            SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
        }
        // Consume a hidden startup show state before the first shortcut.
        ShowWindow(hwnd, SW_HIDE);
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&DWMWCP_DONOTROUND as *const i32).cast(),
            4,
        );
        // Windows caps native rounding at 8px, so view::paint draws the corners,
        // border and shadow itself.
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&DWMWA_COLOR_NONE as *const u32).cast(),
            4,
        );
        let edit = CreateWindowExW(
            0,
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            0,
            0,
            0,
            0,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        if edit.is_null() {
            panic!("{}", std::io::Error::last_os_error());
        }
        let (requests, work) = mpsc::channel::<String>();
        let (tx, rx) = mpsc::channel();
        UI.with_borrow_mut(|m| {
            m.requests = Some(requests);
            m.catalog = Some(tx);
            m.edit = edit;
            m.items = defaults();
            m.update();
            m.status = "Loading apps…".into();
            m.brush = CreateSolidBrush(view::FIELD);
        });
        layout_edit(GetDpiForWindow(hwnd) as i32);
        SendMessageW(edit, EM_SETLIMITTEXT, 32766, 0);
        SendMessageW(
            edit,
            EM_SETCUEBANNER,
            1,
            w!("Search apps, settings or commands").cast::<u16>() as isize,
        );
        let id = hwnd as usize;
        let (icon_tx, icon_rx) = mpsc::channel();
        thread::spawn(move || {
            WINDOW.set(id as HWND);
            let hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(shortcut), GetModuleHandleW(null()), 0);
            if hook.is_null() {
                MessageBoxW(
                    null_mut(),
                    w!("Win+R is unavailable. Open Runlet from its shortcut."),
                    w!("Runlet"),
                    MB_ICONWARNING,
                );
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
        });
        reload_apps(hwnd);
        thread::spawn(move || {
            CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            for target in work {
                if let Some(icon) = icons::load(&target) {
                    if icon_tx.send((target, icon)).is_err() {
                        break;
                    }
                    PostMessageW(id as HWND, ICONS, 0, 0);
                }
            }
            CoUninitialize();
        });
        if !std::env::args().any(|a| a == "--background") {
            show(hwnd);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == ICONS {
                UI.with_borrow_mut(|m| {
                    m.icons.extend(icon_rx.try_iter());
                });
                InvalidateRect(hwnd, null(), 0);
                continue;
            }
            if msg.message == READY {
                if let Ok(result) = rx.try_recv() {
                    UI.with_borrow_mut(|m| {
                        m.loading = false;
                        match result {
                            Ok(mut apps) => {
                                m.status = format!("{} apps", apps.len());
                                let mut items = defaults();
                                apps.retain(|a| {
                                    !items.iter().any(|i| i.name.eq_ignore_ascii_case(&a.name))
                                });
                                items.extend(apps);
                                // Keep the selection unless the catalog really changed.
                                let same = items.len() == m.items.len()
                                    && items
                                        .iter()
                                        .zip(&m.items)
                                        .all(|(a, b)| a.target == b.target);
                                if !same {
                                    m.items = items;
                                    m.update();
                                }
                            }
                            Err(e) => m.status = e,
                        }
                    });
                    position(hwnd, hwnd);
                }
                continue;
            }
            if msg.message == WM_KEYDOWN {
                match msg.wParam as u16 {
                    VK_ESCAPE => {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                    VK_UP | VK_DOWN => navigate(hwnd, msg.wParam == VK_DOWN as usize),
                    VK_RETURN => {
                        let ctrl = down(VK_CONTROL);
                        let shift = down(VK_SHIFT);
                        launch(hwnd, ctrl && !shift, ctrl && shift);
                    }
                    VK_BACK if down(VK_CONTROL) => delete_word(edit),
                    VK_A if down(VK_CONTROL) => {
                        SendMessageW(edit, EM_SETSEL, 0, -1);
                    }
                    _ => {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[test]
#[ignore = "live Windows catalog benchmark"]
fn catalog_benchmark() {
    use std::time::Instant;
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let start = Instant::now();
        let apps = apps().unwrap();
        println!("{} apps in {:?}", apps.len(), start.elapsed());
        let mut items = defaults();
        items.extend(apps);
        let start = Instant::now();
        for _ in 0..1000 {
            for q in ["a", "ru", "rusty", "taskmgr", "cmd", "arg"] {
                std::hint::black_box(results(&items, q));
            }
        }
        println!("search average {:?}", start.elapsed() / 6000);
        let start = Instant::now();
        let mut count = 0;
        let mut app_icons = 0;
        for item in &items {
            let icon = icons::load(&item.target);
            if item.kind == "App" && icon.is_none() {
                println!("No shell icon for {}", item.name);
            }
            if let Some(h) = icon {
                DestroyIcon(h as HICON);
                count += 1;
                if item.kind == "App" {
                    app_icons += 1;
                }
            }
        }
        println!(
            "{count} icons ({app_icons} Start apps) in {:?}",
            start.elapsed()
        );
        CoUninitialize();
    }
}
