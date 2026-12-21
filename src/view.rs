use super::*;
const BG: u32 = 0x191817;
pub const FIELD: u32 = 0x282624;
pub const BORDER: u32 = 0x4a4846;
pub const WHITE: u32 = 0xf8f6f4;
const MUTED: u32 = 0xaaa7a6;
const ACCENT: u32 = 0x629fff;
const LINE: u32 = 0x363432;
// Private Lucide subset, registered only for the lifetime of this process.
pub unsafe fn load_icons() {
    let bytes = include_bytes!("../assets/lucide.ttf");
    let mut count = 0;
    let handle = AddFontMemResourceEx(
        bytes.as_ptr().cast(),
        bytes.len() as u32,
        null(),
        &raw mut count,
    );
    assert!(!handle.is_null() && count == 1, "Could not load Lucide");
}
pub unsafe fn font(size: i32, weight: i32, name: &str) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(name).as_ptr(),
    )
}

pub const RADIUS: i32 = 20;

// Signed distance to a rounded box, negative inside (Inigo Quilez's formula).
fn rounded_box(x: f32, y: f32, l: f32, t: f32, r: f32, b: f32, radius: f32) -> f32 {
    let qx = (x - (l + r) / 2.0).abs() - ((r - l) / 2.0 - radius);
    let qy = (y - (t + b) / 2.0).abs() - ((b - t) / 2.0 - radius);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

#[test]
fn rounded_box_distance() {
    let d = |x, y| rounded_box(x, y, 0.0, 0.0, 100.0, 60.0, 20.0);
    assert_eq!(d(50.0, 30.0), -30.0);
    assert_eq!(d(50.0, 0.0), 0.0);
    assert_eq!(d(-5.0, 30.0), 5.0);
    // The corner pixel sits outside the curve, unlike a plain rectangle.
    assert!(d(1.0, 1.0) > 4.0);
}

// GDI leaves alpha at zero, so set it here: anti-aliased card edge, a 1px border
// and a soft shadow, all premultiplied for DWM. Pixels are BGRA.
fn finish(pixels: &mut [u8], width: usize, k: f32, card_height: f32) {
    let (l, t) = (PAD as f32 * k, PAD as f32 * k);
    let (r, b) = (l + WIDTH as f32 * k, t + card_height * k);
    let radius = RADIUS as f32 * k;
    let (offset, blur) = (8.0 * k, 22.0 * k);
    let border = [
        (BORDER >> 16) as f32,
        (BORDER >> 8 & 0xff) as f32,
        (BORDER & 0xff) as f32,
    ];
    for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
        let d = rounded_box(x, y, l, t, r, b, radius);
        let cover = (0.5 - d).clamp(0.0, 1.0);
        let fade = (1.0 - rounded_box(x, y, l, t + offset, r, b + offset, radius).max(0.0) / blur)
            .clamp(0.0, 1.0);
        let shadow = 0.5 * fade * fade;
        let edge = (d + 1.5).clamp(0.0, 1.0) * k.min(1.0);
        for c in 0..3 {
            let mixed = px[c] as f32 + (border[c] - px[c] as f32) * edge;
            px[c] = (mixed * cover).round() as u8;
        }
        px[3] = ((cover + shadow * (1.0 - cover)) * 255.0).round() as u8;
    }
}

// Anti-aliased replacement for GDI RoundRect, which has no smoothing.
// Coordinates are physical pixels; only the colour channels are written.
fn fill(pixels: &mut [u8], width: usize, [l, t, r, b]: [f32; 4], radius: f32, color: u32) {
    let rgb = [
        (color >> 16) as f32,
        (color >> 8 & 0xff) as f32,
        (color & 0xff) as f32,
    ];
    let height = pixels.len() / 4 / width;
    let rows = (t.floor().max(0.0) as usize)..(b.ceil() as usize).min(height);
    let cols = (l.floor().max(0.0) as usize)..(r.ceil() as usize).min(width);
    for y in rows {
        for x in cols.clone() {
            let d = rounded_box(x as f32 + 0.5, y as f32 + 0.5, l, t, r, b, radius);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover > 0.0 {
                let px = &mut pixels[(y * width + x) * 4..][..3];
                for c in 0..3 {
                    px[c] = (px[c] as f32 + (rgb[c] - px[c] as f32) * cover).round() as u8;
                }
            }
        }
    }
}

#[test]
fn fill_blends_only_the_curved_edge() {
    let mut px = vec![0u8; 20 * 20 * 4];
    fill(&mut px, 20, [0.0, 0.0, 20.0, 20.0], 8.0, 0xff_ff_ff);
    let at = |x: usize, y: usize| px[(y * 20 + x) * 4];
    assert_eq!(at(10, 10), 255);
    assert_eq!(at(0, 0), 0);
    assert!(
        (1..255).contains(&at(1, 3)),
        "corner edge is partly covered"
    );
}

