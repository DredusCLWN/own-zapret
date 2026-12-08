#![allow(unsafe_op_in_unsafe_fn)]

use crate::app::{self, Action, Event};
use crate::theme;
use ownzapret::Result;
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
    time::Instant,
};
use windows_sys::Win32::{
    System::SystemServices::SS_LEFT, UI::Input::KeyboardAndMouse::EnableWindow,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Controls::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const HOME: u16 = 10;
const SETTINGS: u16 = 11;
const ABOUT: u16 = 12;
const ADMIN: u16 = 13;
const EXIT: u16 = 14;
const DIAGNOSTICS: u16 = 15;
const PROFILE: u16 = 100;
const TOGGLE: u16 = 101;
const STOP: u16 = 102;
const TELEGRAM: u16 = 103;
const OPEN_TG: u16 = 104;
const DIAGNOSE: u16 = 105;
const BEST: u16 = 106;
const FIX: u16 = 107;
const CANCEL: u16 = 108;
const GAME: u16 = 200;
const AUTO: u16 = 201;
const EXTENDED: u16 = 202;
const WATCHDOG: u16 = 203;
const RESTART: u16 = 204;


const DOMAINS: u16 = 208;
const TARGETS: u16 = 209;
const SAVE: u16 = 210;
const HOSTS: u16 = 211;
const DATA: u16 = 212;
const LOGS: u16 = 213;
const UPDATE_NOW: u16 = 214;
const STATUS: u16 = 300;
const OUTPUT: u16 = 301;
const ENGINE: u16 = 302;
const ABOUT_TEXT: u16 = 303;
const PAGE_TITLE: u16 = 304;
const PAGE_SUBTITLE: u16 = 305;
const TG_STATE: u16 = 306;
const FLOWSEAL_BANNER: u16 = 307;
const TRAY_MESSAGE: u32 = WM_APP + 7;
const SHOW_MESSAGE: u32 = WM_APP + 8;
thread_local! {static UI: RefCell<Option<Ui>>=const{RefCell::new(None)};}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

struct Control {
    hwnd: HWND,
    page: u16,
    rect: (i32, i32, i32, i32),
    right: bool,
    stretch: bool,
}
struct Ui {
    hwnd: HWND,
    controls: HashMap<u16, Control>,
    page: u16,
    next_label: u16,
    font: HFONT,
    title_font: HFONT,
    dpi: u32,
    tx: Sender<Action>,
    rx: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    profiles: Vec<String>,
    busy: bool,
    active: bool,
    telegram: bool,
    root: PathBuf,
    started: Instant,
    auto_exit: Option<u64>,
    icon: HICON,
    current_profile: Option<String>,
    update_tag: Option<String>,
}
impl Ui {
    unsafe fn add(
        &mut self,
        id: u16,
        page: u16,
        class: &str,
        text: &str,
        style: u32,
        rect: (i32, i32, i32, i32),
    ) {
        let cls = wide(class);
        let text = wide(text);
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            text.as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | style
                | if class == "EDIT" || class == "COMBOBOX" {
                    WS_BORDER
                } else {
                    0
                },
            0,
            0,
            0,
            0,
            self.hwnd,
            id as usize as _,
            GetModuleHandleW(null()),
            null(),
        );
        SendMessageW(hwnd, WM_SETFONT, self.font as usize, 0);
        if class == "EDIT" || class == "COMBOBOX" {
            SetPropW(hwnd, w!("OZ.Input"), 1usize as _);
            SetWindowTheme(hwnd, w!("DarkMode_Explorer"), null());
            theme::style_field(hwnd, class == "COMBOBOX", self.dpi);
        }
        if page == HOME && rect.0 >= 230 {
            SetPropW(hwnd, w!("OZ.Panel"), 1usize as _);
        }
        if rect.0 < 180 {
            SetPropW(hwnd, w!("OZ.Sidebar"), 1usize as _);
        }
        self.controls.insert(
            id,
            Control {
                hwnd,
                page,
                rect,
                right: page == SETTINGS && class == "STATIC" && rect.0 == 594,
                stretch: false,
            },
        );
    }
    unsafe fn label(&mut self, page: u16, text: &str, rect: (i32, i32, i32, i32)) {
        let id = self.next_label;
        self.next_label += 1;
        self.add(id, page, "STATIC", text, SS_LEFT, rect);
    }
    unsafe fn note(&mut self, page: u16, text: &str, rect: (i32, i32, i32, i32)) {
        self.label(page, text, rect);
        SetPropW(self.h(self.next_label - 1), w!("OZ.Muted"), 1usize as _);
    }
    unsafe fn button(&mut self, id: u16, page: u16, text: &str, rect: (i32, i32, i32, i32)) {
        self.add(
            id,
            page,
            "BUTTON",
            text,
            WS_TABSTOP | BS_OWNERDRAW as u32,
            rect,
        );
        if [HOME, DIAGNOSTICS, SETTINGS, ABOUT].contains(&id) {
            SetPropW(self.h(id), w!("OZ.Nav"), 1usize as _);
        }
        if [TOGGLE, SAVE].contains(&id) {
            SetPropW(self.h(id), w!("OZ.Primary"), 1usize as _);
        }
        // Глифы Segoe Fluent/MDL2: иконка слева от подписи.
        let glyph: u16 = match id {
            HOME => 0xE80F,
            DIAGNOSTICS => 0xE9D9,
            SETTINGS => 0xE713,
            ABOUT => 0xE946,
            TOGGLE => 0xE7E8,
            STOP => 0xE711,
            TELEGRAM => 0xE724,
            OPEN_TG => 0xE8A7,
            UPDATE_NOW => 0xE895,
            HOSTS => 0xE72C,
            ADMIN => 0xE72E,
            _ => 0,
        };
        if glyph != 0 {
            SetPropW(self.h(id), w!("OZ.Icon"), glyph as usize as _);
        }
        theme::style_button(self.h(id));
        theme::set_tone(
            self.h(id),
            match id {
                TOGGLE => theme::ButtonTone::Connect,
                STOP => theme::ButtonTone::Disconnect,
                TELEGRAM | OPEN_TG => theme::ButtonTone::Telegram,
                _ => theme::ButtonTone::Neutral,
            },
        );
    }
    unsafe fn check(&mut self, id: u16, text: &str, rect: (i32, i32, i32, i32)) {
        self.add(
            id,
            SETTINGS,
            "BUTTON",
            text,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            rect,
        );
        SetWindowTheme(self.h(id), w!(""), w!(""));
    }
    unsafe fn new(
        hwnd: HWND,
        root: PathBuf,
        bundle: PathBuf,
        offline: bool,
        auto_exit: Option<u64>,
    ) -> Self {
        let (tx, rx, cancel) = app::spawn(root.clone(), bundle.clone(), offline);
        let mut ui = Self {
            hwnd,
            controls: HashMap::new(),
            page: HOME,
            next_label: 1000,
            font: null_mut(),
            title_font: null_mut(),
            dpi: GetDpiForWindow(hwnd),
            tx,
            rx,
            cancel,
            profiles: vec![],
            busy: true,
            active: false,
            telegram: false,
            root,
            started: Instant::now(),
            auto_exit,
            icon: null_mut(),
            current_profile: None,
            update_tag: None,
        };
        ui.fonts();
        ui.label(0, "OwnZapret", (20, 30, 160, 34));
        ui.note(0, "Управление сетью", (22, 69, 154, 22));
        ui.button(HOME, 0, "Подключение", (12, 126, 156, 42));
        ui.button(DIAGNOSTICS, 0, "Диагностика", (12, 176, 156, 42));
        ui.button(SETTINGS, 0, "Настройки", (12, 226, 156, 42));
        ui.button(ABOUT, 0, "О программе", (12, 276, 156, 42));
        ui.button(
            ADMIN,
            0,
            if ownzapret::engine::is_admin() {
                "Администратор"
            } else {
                "От администратора"
            },
            (12, 600, 156, 38),
        );
        ui.button(EXIT, 0, "Выход", (12, 648, 156, 38));
        ui.add(
            PAGE_TITLE,
            0,
            "STATIC",
            "Подключение",
            SS_LEFT,
            (216, 32, 700, 40),
        );
        ui.add(
            PAGE_SUBTITLE,
            0,
            "STATIC",
            "Выберите стратегию для вашей сети",
            SS_LEFT,
            (216, 82, 740, 24),
        );
        SetPropW(ui.h(PAGE_SUBTITLE), w!("OZ.Muted"), 1usize as _);
        ui.add(
            ENGINE,
            HOME,
            "STATIC",
            "Обход выключен",
            SS_LEFT,
            (240, 148, 660, 34),
        );
        ui.note(
            HOME,
            if ownzapret::engine::is_admin() {
                "Не знаете, что выбрать? Подберите профиль в разделе «Диагностика»."
            } else {
                "Для включения нажмите «От администратора». Автоподбор есть в диагностике."
            },
            (240, 190, 650, 24),
        );
        ui.label(HOME, "Профиль", (240, 232, 650, 22));
        ui.add(
            PROFILE,
            HOME,
            "COMBOBOX",
            "",
            WS_TABSTOP
                | WS_VSCROLL
                | CBS_DROPDOWNLIST as u32
                | CBS_OWNERDRAWFIXED as u32
                | CBS_HASSTRINGS as u32,
            (240, 258, 688, 280),
        );
        ui.controls.get_mut(&PROFILE).unwrap().stretch = true;
        ui.button(TOGGLE, HOME, "Включить обход", (240, 314, 240, 46));
        ui.button(STOP, HOME, "Выключить", (496, 314, 160, 46));
        ui.label(HOME, "Telegram", (240, 430, 650, 30));
        ui.add(
            TG_STATE,
            HOME,
            "STATIC",
            "Включите прокси, затем нажмите «Открыть в Telegram».",
            SS_LEFT,
            (240, 467, 650, 24),
        );
        SetPropW(ui.h(TG_STATE), w!("OZ.Muted"), 1usize as _);
        ui.button(TELEGRAM, HOME, "Включить Telegram", (240, 507, 220, 40));
        ui.button(OPEN_TG, HOME, "Открыть в Telegram", (476, 507, 220, 40));
        ui.add(FLOWSEAL_BANNER, HOME, "STATIC", "", SS_LEFT, (240, 596, 500, 30));
        SetPropW(ui.h(FLOWSEAL_BANNER), w!("OZ.Accent"), 1usize as _);
        ui.button(UPDATE_NOW, HOME, "Обновить", (760, 590, 172, 38));
        ui.button(
            DIAGNOSE,
            DIAGNOSTICS,
            "Проверить доступ",
            (216, 132, 230, 42),
        );
        ui.button(BEST, DIAGNOSTICS, "Подобрать профиль", (458, 132, 230, 42));
        ui.button(FIX, DIAGNOSTICS, "Починить доступ", (700, 132, 230, 42));
        ui.note(
            DIAGNOSTICS,
            "Починка обновит списки и hosts, затем подберёт рабочий профиль.",
            (216, 193, 714, 24),
        );
        ui.label(DIAGNOSTICS, "Результаты и события", (216, 235, 714, 24));
        ui.add(
            OUTPUT,
            DIAGNOSTICS,
            "EDIT",
            "",
            WS_TABSTOP
                | WS_VSCROLL
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32
                | ES_READONLY as u32,
            (216, 269, 740, 350),
        );
        SendMessageW(ui.h(OUTPUT), EM_SETLIMITTEXT, 400_000, 0);
        ui.check(GAME, "Игровой режим", (216, 132, 350, 28));
        ui.check(
            AUTO,
            "Проверять обновления Flowseal при запуске",
            (216, 168, 372, 28),
        );
        ui.check(EXTENDED, "Расширенная диагностика", (216, 204, 350, 28));
        ui.check(WATCHDOG, "Следить за сбоем winws", (594, 132, 350, 28));
        ui.check(RESTART, "Перезапускать после сбоя", (594, 168, 350, 28));
        ui.label(SETTINGS, "Дополнительные домены", (216, 393, 350, 24));
        let edit_style = WS_TABSTOP
            | WS_VSCROLL
            | ES_MULTILINE as u32
            | ES_AUTOVSCROLL as u32
            | ES_WANTRETURN as u32;
        ui.add(
            DOMAINS,
            SETTINGS,
            "EDIT",
            "",
            edit_style,
            (216, 425, 362, 140),
        );
        ui.label(SETTINGS, "Цели: Имя | домен | порт", (594, 393, 350, 24));
        ui.add(
            TARGETS,
            SETTINGS,
            "EDIT",
            "",
            edit_style | WS_HSCROLL | ES_AUTOHSCROLL as u32,
            (594, 425, 362, 140),
        );
        ui.button(SAVE, SETTINGS, "Сохранить", (216, 583, 160, 38));
        ui.button(HOSTS, SETTINGS, "Обновить hosts", (388, 583, 168, 38));
        ui.button(DATA, SETTINGS, "Папка данных", (568, 583, 160, 38));
        ui.button(LOGS, SETTINGS, "Журналы", (740, 583, 160, 38));
        ui.add(ABOUT_TEXT,ABOUT,"STATIC",&format!("OwnZapret {}\r\n\r\nПрофили и движок обхода: Flowseal / zapret.\r\nTelegram-прокси: tg-ws-proxy.\r\n\r\nЗакрытие окна сворачивает приложение в трей.\r\nДля полного завершения нажмите «Выход».\r\n\r\nВаши списки и настройки сохраняются между обновлениями.\r\nЧужие процессы winws не завершаются.\r\n\r\nПапка данных:\r\n{}",env!("CARGO_PKG_VERSION"),ui.root.display()),SS_LEFT,(216,142,740,380));
        ui.add(
            STATUS,
            0,
            "STATIC",
            "Инициализация…",
            SS_LEFT,
            (216, 676, 580, 40),
        );
        SetPropW(ui.h(STATUS), w!("OZ.Muted"), 1usize as _);
        ui.button(CANCEL, 0, "Отменить", (824, 676, 132, 36));
        ui.fonts();
        let icon_path = wide(bundle.join("Assets/app.ico").to_string_lossy().as_ref());
        ui.icon = LoadImageW(
            null_mut(),
            icon_path.as_ptr(),
            IMAGE_ICON,
            32,
            32,
            LR_LOADFROMFILE,
        ) as HICON;
        if ui.icon.is_null() {
            ui.icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, ui.icon as isize);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, ui.icon as isize);
        ui.tray(NIM_ADD);
        ui.layout();
        ui.enabled();
        ui
    }
    unsafe fn fonts(&mut self) {
        let make = |height: i32, weight: i32| {
            CreateFontW(
                -height * self.dpi as i32 / 96,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                w!("Segoe UI"),
            )
        };
        let old = self.font;
        let old_title = self.title_font;
        self.font = make(14, 400);
        self.title_font = make(25, 600);
        for (id, c) in &self.controls {
            SendMessageW(
                c.hwnd,
                WM_SETFONT,
                if [1000, PAGE_TITLE, ENGINE].contains(id) {
                    self.title_font as usize
                } else {
                    self.font as usize
                },
                1,
            );
        }
        if !old.is_null() {
            DeleteObject(old);
        }
        if !old_title.is_null() {
            DeleteObject(old_title);
        }
        if !self.h(PROFILE).is_null() {
            theme::style_field(self.h(PROFILE), true, self.dpi);
        }
        theme::init_icon_font(self.dpi);
    }
    fn h(&self, id: u16) -> HWND {
        self.controls.get(&id).map(|c| c.hwnd).unwrap_or(null_mut())
    }
    unsafe fn set(&self, id: u16, s: &str) {
        SetWindowTextW(self.h(id), wide(s).as_ptr());
        InvalidateRect(self.h(id), null(), 1);
    }
    unsafe fn text(&self, id: u16) -> String {
        let h = self.h(id);
        let n = GetWindowTextLengthW(h).max(0) as usize;
        let mut b = vec![0u16; n + 1];
        let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
        String::from_utf16_lossy(&b[..n as usize])
    }
    unsafe fn checked(&self, id: u16) -> bool {
        SendMessageW(self.h(id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize
    }
    unsafe fn layout(&self) {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.hwnd, &mut r);
        let scale = self.dpi as f64 / 96.0;
        let width = (r.right as f64 / scale) as i32;
        let height = (r.bottom as f64 / scale) as i32;
        let extra = width - 984;
        let editor_height = (height - 584).clamp(80, 190);
        for (id, c) in &self.controls {
            let mut visible = c.page == 0 || c.page == self.page;
            if *id == CANCEL {
                visible = self.busy;
            }
            if *id == STOP {
                visible = visible
                    && self.active
                    && self.selected_profile() != self.current_profile.as_deref();
            }
            if [FLOWSEAL_BANNER, UPDATE_NOW].contains(id) {
                visible = visible && self.update_tag.is_some();
            }
            ShowWindow(c.hwnd, if visible { SW_SHOW } else { SW_HIDE });
            let (mut x, mut y, mut w, mut h) = c.rect;
            if c.right {
                x += extra / 2;
            }
            if c.stretch
                || [
                    PAGE_TITLE,
                    PAGE_SUBTITLE,
                    OUTPUT,
                    ABOUT_TEXT,
                    ENGINE,
                    TG_STATE,
                ]
                .contains(id)
            {
                w += extra;
            }
            if *id == OUTPUT {
                h = (height - y - 92).max(120);
            }
            if [ADMIN, EXIT].contains(id) {
                y = height - if *id == ADMIN { 116 } else { 68 };
            }
            if *id == STATUS {
                y = height - 62;
                w = width - x - if self.busy { 184 } else { 28 };
            }
            if *id == CANCEL {
                x = width - 160;
                y = height - 62;
            }
            if *id == DOMAINS {
                w += extra / 2;
                h = editor_height;
            }
            if *id == TARGETS {
                x += extra / 2;
                w += extra / 2;
                h = editor_height;
            }
            if [SAVE, HOSTS, DATA, LOGS].contains(id) {
                y = 425 + editor_height + 16;
            }
            if [HOME, DIAGNOSTICS, SETTINGS, ABOUT].contains(id) {
                SetPropW(c.hwnd, w!("OZ.Selected"), (*id == self.page) as usize as _);
            }
            MoveWindow(
                c.hwnd,
                (x as f64 * scale) as i32,
                (y as f64 * scale) as i32,
                (w as f64 * scale) as i32,
                (h as f64 * scale) as i32,
                0,
            );
            InvalidateRect(c.hwnd, null(), 1);
        }
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn selected_profile(&self) -> Option<&str> {
        let i = SendMessageW(self.h(PROFILE), CB_GETCURSEL, 0, 0);
        self.profiles.get(i as usize).map(String::as_str)
    }
    unsafe fn sync_actions(&self) {
        let same = self.selected_profile() == self.current_profile.as_deref();
        theme::set_tone(
            self.h(TOGGLE),
            if self.active && same {
                theme::ButtonTone::Disconnect
            } else {
                theme::ButtonTone::Connect
            },
        );
        self.set(
            TOGGLE,
            if !self.active {
                "Включить обход"
            } else if same {
                "Выключить обход"
            } else {
                "Сменить профиль"
            },
        );
        self.layout();
    }
    unsafe fn paint(&self) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(self.hwnd, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.hwnd, &mut r);
        // Двойная буферизация: вся подложка рисуется в оффскрин-DC, без мерцания.
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, r.right, r.bottom);
        let old = SelectObject(mem, bmp);
        theme::fill(mem, &r, theme::BACKGROUND);
        let s = self.dpi as f64 / 96.0;
        let side = RECT {
            left: 0,
            top: 0,
            right: (180.0 * s) as i32,
            bottom: r.bottom,
        };
        theme::fill(mem, &side, theme::SIDEBAR);
        if self.page == HOME {
            for (top, bottom) in [(128, 382), (408, 571)] {
                let panel = RECT {
                    left: (216.0 * s) as i32,
                    top: (top as f64 * s) as i32,
                    right: r.right - (28.0 * s) as i32,
                    bottom: (bottom as f64 * s) as i32,
                };
                theme::panel(mem, &panel, self.dpi);
            }
        }
        let line = RECT {
            left: (216.0 * s) as i32,
            top: r.bottom - (82.0 * s) as i32,
            right: r.right - (28.0 * s) as i32,
            bottom: r.bottom - (82.0 * s) as i32 + 1,
        };
        theme::fill(mem, &line, theme::BORDER);
        // Индикатор состояния: цветная точка слева от статусной строки.
        if let Some(c) = self.controls.get(&STATUS) {
            let mut cr: RECT = std::mem::zeroed();
            GetWindowRect(c.hwnd, &mut cr);
            let mut p = POINT {
                x: cr.left - (14.0 * s) as i32,
                y: (cr.top + cr.bottom) / 2,
            };
            ScreenToClient(self.hwnd, &mut p);
            let color = if !GetPropW(c.hwnd, w!("OZ.Error")).is_null() {
                theme::ERROR
            } else {
                theme::SUCCESS
            };
            let brush = CreateSolidBrush(color);
            let ob = SelectObject(mem, brush);
            Ellipse(mem, p.x - 4, p.y - 4, p.x + 5, p.y + 5);
            SelectObject(mem, ob);
            DeleteObject(brush);
        }
        BitBlt(hdc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        DeleteObject(bmp);
        EndPaint(self.hwnd, &ps);
    }
    unsafe fn enabled(&self) {
        for id in [
            TOGGLE, STOP, TELEGRAM, OPEN_TG, DIAGNOSE, BEST, FIX, SAVE, HOSTS,
            PROFILE, GAME, AUTO, EXTENDED, WATCHDOG, RESTART, DOMAINS, TARGETS, ADMIN,
            UPDATE_NOW,
        ] {
            EnableWindow(self.h(id), (!self.busy) as i32);
        }
        EnableWindow(self.h(STOP), (!self.busy && self.active) as i32);
        EnableWindow(self.h(OPEN_TG), (!self.busy && self.telegram) as i32);
        EnableWindow(self.h(CANCEL), self.busy as i32);
    }
    unsafe fn append(&self, text: &str) {
        let h = self.h(OUTPUT);
        if GetWindowTextLengthW(h) > 300_000 {
            SetWindowTextW(h, w!("Предыдущие события доступны в журнале.\r\n"));
        }
        SendMessageW(h, EM_SETSEL, usize::MAX, -1);
        SendMessageW(
            h,
            EM_REPLACESEL,
            0,
            wide(&format!("{text}\r\n")).as_ptr() as isize,
        );
        SendMessageW(h, EM_SCROLLCARET, 0, 0);
    }
    unsafe fn poll(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Log(text) => self.append(&text),
                Event::Status(text) => {
                    SetPropW(
                        self.h(STATUS),
                        w!("OZ.Error"),
                        text.starts_with("Ошибка:") as usize as _,
                    );
                    self.set(STATUS, &text);
                }
                Event::Busy(b) => {
                    self.busy = b;
                    self.enabled();
                    self.layout();
                }
                Event::UpdateAvailable(tag) => {
                    if let Some(t) = &tag {
                        self.set(
                            FLOWSEAL_BANNER,
                            &format!("Доступно обновление Flowseal {t}"),
                        );
                    }
                    self.update_tag = tag;
                    self.layout();
                }
                Event::Ready {
                    profiles,
                    config,
                    domains,
                } => {
                    self.profiles = profiles;
                    SendMessageW(self.h(PROFILE), CB_RESETCONTENT, 0, 0);
                    for name in &self.profiles {
                        SendMessageW(
                            self.h(PROFILE),
                            CB_ADDSTRING,
                            0,
                            wide(name.trim_end_matches(".bat")).as_ptr() as isize,
                        );
                    }
                    let selected = config["SelectedProfile"].as_str().unwrap_or("general.bat");
                    let index = self
                        .profiles
                        .iter()
                        .position(|p| p == selected)
                        .unwrap_or(0);
                    SendMessageW(self.h(PROFILE), CB_SETCURSEL, index, 0);
                    for (id, key) in [
                        (GAME, "GameModeEnabled"),
                        (AUTO, "FlowsealAutoUpdateCheck"),
                        (EXTENDED, "UseExtendedTestTargets"),
                        (WATCHDOG, "WinwsWatchdogEnabled"),
                        (RESTART, "WinwsAutoRestart"),
                    ] {
                        SendMessageW(
                            self.h(id),
                            BM_SETCHECK,
                            if config[key] == true {
                                BST_CHECKED as usize
                            } else {
                                BST_UNCHECKED as usize
                            },
                            0,
                        );
                    }
                        self.set(DOMAINS, &domains);
                    let text = config["PingTargets"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| {
                            format!(
                                "{} | {} | {}",
                                v["Name"].as_str().unwrap_or_default(),
                                v["Host"].as_str().unwrap_or_default(),
                                v["Port"].as_u64().unwrap_or(443)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\r\n");
                    self.set(TARGETS, &text);
                }
                Event::State {
                    active,
                    telegram,
                    profile,
                } => {
                    self.active = active;
                    self.telegram = telegram;
                    self.current_profile = profile.clone();
                    SetPropW(self.h(ENGINE), w!("OZ.Success"), active as usize as _);
                    SetPropW(self.h(TG_STATE), w!("OZ.Success"), telegram as usize as _);
                    theme::set_tone(
                        self.h(TELEGRAM),
                        if telegram {
                            theme::ButtonTone::Disconnect
                        } else {
                            theme::ButtonTone::Telegram
                        },
                    );
                    self.set(
                        ENGINE,
                        if active {
                            "Обход включён"
                        } else {
                            "Обход выключен"
                        },
                    );
                    self.set(
                        TG_STATE,
                        if telegram {
                            "Прокси включён. Теперь нажмите «Открыть в Telegram»."
                        } else {
                            "Включите прокси, затем нажмите «Открыть в Telegram»."
                        },
                    );
                    self.set(
                        TELEGRAM,
                        if telegram {
                            "Выключить Telegram"
                        } else {
                            "Включить Telegram"
                        },
                    );
                    if let Some(name) = profile
                        && let Some(i) = self.profiles.iter().position(|p| p == &name)
                    {
                        SendMessageW(self.h(PROFILE), CB_SETCURSEL, i, 0);
                    }
                    self.enabled();
                    self.sync_actions();
                    self.tray(NIM_MODIFY);
                }
            }
        }
        if self
            .auto_exit
            .is_some_and(|ms| self.started.elapsed().as_millis() >= ms as u128)
        {
            self.exit();
        }
    }
    unsafe fn command(&mut self, id: u16) {
        if [HOME, DIAGNOSTICS, SETTINGS, ABOUT].contains(&id) {
            self.page = id;
            let (title, subtitle) = match id {
                HOME => ("Подключение", "Выберите стратегию для вашей сети"),
                DIAGNOSTICS => (
                    "Диагностика",
                    "Проверка доступности, подбор профиля и восстановление",
                ),
                SETTINGS => (
                    "Настройки",
                    "Поведение приложения, ваши домены и цели проверки",
                ),
                _ => ("О программе", "Информация о приложении и ваших данных"),
            };
            self.set(PAGE_TITLE, title);
            self.set(PAGE_SUBTITLE, subtitle);
            self.layout();
            return;
        }
        if id == CANCEL {
            self.cancel.store(true, Ordering::Relaxed);
            self.set(STATUS, "Отмена… Дождитесь завершения текущего запроса.");
            return;
        }
        if id == EXIT {
            self.exit();
            return;
        }
        if id == DATA || id == LOGS {
            if let Err(e) = app::shell(
                if id == DATA {
                    self.root.clone()
                } else {
                    self.root.join("logs")
                }
                .to_string_lossy()
                .as_ref(),
            ) {
                self.set(STATUS, &e.to_string());
            }
            return;
        }
        if self.busy {
            return;
        }
        if id == ADMIN {
            if ownzapret::engine::is_admin() {
                self.set(STATUS, "Приложение уже запущено от администратора");
                return;
            }
            let exe = match std::env::current_exe() {
                Ok(p) => p,
                Err(e) => {
                    self.set(STATUS, &e.to_string());
                    return;
                }
            };
            // Release the mutex only at actual process shutdown. Elevated child waits briefly for it.
            let args = wide(&format!("--elevated --root \"{}\"", self.root.display()));
            let result = ShellExecuteW(
                self.hwnd,
                w!("runas"),
                wide(exe.to_string_lossy().as_ref()).as_ptr(),
                args.as_ptr(),
                null(),
                SW_SHOWNORMAL,
            );
            if result as isize > 32 {
                self.exit();
            } else {
                self.set(STATUS, "Перезапуск отменён или не удался");
            }
            return;
        }
        let action = match id {
            TOGGLE => {
                let i = SendMessageW(self.h(PROFILE), CB_GETCURSEL, 0, 0);
                let Some(name) = self.profiles.get(i as usize) else {
                    self.set(STATUS, "Сначала выберите профиль");
                    return;
                };
                Action::Toggle(name.clone())
            }
            STOP => Action::Stop,
            TELEGRAM => Action::Telegram,
            OPEN_TG => Action::OpenTelegram,
            DIAGNOSE => Action::Diagnose,
            BEST => Action::Best,
            FIX => Action::Fix,
            UPDATE_NOW => Action::Update,
            HOSTS => Action::Hosts,
            SAVE => Action::Save {
                domains: self.text(DOMAINS),
                targets: self.text(TARGETS),
                game: self.checked(GAME),
                auto: self.checked(AUTO),
                extended: self.checked(EXTENDED),
                watchdog: self.checked(WATCHDOG),
                restart: self.checked(RESTART),
            },
            _ => return,
        };
        self.busy = true;
        self.enabled();
        self.layout();
        self.set(STATUS, "Выполняется…");
        if self.tx.send(action).is_err() {
            self.set(
                STATUS,
                "Рабочий поток завершился. Перезапустите приложение.",
            );
        }
    }
    unsafe fn show(&self) {
        ShowWindow(self.hwnd, SW_RESTORE);
        AnimateWindow(self.hwnd, 220, AW_BLEND);
        SetForegroundWindow(self.hwnd);
    }
    unsafe fn exit(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Action::Quit);
        DestroyWindow(self.hwnd);
    }
    unsafe fn tray(&self, operation: u32) {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of_val(&data) as u32;
        data.hWnd = self.hwnd;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = TRAY_MESSAGE;
        data.hIcon = self.icon;
        let text = wide(&format!(
            "OwnZapret · {}",
            if self.active {
                "обход включён"
            } else {
                "обход выключен"
            }
        ));
        let n = text.len().min(data.szTip.len() - 1);
        data.szTip[..n].copy_from_slice(&text[..n]);
        Shell_NotifyIconW(operation, &data);
    }
}
impl Drop for Ui {
    fn drop(&mut self) {
        unsafe {
            self.tray(NIM_DELETE);
            DeleteObject(self.font);
            DeleteObject(self.title_font);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Color/draw callbacks can be synchronous during layout. Keep them independent
    // of the RefCell holding UI state so native controls always paint correctly.
    if [
        WM_CTLCOLORSTATIC,
        WM_CTLCOLOREDIT,
        WM_CTLCOLORLISTBOX,
        WM_CTLCOLORBTN,
    ]
    .contains(&msg)
    {
        return theme::colors(lp as HWND, wp as HDC);
    }
    if msg == WM_DRAWITEM
        && lp != 0
        && (theme::draw_button(&*(lp as *const DRAWITEMSTRUCT))
            || theme::draw_combo(&*(lp as *const DRAWITEMSTRUCT)))
    {
        return 1;
    }
    if msg == WM_MEASUREITEM && lp != 0 {
        let item = &mut *(lp as *mut MEASUREITEMSTRUCT);
        if item.CtlType == ODT_COMBOBOX {
            item.itemHeight = 26 * GetDpiForWindow(hwnd).max(96) / 96;
            return 1;
        }
    }
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_GETMINMAXINFO {
        let info = &mut *(lp as *mut MINMAXINFO);
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        info.ptMinTrackSize = POINT {
            x: 960 * dpi / 96,
            y: 700 * dpi / 96,
        };
        return 0;
    }
    let result = UI.with(|slot| {
        let Ok(mut state) = slot.try_borrow_mut() else {
            return None;
        };
        let ui = state.as_mut()?;
        match msg {
            WM_COMMAND => {
                if (wp & 0xffff) as u16 == PROFILE && wp >> 16 == CBN_SELCHANGE as usize {
                    ui.sync_actions();
                    return Some(0);
                }
                if (wp >> 16) == BN_CLICKED as usize {
                    ui.command((wp & 0xffff) as u16);
                }
                Some(0)
            }
            WM_TIMER => {
                ui.poll();
                Some(0)
            }
            WM_PAINT => {
                ui.paint();
                Some(0)
            }
            WM_SIZE => {
                if wp == SIZE_MINIMIZED as usize {
                    ShowWindow(hwnd, SW_HIDE);
                } else {
                    ui.layout();
                }
                Some(0)
            }
            WM_CLOSE => {
                ShowWindow(hwnd, SW_HIDE);
                Some(0)
            }
            SHOW_MESSAGE => {
                ui.show();
                Some(0)
            }
            WM_DPICHANGED => {
                ui.dpi = (wp & 0xffff) as u32;
                ui.fonts();
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ui.layout();
                Some(0)
            }
            TRAY_MESSAGE => {
                match lp as u32 {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => ui.show(),
                    WM_RBUTTONUP => {
                        let menu = CreatePopupMenu();
                        AppendMenuW(menu, MF_STRING, 1, w!("Открыть OwnZapret"));
                        AppendMenuW(menu, MF_STRING, 2, w!("Выход"));
                        let mut p: POINT = std::mem::zeroed();
                        GetCursorPos(&mut p);
                        SetForegroundWindow(hwnd);
                        let id = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            p.x,
                            p.y,
                            0,
                            hwnd,
                            null(),
                        );
                        DestroyMenu(menu);
                        if id == 1 {
                            ui.show();
                        } else if id == 2 {
                            ui.exit();
                        }
                    }
                    _ => {}
                }
                Some(0)
            }
            _ => None,
        }
    });
    result.unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
}

pub fn run(root: PathBuf, bundle: PathBuf, offline: bool, auto_exit: Option<u64>) -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Same cross-version mutex as the C# application: never run both against one config.
        let name = if root
            .to_string_lossy()
            .eq_ignore_ascii_case(&app::data_root().to_string_lossy())
        {
            "Global\\OwnZapret_SingleInstance_v1".into()
        } else {
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            root.to_string_lossy().to_lowercase().hash(&mut hash);
            format!("Local\\OwnZapret_Rust_{:x}", hash.finish())
        };
        let mut mutex = null_mut();
        for _ in 0..30 {
            mutex = CreateMutexW(null(), 1, wide(&name).as_ptr());
            if mutex.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            if GetLastError() != ERROR_ALREADY_EXISTS {
                break;
            }
            CloseHandle(mutex);
            mutex = null_mut();
            if !std::env::args().any(|a| a == "--elevated") {
                let hwnd = FindWindowW(w!("OwnZapretRustWindow"), null());
                if !hwnd.is_null() {
                    PostMessageW(hwnd, SHOW_MESSAGE, 0, 0);
                } else {
                    MessageBoxW(
                        null_mut(),
                        w!("OwnZapret уже запущен. Проверьте значок в трее."),
                        w!("OwnZapret"),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if mutex.is_null() {
            return Err("Не удалось дождаться завершения предыдущего экземпляра".into());
        }
        let instance = GetModuleHandleW(null());
        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&controls);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(theme::BACKGROUND),
            lpszClassName: w!("OwnZapretRustWindow"),
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            CloseHandle(mutex);
            return Err(std::io::Error::last_os_error().into());
        }
        let dpi = GetDpiForSystem().max(96) as i32;
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("OwnZapretRustWindow"),
            w!("OwnZapret"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1020 * dpi / 96,
            (760 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) - 60 * dpi / 96),
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            CloseHandle(mutex);
            return Err(std::io::Error::last_os_error().into());
        }
        let dark = 1i32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            windows_sys::Win32::Graphics::Dwm::DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const _ as _,
            std::mem::size_of_val(&dark) as u32,
        );
        let ui = Ui::new(hwnd, root, bundle, offline, auto_exit);
        UI.with(|s| *s.borrow_mut() = Some(ui));
        SetTimer(hwnd, 1, 150, None);
        ShowWindow(hwnd, SW_SHOW);
        AnimateWindow(hwnd, 220, AW_BLEND);
        UpdateWindow(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result <= 0 {
                break;
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        UI.with(|s| s.borrow_mut().take());
        CloseHandle(mutex);
        Ok(())
    }
}
