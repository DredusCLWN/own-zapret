#![allow(unsafe_op_in_unsafe_fn)]

use std::ptr::null_mut;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::*, HiDpi::*, Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE}, WindowsAndMessaging::*,
        },
    },
    core::w,
};

pub unsafe fn style_field(hwnd: HWND, combo: bool, dpi: u32) {
    SetWindowSubclass(hwnd, Some(field_proc), 1, combo as usize);
    if combo {
        SendMessageW(hwnd, CB_SETMINVISIBLE, 8, 0);
        SendMessageW(hwnd, CB_SETITEMHEIGHT, usize::MAX, (30 * dpi / 96) as isize);
        SendMessageW(hwnd, CB_SETITEMHEIGHT, 0, (26 * dpi / 96) as isize);
    }
}

unsafe fn draw_combo_text(hwnd: HWND, hdc: HDC, index: isize, rect: &mut RECT, selected: bool) {
    fill(hdc, rect, if selected { PANEL } else { FIELD });
    if index < 0 {
        return;
    }
    let length = SendMessageW(hwnd, CB_GETLBTEXTLEN, index as usize, 0);
    if length < 0 {
        return;
    }
    let mut text = vec![0u16; length as usize + 1];
    SendMessageW(
        hwnd,
        CB_GETLBTEXT,
        index as usize,
        text.as_mut_ptr() as isize,
    );
    let old = SelectObject(hdc, SendMessageW(hwnd, WM_GETFONT, 0, 0) as _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, if selected { ACCENT } else { TEXT });
    rect.left += 10;
    rect.right -= 8;
    DrawTextW(
        hdc,
        text.as_ptr(),
        length as i32,
        rect,
        DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
}

pub unsafe fn draw_combo(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_COMBOBOX {
        return false;
    }
    let mut rect = item.rcItem;
    draw_combo_text(
        item.hwndItem,
        item.hDC,
        item.itemID as i32 as isize,
        &mut rect,
        item.itemState & ODS_SELECTED != 0,
    );
    true
}

unsafe extern "system" fn field_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    combo: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(field_proc), id);
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    if combo != 0 && msg == WM_PAINT {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);
        fill(hdc, &rect, FIELD);
        let selected = SendMessageW(hwnd, CB_GETCURSEL, 0, 0);
        let mut text = rect;
        text.right -= 32;
        draw_combo_text(hwnd, hdc, selected, &mut text, false);
        let pen = CreatePen(PS_SOLID, 1, MUTED);
        let old = SelectObject(hdc, pen);
        let x = rect.right - 18;
        let y = rect.bottom / 2;
        MoveToEx(hdc, x - 4, y - 2, std::ptr::null_mut());
        LineTo(hdc, x, y + 2);
        LineTo(hdc, x + 4, y - 2);
        SelectObject(hdc, old);
        DeleteObject(pen);
        if windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == hwnd {
            InflateRect(&mut rect, -3, -3);
            DrawFocusRect(hdc, &rect);
        }
        EndPaint(hwnd, &ps);
        return 0;
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if msg == WM_NCPAINT || (combo != 0 && msg == WM_SETFOCUS) {
        let hdc = GetWindowDC(hwnd);
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let r = RECT {
            left: 0,
            top: 0,
            right: r.right - r.left,
            bottom: r.bottom - r.top,
        };
        FrameRect(hdc, &r, solid(hdc, BORDER));
        ReleaseDC(hwnd, hdc);
    }
    if combo != 0 && [WM_SETFOCUS, WM_KILLFOCUS, WM_ENABLE, CB_SETCURSEL].contains(&msg) {
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    result
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}
// Палитра в духе Codex: глубокий нейтральный charcoal, hairline-рамки,
// мягкий светлый текст и один спокойный мятный акцент.
pub const BACKGROUND: u32 = rgb(13, 15, 17);
pub const SIDEBAR: u32 = rgb(18, 20, 23);
pub const PANEL: u32 = rgb(24, 27, 31);
pub const FIELD: u32 = rgb(17, 19, 22);
pub const BORDER: u32 = rgb(42, 47, 53);
pub const TEXT: u32 = rgb(232, 235, 238);
pub const MUTED: u32 = rgb(139, 146, 153);
pub const ACCENT: u32 = rgb(94, 205, 165);
pub const ERROR: u32 = rgb(240, 118, 118);
pub const SUCCESS: u32 = rgb(94, 205, 165);

#[repr(usize)]
#[derive(Clone, Copy)]
pub enum ButtonTone {
    Neutral = 0,
    Connect = 1,
    Disconnect = 2,
    Telegram = 3,
}