pub unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(hwnd, &mut ps);
    let dc = CreateCompatibleDC(screen);
    let dpi = GetDpiForWindow(hwnd) as i32;
    let s = |x: i32| x * dpi / 96;
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let (w, h) = (client.right, client.bottom);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
        return;
    }
    let old = SelectObject(dc, bitmap);
    // Draw in card coordinates; the margin around the card holds the shadow.
    SetViewportOrgEx(dc, s(PAD), s(PAD), null_mut());
    SetBkMode(dc, TRANSPARENT as i32);
    let k = dpi as f32 / 96.0;
    let pad = s(PAD) as f32;
    // `radius` keeps RoundRect's meaning: the corner ellipse's diameter.
    let rect = |x: i32, y: i32, r: i32, b: i32, color: u32, radius: i32| {
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize);
        let edges = [x, y, r, b].map(|v| v as f32 * k + pad);
        fill(pixels, w as usize, edges, radius as f32 * k / 2.0, color);
    };
    let text = |label: &str, x, y, right, size, color, weight| {
        let face = font(
            s(size),
            weight,
            if label.starts_with(|c: char| ('\u{e000}'..='\u{f8ff}').contains(&c)) {
                "lucide"
            } else {
                "Segoe UI Variable Text"
            },
        );
        let prev = SelectObject(dc, face);
        SetTextColor(dc, color);
        let mut area = RECT {
            left: s(x),
            top: s(y - 18),
            right: s(right),
            bottom: s(y + 18),
        };
        DrawTextW(
            dc,
            wide(label).as_ptr(),
            -1,
            &mut area,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, prev);
        DeleteObject(face);
    };
    let card_height = UI.with_borrow(|m| {
        let h = m.height();
        rect(0, 0, WIDTH + 1, h + 1, BG, 0);
        rect(13, 13, 608, 73, 0x514a44, 30);
        rect(14, 14, 607, 72, FIELD, 28);
        text("\u{e154}", 30, 42, 59, 23, ACCENT, 400);
        rect(548, 29, 592, 56, 0x403e3b, 14);
        text("Esc", 560, 42, 590, 13, WHITE, 500);
        let label = if m.query.trim().is_empty() {
            "QUICK ACCESS".into()
        } else {
            format!("RESULTS    {} / {}", m.selected + 1, m.hits.len())
        };
        text(&label, 28, 97, 230, 12, MUTED, 600);
        text(&m.status, 519, 97, 599, 12, MUTED, 400);
        for (i, item) in m.hits.iter().enumerate().skip(m.start()).take(6) {
            let y = TOP + (i - m.start()) as i32 * ROW;
            let active = m.selected == i;
            let (glyph, color, tile) = match item.kind {
                "Settings" => ("\u{e157}", 0xffc498, 0x453628),
                "Folder" => ("\u{e0dc}", 0x8bd6fa, 0x273541),
                "App" => ("\u{e104}", 0xffbfbf, 0x483339),
                "Run" => ("\u{e0bd}", ACCENT, 0x243040),
                _ => (
                    match item.target.as_str() {
                        "explorer.exe" => "\u{e0dc}",
                        "taskmgr.exe" => "\u{e038}",
                        "notepad.exe" => "\u{e59a}",
                        "calc.exe" => "\u{e1bb}",
                        _ => "\u{e184}",
                    },
                    ACCENT,
                    0x243040,
                ),
            };
            if active {
                rect(13, y, 608, y + 54, 0x30445e, 26);
                rect(14, y + 1, 607, y + 53, 0x232d39, 24);
                rect(14, y + 14, 18, y + 40, ACCENT, 4);
            }
            if let Some(&icon) = m.icons.get(&item.target).filter(|&&h| h != 0) {
                DrawIconEx(
                    dc,
                    s(30),
                    s(y + 11),
                    icon as HICON,
                    s(32),
                    s(32),
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            } else {
                rect(24, y + 9, 62, y + 46, tile, 14);
                text(glyph, 33, y + 27, 60, 21, color, 400);
            }
            text(
                &item.name,
                80,
                y + 27,
                427,
                17,
                WHITE,
                if active { 600 } else { 400 },
            );
            let detail = if item.kind == "Command" {
                &item.target
            } else {
                item.kind
            };
            text(
                detail,
                451,
                y + 27,
                560,
                13,
                if active { ACCENT } else { MUTED },
                400,
            );
            if active {
                rect(558, y + 12, 593, y + 42, ACCENT, 16);
                text("\u{e0a5}", 566, y + 27, 591, 19, 0x161514, 400);
            }
        }

        let y = h - 25;

        rect(21, h - 49, WIDTH - 20, h - 47, LINE, 0);
        if m.error.is_empty() {
            for (x, width, key, label) in [
                (22, 44, "\u{e04e}\u{e046}", "Select"),
                (124, 49, "Enter", "Open"),
                (232, 93, "Ctrl + Enter", "Run as typed"),
            ] {
                rect(x, y - 12, x + width, y + 13, 0x302e2b, 12);
                text(key, x + 8, y, x + width, 14, WHITE, 400);
                text(label, x + width + 8, y, x + width + 110, 13, MUTED, 400);
            }
        } else {
            text(&m.error, 24, y, 485, 14, 0x9999ff, 600);
        }
        text("\u{e143}", 503, y, 524, 16, MUTED, 400);
        text("Quit Runlet", 526, y, 610, 13, WHITE, 500);
        h
    });
    GdiFlush();
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize);
    finish(pixels, w as usize, dpi as f32 / 96.0, card_height as f32);
    SetViewportOrgEx(dc, 0, 0, null_mut());
    BitBlt(screen, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}
