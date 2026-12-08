#![allow(unsafe_op_in_unsafe_fn)]

use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Controls::*, WindowsAndMessaging::*},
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
pub const BACKGROUND: u32 = rgb(33, 35, 38);
pub const SIDEBAR: u32 = rgb(26, 28, 31);
pub const PANEL: u32 = rgb(42, 44, 48);
pub const FIELD: u32 = rgb(31, 33, 36);
pub const BORDER: u32 = rgb(65, 67, 72);
pub const TEXT: u32 = rgb(238, 234, 228);
pub const MUTED: u32 = rgb(173, 173, 170);
pub const ACCENT: u32 = rgb(196, 164, 130);
pub const ERROR: u32 = rgb(225, 162, 151);
pub const SUCCESS: u32 = rgb(167, 188, 153);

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
    let semantic = match tone {
        1 => Some((rgb(157, 180, 144), BACKGROUND, rgb(137, 159, 124))),
        2 => Some((rgb(86, 53, 53), rgb(242, 214, 208), rgb(104, 62, 61))),
        3 => Some((rgb(57, 84, 107), rgb(232, 240, 247), rgb(47, 72, 93))),
        _ => None,
    };
    let background = if nav {
        if selected || pressed { PANEL } else { SIDEBAR }
    } else if let Some((normal, _, down)) = semantic.filter(|_| !disabled) {
        if pressed { down } else { normal }
    } else if primary && !disabled {
        if pressed { rgb(169, 139, 109) } else { ACCENT }
    } else if pressed {
        rgb(58, 60, 65)
    } else {
        rgb(49, 52, 56)
    };
    let foreground = if disabled {
        rgb(132, 133, 132)
    } else if let Some((_, text, _)) = semantic {
        text
    } else if primary {
        BACKGROUND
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
    if nav {
        rect.left += 18;
    }
    DrawTextW(
        hdc,
        text.as_ptr(),
        n as i32,
        &mut rect,
        DT_VCENTER | DT_SINGLELINE | if nav { DT_LEFT } else { DT_CENTER },
    );
    SelectObject(hdc, old_f);
    if item.itemState & ODS_FOCUS != 0 {
        InflateRect(&mut rect, -5, -5);
        SetTextColor(hdc, foreground);
        DrawFocusRect(hdc, &rect);
    }
    true
}