pub unsafe fn set_tone(hwnd: HWND, tone: ButtonTone) {
    SetPropW(hwnd, w!("OZ.Tone"), tone as usize as _);
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

pub unsafe fn solid(hdc: HDC, color: u32) -> HBRUSH {
    SetDCBrushColor(hdc, color);
    GetStockObject(DC_BRUSH) as HBRUSH
}
pub unsafe fn fill(hdc: HDC, r: &RECT, color: u32) {
    FillRect(hdc, r, solid(hdc, color));
}
pub unsafe fn panel(hdc: HDC, r: &RECT, dpi: u32) {
    let brush = CreateSolidBrush(PANEL);
    let pen = CreatePen(PS_SOLID, 1, BORDER);
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    let radius = 10 * dpi as i32 / 96;
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}
thread_local! {
    static ICON_FONT: std::cell::UnsafeCell<HFONT> = const { std::cell::UnsafeCell::new(null_mut()) };
    static ICON_FONT_TRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Шрифт глифов: Segoe Fluent Icons, иначе Segoe MDL2 Assets, иначе null (иконки отключены).
pub unsafe fn init_icon_font(dpi: u32) {
    if ICON_FONT_TRIED.with(|t| t.get()) {
        return;
    }
    ICON_FONT_TRIED.with(|t| t.set(true));
    let height = (18 * dpi as i32 / 96).max(14);
    for face in ["Segoe Fluent Icons", "Segoe MDL2 Assets"] {
        let face_w: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
        let font = CreateFontW(
            -height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face_w.as_ptr(),
        );
        let hdc = GetDC(null_mut());
        let mut name = vec![0u16; 64];
        let n = GetTextFaceW(hdc, 63, name.as_mut_ptr());
        ReleaseDC(null_mut(), hdc);
        let actual = String::from_utf16_lossy(&name[..n.max(0) as usize]);
        if actual == face {
            ICON_FONT.with(|c| *c.get() = font);
            return;
        }
        DeleteObject(font);
    }
}
pub unsafe fn icon_font() -> HFONT {
    ICON_FONT.with(|c| *c.get())
}

/// Клик-подкласс: подсветка кнопки при наведении курсора.
unsafe extern "system" fn button_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(button_proc), id);
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    match msg {
        WM_MOUSEMOVE => {
            if GetPropW(hwnd, w!("OZ.Hover")).is_null() {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0xFFFFFFFF,
                };
                TrackMouseEvent(&mut track);
                SetPropW(hwnd, w!("OZ.Hover"), 1usize as _);
                InvalidateRect(hwnd, null_mut(), 0);
            }
        }
        WM_MOUSELEAVE if !GetPropW(hwnd, w!("OZ.Hover")).is_null() => {
            RemovePropW(hwnd, w!("OZ.Hover"));
            InvalidateRect(hwnd, null_mut(), 0);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

pub unsafe fn style_button(hwnd: HWND) {
    SetWindowSubclass(hwnd, Some(button_proc), 2, 0);
}

unsafe fn draw_glyph(hdc: HDC, font: HFONT, glyph: u16, x: i32, r: &RECT) {
    let old = SelectObject(hdc, font);
    let mut gr = RECT {
        left: x,
        top: r.top,
        right: x + 28,
        bottom: r.bottom,
    };
    let g = [glyph];
    DrawTextW(
        hdc,
        g.as_ptr(),
        1,
        &mut gr,
        DT_SINGLELINE | DT_VCENTER | DT_CENTER,
    );
    SelectObject(hdc, old);
}

pub unsafe fn colors(hwnd: HWND, hdc: HDC) -> LRESULT {
    let bg = if !GetPropW(hwnd, w!("OZ.Input")).is_null() {
        FIELD
    } else if !GetPropW(hwnd, w!("OZ.Panel")).is_null() {
        PANEL
    } else if !GetPropW(hwnd, w!("OZ.Sidebar")).is_null() {
        SIDEBAR
    } else {
        BACKGROUND
    };
    let fg = if !GetPropW(hwnd, w!("OZ.Error")).is_null() {
        ERROR
    } else if !GetPropW(hwnd, w!("OZ.Accent")).is_null() {
        ACCENT
    } else if !GetPropW(hwnd, w!("OZ.Success")).is_null() {
        SUCCESS
    } else if !GetPropW(hwnd, w!("OZ.Muted")).is_null() {
        MUTED
    } else {
        TEXT
    };
    SetTextColor(hdc, fg);
    SetBkColor(hdc, bg);
    SetBkMode(hdc, TRANSPARENT as i32);
    solid(hdc, bg) as LRESULT
}
pub unsafe fn draw_button(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_BUTTON {
        return false;
    }
    let hwnd = item.hwndItem;
    let hdc = item.hDC;
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let nav = !GetPropW(hwnd, w!("OZ.Nav")).is_null();
    let selected = !GetPropW(hwnd, w!("OZ.Selected")).is_null();
    let primary = !GetPropW(hwnd, w!("OZ.Primary")).is_null();
    let tone = GetPropW(hwnd, w!("OZ.Tone")) as usize;
    let hover = !GetPropW(hwnd, w!("OZ.Hover")).is_null() && !disabled && !pressed;
    let semantic = match tone {
        1 => Some((
            rgb(35, 62, 51),
            rgb(42, 74, 60),
            rgb(151, 224, 194),
            rgb(28, 50, 41),
        )),
        2 => Some((
            rgb(72, 40, 42),
            rgb(88, 48, 50),
            rgb(244, 205, 205),
            rgb(58, 32, 34),
        )),
        3 => Some((
            rgb(40, 58, 78),
            rgb(48, 70, 94),
            rgb(214, 232, 247),
            rgb(32, 47, 64),
        )),
        _ => None,
    };
    let background = if nav {
        if selected || pressed {
            PANEL
        } else if hover {
            rgb(21, 24, 28)
        } else {
            SIDEBAR
        }
    } else if let Some((normal, hov, _, down)) = semantic.filter(|_| !disabled) {
        if pressed { down } else if hover { hov } else { normal }
    } else if primary && !disabled {
        // Светлая primary-кнопка на тёмном фоне — приём Codex/OpenAI.
        if pressed {
            rgb(201, 206, 212)
        } else if hover {
            rgb(245, 247, 249)
        } else {
            rgb(232, 235, 238)
        }
    } else if pressed {
        rgb(25, 28, 32)
    } else if hover {
        rgb(39, 44, 50)
    } else {
        rgb(31, 35, 40)
    };
    let foreground = if disabled {
        rgb(110, 116, 122)
    } else if let Some((_, _, text, _)) = semantic {
        text
    } else if primary {
        rgb(16, 18, 20)
    } else if selected {
        ACCENT
    } else {
        TEXT
    };
    let mut rect = item.rcItem;
    fill(
        hdc,
        &rect,
        if nav {
            SIDEBAR
        } else if !GetPropW(hwnd, w!("OZ.Panel")).is_null() {
            PANEL
        } else {
            BACKGROUND
        },
    );
    let pen = CreatePen(
        PS_SOLID,
        1,
        if ((primary || semantic.is_some()) && !disabled) || nav {
            background
        } else {
            BORDER
        },
    );
    let brush = CreateSolidBrush(background);
    let old_p = SelectObject(hdc, pen);
    let old_b = SelectObject(hdc, brush);
    RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, 8, 8);
    SelectObject(hdc, old_p);
    SelectObject(hdc, old_b);
    DeleteObject(pen);
    DeleteObject(brush);
    if nav && selected {
        let line = RECT {
            left: rect.left + 1,
            top: rect.top + 11,
            right: rect.left + 4,
            bottom: rect.bottom - 11,
        };
        fill(hdc, &line, ACCENT);
    }
    let n = GetWindowTextLengthW(hwnd).max(0) as usize;
    let mut text = vec![0u16; n + 1];
    GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
    let font = SendMessageW(hwnd, WM_GETFONT, 0, 0);
    let old_f = SelectObject(hdc, font as _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, foreground);
    let mut align = if nav { DT_LEFT } else { DT_CENTER };
    let glyph = GetPropW(hwnd, w!("OZ.Icon")) as u16;
    let ifont = if glyph != 0 { icon_font() } else { null_mut() };
    if !ifont.is_null() {
        let scale = GetDpiForWindow(hwnd).max(96) as f64 / 96.0;
        let icon_w = (18.0 * scale) as i32;
        let gap = (10.0 * scale) as i32;
        let mut size = SIZE::default();
        GetTextExtentPoint32W(hdc, text.as_ptr(), n as i32, &mut size);
        if nav {
            let x = rect.left + (14.0 * scale) as i32;
            draw_glyph(hdc, ifont, glyph, x, &rect);
            rect.left = x + icon_w + gap;
        } else {
            let group = icon_w + gap + size.cx;
            let x = rect.left + ((rect.right - rect.left) - group) / 2;
            draw_glyph(hdc, ifont, glyph, x, &rect);
            rect.left = x + icon_w + gap;
        }
        align = DT_LEFT;
    } else if nav {
        rect.left += 18;
    }
    DrawTextW(
        hdc,
        text.as_ptr(),
        n as i32,
        &mut rect,
        DT_VCENTER | DT_SINGLELINE | align,
    );
    SelectObject(hdc, old_f);
    if item.itemState & ODS_FOCUS != 0 {
        InflateRect(&mut rect, -5, -5);
        SetTextColor(hdc, foreground);
        DrawFocusRect(hdc, &rect);
    }
    true
}
