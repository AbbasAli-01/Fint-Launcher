//! Native Win32 UI: one frameless window, a native edit field, and an
//! owner-drawn list box. No WebView, no GUI framework, no background threads.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
    RECT, SYSTEMTIME, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse,
    EndPaint, FillRect, FrameRect, GetDC, GetMonitorInfoW, GetStockObject, InvalidateRect, LineTo,
    MonitorFromPoint, MonitorFromWindow, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, UpdateWindow, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HBRUSH, HDC, HFONT, HGDIOBJ, HPEN,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, NONANTIALIASED_QUALITY,
    NULL_BRUSH, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_SETLIMITTEXT, EM_SETMARGINS, MEASUREITEMSTRUCT, ODS_SELECTED,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, SetFocus, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F1, VK_F5, VK_Q, VK_R, VK_RETURN, VK_S, VK_SHIFT, VK_SPACE,
    VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx, FindWindowW,
    GetClientRect, GetCursorPos, GetDlgItem, GetMessageW, GetWindowTextLengthW, GetWindowTextW,
    KillTimer, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, CREATESTRUCTW, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW,
    CW_USEDEFAULT, DI_NORMAL, EN_CHANGE, ES_AUTOHSCROLL, HTCAPTION, HTCLIENT, IDC_ARROW,
    IDI_APPLICATION, IDYES, LBN_DBLCLK, LBN_SELCHANGE, LBS_HASSTRINGS, LBS_NOINTEGRALHEIGHT,
    LBS_NOTIFY, LBS_OWNERDRAWFIXED, LB_ADDSTRING, LB_GETCURSEL, LB_GETTOPINDEX, LB_RESETCONTENT,
    LB_SETCURSEL, LB_SETITEMHEIGHT, LB_SETTOPINDEX, MB_ICONERROR, MB_ICONQUESTION, MB_OK, MB_YESNO,
    MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_SHOW, SW_SHOWNORMAL, WA_INACTIVE,
    WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_DESTROY,
    WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_GETFONT, WM_HOTKEY, WM_KEYDOWN, WM_MEASUREITEM,
    WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_SETFOCUS, WM_SETFONT, WM_TIMER, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

use crate::{apps, font, search, startup};

static STATE: AtomicPtr<App> = AtomicPtr::new(null_mut());
static IN_HANDLER: AtomicBool = AtomicBool::new(false);
// Painting must still get the right colours when a message re-enters while a
// handler is active, so these two values do not go through the handler guard.
static BG_BRUSH: AtomicUsize = AtomicUsize::new(0);
static CURRENT_DPI: AtomicU32 = AtomicU32::new(96);

const HOTKEY_ALT_ID: i32 = 1;
const HOTKEY_CTRL_ALT_ID: i32 = 2;
const SHOW_EXISTING: u32 = 0x8001;
const SHOW_WINDOW: u32 = 0x8002;
const REFRESH_RESULTS: u32 = 0x8003;
const TIMER_CLOCK: usize = 1;
const EDIT_ID: usize = 100;
const LIST_ID: usize = 101;
const WINDOW_W: i32 = 700;
const WINDOW_H: i32 = 486;
const ITEM_H: i32 = 48;
const VISIBLE_ROWS: usize = 7;
const MAX_RESULTS: usize = 50;
const MAX_QUERY: usize = 256;
const MAX_RECENT: usize = 16;
const CACHE_TTL_SECS: u64 = 120;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

const fn color(hex: u32) -> COLORREF {
    ((hex & 0xFF) << 16) | (hex & 0x00FF00) | ((hex >> 16) & 0xFF)
}

const BASE: COLORREF = color(0x181825);
const SURFACE0: COLORREF = color(0x313244);
const SURFACE2: COLORREF = color(0x585B70);
const OVERLAY0: COLORREF = color(0x6C7086);
const OVERLAY2: COLORREF = color(0x9399B2);
const SUBTEXT0: COLORREF = color(0xA6ADC8);
const SUBTEXT1: COLORREF = color(0xBAC2DE);
const TEXT: COLORREF = color(0xCDD6F4);
const MAUVE: COLORREF = color(0xCBA6F7);

struct Fonts {
    search: HFONT,
    title: HFONT,
    subtitle: HFONT,
    hotkey: HFONT,
    clock: HFONT,
    date: HFONT,
    footer: HFONT,
    empty: HFONT,
}

impl Fonts {
    fn null() -> Self {
        Self {
            search: null_mut(),
            title: null_mut(),
            subtitle: null_mut(),
            hotkey: null_mut(),
            clock: null_mut(),
            date: null_mut(),
            footer: null_mut(),
            empty: null_mut(),
        }
    }

    fn new(dpi: u32, family: &str) -> Self {
        Self {
            search: make_font(170, FW_NORMAL, dpi, family),
            title: make_font(140, FW_NORMAL, dpi, family),
            subtitle: make_font(115, FW_NORMAL, dpi, family),
            hotkey: make_font(100, FW_NORMAL, dpi, family),
            clock: make_font(150, FW_NORMAL, dpi, family),
            date: make_font(110, FW_NORMAL, dpi, family),
            footer: make_font(115, FW_NORMAL, dpi, family),
            empty: make_font(140, FW_NORMAL, dpi, family),
        }
    }

    fn destroy(&mut self) {
        for font in [
            self.search,
            self.title,
            self.subtitle,
            self.hotkey,
            self.clock,
            self.date,
            self.footer,
            self.empty,
        ] {
            if !font.is_null() {
                unsafe {
                    DeleteObject(font as HGDIOBJ);
                }
            }
        }
        *self = Self::null();
    }
}

fn make_font(point_tenths: i32, weight: u32, dpi: u32, family: &str) -> HFONT {
    let face = crate::wide(family);
    let height = -((point_tenths * dpi as i32 + 360) / 720);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            NONANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

fn hotkey_status(alt: bool, ctrl_alt: bool) -> &'static str {
    match (alt, ctrl_alt) {
        (true, true) => "Alt+Space / Ctrl+Alt+Space open",
        (true, false) => "Alt+Space opens | Ctrl+Alt+Space unavailable",
        (false, true) => "Ctrl+Alt+Space opens | Alt+Space unavailable",
        (false, false) => "Hotkeys unavailable - close with Alt+F4",
    }
}

fn footer_hint(empty_query: bool, has_recent: bool) -> &'static str {
    match (empty_query, has_recent) {
        (true, true) => "RECENT FIRST   UP/DN move   ENTER launch   ESC hide   F1 status",
        (true, false) => "UP/DN move   ENTER launch   ESC hide   F1 status",
        (false, _) => "UP/DN move   ENTER launch   ESC clear   F1 status",
    }
}

fn shell_failed(result: isize) -> bool {
    result <= 32
}

/// Milliseconds until the next minute boundary on the device's local clock.
fn clock_delay_ms(now: &SYSTEMTIME) -> u32 {
    let elapsed = now.wSecond as u32 * 1_000 + now.wMilliseconds as u32;
    let delay = 60_000u32.saturating_sub(elapsed);
    if delay == 0 {
        60_000
    } else {
        delay
    }
}

unsafe fn schedule_clock(hwnd: HWND) {
    let mut now = SYSTEMTIME::default();
    GetLocalTime(&mut now);
    SetTimer(hwnd, TIMER_CLOCK, clock_delay_ms(&now), None);
}

fn px(dpi: u32, value: i32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

struct App {
    hwnd: HWND,
    edit: HWND,
    list: HWND,
    dpi: u32,
    fonts: Fonts,
    bg_brush: HBRUSH,
    selection_brush: HBRUSH,
    accent_brush: HBRUSH,
    border_brush: HBRUSH,
    separator_brush: HBRUSH,
    badge_brush: HBRUSH,
    icon_pen: HPEN,
    apps: Vec<apps::AppEntry>,
    results: Vec<usize>,
    recent: Vec<String>,
    font_family: String,
    font_note: String,
    font_handles: Option<HANDLE>,
    selected: usize,
    scanned_at: Option<Instant>,
    visible: bool,
    alt_hotkey: bool,
    ctrl_alt_hotkey: bool,
    shutdown_done: bool,
}

impl App {
    fn new() -> Self {
        let choice = font::load();
        let app = unsafe {
            Self {
                hwnd: null_mut(),
                edit: null_mut(),
                list: null_mut(),
                dpi: 96,
                fonts: Fonts::null(),
                bg_brush: CreateSolidBrush(BASE),
                selection_brush: CreateSolidBrush(SURFACE0),
                accent_brush: CreateSolidBrush(MAUVE),
                border_brush: CreateSolidBrush(SURFACE0),
                separator_brush: CreateSolidBrush(SURFACE2),
                badge_brush: CreateSolidBrush(color(0x45475A)),
                icon_pen: CreatePen(PS_SOLID, 2, OVERLAY2),
                apps: Vec::new(),
                results: Vec::new(),
                recent: Vec::new(),
                font_family: choice.family,
                font_note: choice.note,
                font_handles: choice.handles,
                selected: 0,
                scanned_at: None,
                visible: false,
                alt_hotkey: false,
                ctrl_alt_hotkey: false,
                shutdown_done: false,
            }
        };
        BG_BRUSH.store(app.bg_brush as usize, Ordering::Release);
        app
    }

    fn init_ui(&mut self, hwnd: HWND, instance: HINSTANCE) -> Result<(), String> {
        self.hwnd = hwnd;
        unsafe {
            self.set_dpi(GetDpiForWindow(hwnd));

            let edit = CreateWindowExW(
                0,
                crate::wide("EDIT").as_ptr(),
                crate::wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                0,
                0,
                hwnd,
                EDIT_ID as isize as *mut c_void,
                instance,
                null(),
            );
            if edit.is_null() {
                return Err("Could not create the search field.".to_string());
            }
            self.edit = edit;

            let list = CreateWindowExW(
                0,
                crate::wide("LISTBOX").as_ptr(),
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | (LBS_OWNERDRAWFIXED | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_HASSTRINGS)
                        as u32,
                0,
                0,
                0,
                0,
                hwnd,
                LIST_ID as isize as *mut c_void,
                instance,
                null(),
            );
            if list.is_null() {
                return Err("Could not create the results list.".to_string());
            }
            self.list = list;

            SendMessageW(edit, WM_SETFONT, self.fonts.search as usize, 1);
            SendMessageW(edit, EM_SETLIMITTEXT, MAX_QUERY, 0);
            SendMessageW(edit, EM_SETMARGINS, 3, 0x0002_0002);
            SendMessageW(list, WM_SETFONT, self.fonts.subtitle as usize, 1);

            SetWindowSubclass(edit, Some(edit_subclass), 1, 0);
            SetWindowSubclass(list, Some(list_subclass), 2, 0);

            self.relayout();
        }
        Ok(())
    }

    fn set_dpi(&mut self, dpi: u32) {
        let dpi = if dpi == 0 { 96 } else { dpi };
        if dpi == self.dpi && !self.fonts.search.is_null() {
            return;
        }
        self.dpi = dpi;
        CURRENT_DPI.store(dpi, Ordering::Release);
        self.fonts.destroy();
        self.fonts = Fonts::new(dpi, &self.font_family);
        unsafe {
            if !self.icon_pen.is_null() {
                DeleteObject(self.icon_pen as HGDIOBJ);
            }
            self.icon_pen = CreatePen(PS_SOLID, px(dpi, 2), OVERLAY2);
            if !self.edit.is_null() {
                SendMessageW(self.edit, WM_SETFONT, self.fonts.search as usize, 1);
            }
            if !self.list.is_null() {
                SendMessageW(self.list, WM_SETFONT, self.fonts.subtitle as usize, 1);
                SendMessageW(self.list, LB_SETITEMHEIGHT, 0, px(dpi, ITEM_H) as isize);
            }
        }
        self.relayout();
    }

    fn relayout(&self) {
        if self.hwnd.is_null() {
            return;
        }
        let dpi = self.dpi;
        unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                0,
                0,
                px(dpi, WINDOW_W),
                px(dpi, WINDOW_H),
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if !self.edit.is_null() {
                SetWindowPos(
                    self.edit,
                    null_mut(),
                    px(dpi, 52),
                    px(dpi, 27),
                    px(dpi, 520),
                    px(dpi, 30),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if !self.list.is_null() {
                SetWindowPos(
                    self.list,
                    null_mut(),
                    px(dpi, 10),
                    px(dpi, 84),
                    px(dpi, 680),
                    px(dpi, 336),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                SendMessageW(self.list, LB_SETITEMHEIGHT, 0, px(dpi, ITEM_H) as isize);
            }
        }
    }

    fn center(&self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            let mut point = POINT::default();
            // At sign-in the cursor position can be unavailable. Fall back to
            // the primary monitor instead of leaving the window at its default
            // position, which can cover a top taskbar/bar.
            let monitor = if GetCursorPos(&mut point) != 0 {
                MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST)
            } else {
                null_mut()
            };
            let monitor = if monitor.is_null() {
                MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTOPRIMARY)
            } else {
                monitor
            };
            if monitor.is_null() {
                return;
            }
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            let width = px(self.dpi, WINDOW_W);
            let height = px(self.dpi, WINDOW_H);
            let x = info.rcWork.left + (info.rcWork.right - info.rcWork.left - width) / 2;
            let y = info.rcWork.top + (info.rcWork.bottom - info.rcWork.top - height) / 2;
            SetWindowPos(
                self.hwnd,
                null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn query(&self) -> String {
        if self.edit.is_null() {
            return String::new();
        }
        unsafe {
            let length = GetWindowTextLengthW(self.edit).clamp(0, MAX_QUERY as i32) as usize;
            let mut buffer = vec![0u16; length + 1];
            let copied = GetWindowTextW(self.edit, buffer.as_mut_ptr(), buffer.len() as i32);
            let copied = copied.clamp(0, length as i32) as usize;
            String::from_utf16_lossy(&buffer[..copied])
        }
    }

    fn refresh_apps(&mut self) {
        apps::destroy_icons(&mut self.apps);
        self.apps = apps::scan();
        self.scanned_at = Some(Instant::now());
        self.update_results();
    }

    fn update_results(&mut self) {
        if self.list.is_null() {
            return;
        }
        let query = self.query();
        let ranked = {
            let names: Vec<&str> = self.apps.iter().map(|app| app.name.as_str()).collect();
            search::rank(&names, &query, &self.recent, MAX_RESULTS)
        };
        self.results = ranked;
        self.selected = 0;

        unsafe {
            SendMessageW(self.list, LB_RESETCONTENT, 0, 0);
            for &index in &self.results {
                let name = crate::wide(&self.apps[index].name);
                SendMessageW(self.list, LB_ADDSTRING, 0, name.as_ptr() as isize);
            }
            if self.results.is_empty() {
                ShowWindow(self.list, SW_HIDE);
            } else {
                ShowWindow(self.list, SW_SHOW);
                PostMessageW(self.list, LB_SETCURSEL, 0, 0);
                PostMessageW(self.list, LB_SETTOPINDEX, 0, 0);
            }
            if !self.hwnd.is_null() {
                InvalidateRect(self.hwnd, null(), 0);
            }
            InvalidateRect(self.list, null(), 0);
        }
        if self.visible && !self.edit.is_null() {
            unsafe {
                SetFocus(self.edit);
            }
        }
    }

    fn set_selected(&mut self, delta: isize) {
        if self.results.is_empty() || self.list.is_null() {
            return;
        }
        let length = self.results.len() as isize;
        let next = (self.selected as isize + delta).rem_euclid(length) as usize;
        self.selected = next;
        unsafe {
            // Post the setters: their redraw must happen after with_app has
            // released the handler guard, not re-entrantly inside it.
            PostMessageW(self.list, LB_SETCURSEL, next, 0);
            let top = SendMessageW(self.list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
            if next < top {
                PostMessageW(self.list, LB_SETTOPINDEX, next, 0);
            } else if next >= top + VISIBLE_ROWS {
                PostMessageW(self.list, LB_SETTOPINDEX, next + 1 - VISIBLE_ROWS, 0);
            }
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn select_index(&mut self, index: usize) {
        if index < self.results.len() {
            self.selected = index;
            if !self.hwnd.is_null() {
                unsafe {
                    InvalidateRect(self.hwnd, null(), 0);
                }
            }
        }
    }

    fn launch(&mut self, index: Option<usize>) {
        let index = index.unwrap_or(self.selected);
        let Some(&app_index) = self.results.get(index) else {
            return;
        };
        let (target, key, name) = {
            let app = &self.apps[app_index];
            (app.target.clone(), app.key.clone(), app.name.clone())
        };
        let _com = startup::ComGuard::init();
        let result = unsafe {
            let operation = crate::wide("open");
            let target = crate::wide(&target);
            ShellExecuteW(
                self.hwnd,
                operation.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
        };
        if shell_failed(result) {
            self.message(&format!(
                "Could not launch \"{name}\". Windows reported error {result}."
            ));
            return;
        }
        self.recent.retain(|recent| recent != &key);
        self.recent.insert(0, key);
        self.recent.truncate(MAX_RECENT);
        self.hide();
    }

    fn hide(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        self.visible = false;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            KillTimer(self.hwnd, TIMER_CLOCK);
            if !self.edit.is_null() {
                let empty = crate::wide("");
                SetWindowTextW(self.edit, empty.as_ptr());
                // EN_CHANGE from this clear re-enters while the handler guard
                // is held. Re-rank after the handler returns.
                PostMessageW(self.hwnd, REFRESH_RESULTS, 0, 0);
            }
        }
    }

    fn show(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        let stale = self.scanned_at.map_or(true, |at| {
            at.elapsed() > Duration::from_secs(CACHE_TTL_SECS)
        });
        if stale {
            self.refresh_apps();
        }
        self.center();
        unsafe {
            schedule_clock(self.hwnd);
        }
        self.visible = true;
        unsafe {
            // Show and paint after this handler returns, outside the re-entry
            // guard, so the first visible frame is drawn synchronously.
            PostMessageW(self.hwnd, SHOW_WINDOW, 0, 0);
        }
    }

    fn toggle(&mut self) {
        if self.visible {
            self.hide();
        } else {
            self.show();
        }
    }

    fn on_deactivate(&mut self) {
        if self.visible && self.any_hotkey() {
            self.hide();
        }
    }

    /// Registers both supported combinations independently; a conflict on one
    /// never prevents the other from being registered.
    fn register_hotkeys(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            self.alt_hotkey = RegisterHotKey(
                self.hwnd,
                HOTKEY_ALT_ID,
                MOD_ALT | MOD_NOREPEAT,
                VK_SPACE as u32,
            ) != 0;
            self.ctrl_alt_hotkey = RegisterHotKey(
                self.hwnd,
                HOTKEY_CTRL_ALT_ID,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_SPACE as u32,
            ) != 0;
        }
    }

    fn any_hotkey(&self) -> bool {
        self.alt_hotkey || self.ctrl_alt_hotkey
    }

    fn hotkey_status(&self) -> &'static str {
        hotkey_status(self.alt_hotkey, self.ctrl_alt_hotkey)
    }

    fn escape(&mut self) {
        if self.query().is_empty() {
            if self.any_hotkey() {
                self.hide();
            }
        } else {
            unsafe {
                let empty = crate::wide("");
                SetWindowTextW(self.edit, empty.as_ptr());
                // EN_CHANGE re-enters while the handler guard is held.
                PostMessageW(self.hwnd, REFRESH_RESULTS, 0, 0);
            }
        }
    }

    fn toggle_startup(&mut self) {
        let Some(dir) = startup::startup_dir() else {
            self.message("Startup folder not found; nothing was changed.");
            return;
        };
        let Ok(exe) = std::env::current_exe() else {
            self.message("Could not locate this executable; nothing was changed.");
            return;
        };
        let enabled = startup::presence(&dir) == startup::Presence::Ours;
        let prompt = if enabled {
            "Stop starting Fint Launcher at sign-in?\n\nThis removes only the shortcut this app created in your personal Startup folder."
        } else {
            "Start Fint Launcher when you sign in?\n\nThis creates one shortcut in your personal Startup folder:\nFint Launcher.lnk\nIt opens the launcher hidden. You can undo this here with Ctrl+S."
        };
        unsafe {
            let text = crate::wide(prompt);
            let caption = crate::wide("Fint Launcher startup");
            if MessageBoxW(
                self.hwnd,
                text.as_ptr(),
                caption.as_ptr(),
                MB_YESNO | MB_ICONQUESTION,
            ) != IDYES
            {
                return;
            }
        }
        let result = if enabled {
            startup::disable(&dir)
        } else {
            startup::enable(&dir, &exe)
        };
        match result {
            Ok(change) => self.message(change.message()),
            Err(error) => self.message(&format!("Startup change failed: {error}")),
        }
    }

    fn message(&self, text: &str) {
        unsafe {
            let text = crate::wide(text);
            let caption = crate::wide("Fint Launcher");
            MessageBoxW(self.hwnd, text.as_ptr(), caption.as_ptr(), MB_OK);
        }
    }

    fn show_status(&self) {
        let startup = match startup::startup_dir() {
            Some(dir) => match startup::presence(&dir) {
                startup::Presence::Ours => "enabled (our shortcut)",
                startup::Presence::Foreign => "blocked (another shortcut uses the name)",
                startup::Presence::Absent => "disabled",
            },
            None => "startup folder unavailable",
        };
        let text = format!(
            "Font: {}\n{}\n\nHotkeys: {}\nStartup: {}\n\nCtrl+S toggles startup; F5 rescans apps.",
            self.font_family,
            self.font_note,
            self.hotkey_status(),
            startup
        );
        self.message(&text);
    }

    fn shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        unsafe {
            if !self.hwnd.is_null() {
                UnregisterHotKey(self.hwnd, HOTKEY_ALT_ID);
                UnregisterHotKey(self.hwnd, HOTKEY_CTRL_ALT_ID);
            }
            apps::destroy_icons(&mut self.apps);
            font::unload(&mut self.font_handles);
            self.fonts.destroy();
            for brush in [
                self.bg_brush,
                self.selection_brush,
                self.accent_brush,
                self.border_brush,
                self.separator_brush,
                self.badge_brush,
            ] {
                if !brush.is_null() {
                    DeleteObject(brush as HGDIOBJ);
                }
            }
            if !self.icon_pen.is_null() {
                DeleteObject(self.icon_pen as HGDIOBJ);
            }
        }
        BG_BRUSH.store(0, Ordering::Release);
        self.bg_brush = null_mut();
        self.selection_brush = null_mut();
        self.accent_brush = null_mut();
        self.border_brush = null_mut();
        self.separator_brush = null_mut();
        self.badge_brush = null_mut();
        self.icon_pen = null_mut();
        self.hwnd = null_mut();
    }

    unsafe fn paint(&self) {
        let mut paint = PAINTSTRUCT::default();
        let hdc = BeginPaint(self.hwnd, &mut paint);
        if hdc.is_null() {
            return;
        }
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        FillRect(hdc, &client, self.bg_brush);
        SetBkMode(hdc, TRANSPARENT as i32);

        let dpi = self.dpi;
        let old_pen = SelectObject(hdc, self.icon_pen as HGDIOBJ);
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        Ellipse(hdc, px(dpi, 20), px(dpi, 28), px(dpi, 34), px(dpi, 42));
        MoveToEx(hdc, px(dpi, 33), px(dpi, 41), null_mut());
        LineTo(hdc, px(dpi, 38), px(dpi, 46));
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);

        let separator = RECT {
            left: px(dpi, 18),
            top: px(dpi, 76),
            right: client.right - px(dpi, 18),
            bottom: px(dpi, 77),
        };
        FillRect(hdc, &separator, self.separator_brush);

        let mut now = SYSTEMTIME::default();
        GetLocalTime(&mut now);
        let time = format!("{:02}:{:02}", now.wHour, now.wMinute);
        let date = format!(
            "{} {:02} {}",
            DAY_NAMES[now.wDayOfWeek as usize % DAY_NAMES.len()],
            now.wDay,
            MONTH_NAMES[(now.wMonth.clamp(1, 12) - 1) as usize]
        );
        let mut time_rect = RECT {
            left: client.right - px(dpi, 122),
            top: px(dpi, 16),
            right: client.right - px(dpi, 18),
            bottom: px(dpi, 42),
        };
        draw_text(
            hdc,
            &time,
            &mut time_rect,
            self.fonts.clock,
            SUBTEXT0,
            DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        let mut date_rect = RECT {
            left: client.right - px(dpi, 122),
            top: px(dpi, 42),
            right: client.right - px(dpi, 18),
            bottom: px(dpi, 62),
        };
        draw_text(
            hdc,
            &date,
            &mut date_rect,
            self.fonts.date,
            OVERLAY0,
            DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );

        let hint = footer_hint(self.query().trim().is_empty(), !self.recent.is_empty());
        let mut hint_rect = RECT {
            left: px(dpi, 18),
            top: px(dpi, 418),
            right: client.right - px(dpi, 150),
            bottom: px(dpi, 446),
        };
        draw_text(
            hdc,
            hint,
            &mut hint_rect,
            self.fonts.footer,
            OVERLAY0,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        let mut status_rect = RECT {
            left: px(dpi, 18),
            top: px(dpi, 444),
            right: client.right - px(dpi, 18),
            bottom: px(dpi, 470),
        };
        draw_text(
            hdc,
            self.hotkey_status(),
            &mut status_rect,
            self.fonts.footer,
            if self.any_hotkey() { SUBTEXT0 } else { TEXT },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        if !self.results.is_empty() {
            let count = format!("{} of {}", self.selected + 1, self.results.len());
            let mut count_rect = RECT {
                left: client.right - px(dpi, 150),
                top: px(dpi, 418),
                right: client.right - px(dpi, 18),
                bottom: px(dpi, 446),
            };
            draw_text(
                hdc,
                &count,
                &mut count_rect,
                self.fonts.footer,
                SUBTEXT0,
                DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        }

        if self.results.is_empty() {
            let query = self.query();
            let message = if query.trim().is_empty() {
                "No Start Menu applications found".to_string()
            } else {
                format!(
                    "No matches for \"{}\"",
                    query.chars().take(40).collect::<String>()
                )
            };
            let mut empty = RECT {
                left: px(dpi, 30),
                top: px(dpi, 84),
                right: client.right - px(dpi, 30),
                bottom: px(dpi, 420),
            };
            draw_text(
                hdc,
                &message,
                &mut empty,
                self.fonts.empty,
                SUBTEXT0,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        FrameRect(hdc, &client, self.border_brush);
        EndPaint(self.hwnd, &paint);
    }

    unsafe fn draw_item(&mut self, item: &DRAWITEMSTRUCT) {
        let index = item.itemID as usize;
        let Some(&app_index) = self.results.get(index) else {
            return;
        };
        apps::ensure_icon(&mut self.apps[app_index]);
        let app = &self.apps[app_index];

        let selected = item.itemState & ODS_SELECTED != 0;
        let dpi = self.dpi;
        let hdc = item.hDC;
        let mut row = item.rcItem;
        row.left += px(dpi, 4);
        row.right -= px(dpi, 4);
        row.top += px(dpi, 2);
        row.bottom -= px(dpi, 2);

        if selected {
            fill_round(hdc, &row, px(dpi, 8), self.selection_brush);
            let bar = RECT {
                left: row.left + px(dpi, 7),
                top: row.top + px(dpi, 12),
                right: row.left + px(dpi, 10),
                bottom: row.bottom - px(dpi, 12),
            };
            fill_round(hdc, &bar, px(dpi, 2), self.accent_brush);
        }

        let icon_size = px(dpi, 22);
        let icon_x = row.left + px(dpi, 20);
        let icon_y = row.top + (row.bottom - row.top - icon_size) / 2;
        if !app.icon.is_null() {
            DrawIconEx(
                hdc,
                icon_x,
                icon_y,
                app.icon,
                icon_size,
                icon_size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        } else {
            let badge = RECT {
                left: icon_x,
                top: icon_y,
                right: icon_x + icon_size,
                bottom: icon_y + icon_size,
            };
            fill_round(hdc, &badge, px(dpi, 6), self.badge_brush);
            let letter = app
                .name
                .chars()
                .next()
                .map(|ch| ch.to_uppercase().to_string())
                .unwrap_or_default();
            let mut letter_rect = badge;
            draw_text(
                hdc,
                &letter,
                &mut letter_rect,
                self.fonts.title,
                if selected { TEXT } else { SUBTEXT0 },
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        }

        let text_left = row.left + px(dpi, 56);
        let hotkey_width = px(dpi, 76);
        let mut title = RECT {
            left: text_left,
            top: row.top + px(dpi, 5),
            right: row.right - hotkey_width,
            bottom: row.top + px(dpi, 26),
        };
        draw_text(
            hdc,
            &app.name,
            &mut title,
            self.fonts.title,
            if selected { TEXT } else { SUBTEXT1 },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        let mut subtitle = RECT {
            left: text_left,
            top: row.top + px(dpi, 25),
            right: row.right - px(dpi, 12),
            bottom: row.bottom - px(dpi, 4),
        };
        draw_text(
            hdc,
            &app.group,
            &mut subtitle,
            self.fonts.subtitle,
            if selected { SUBTEXT1 } else { SUBTEXT0 },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        if index < 9 {
            let label = format!("Ctrl {}", index + 1);
            let mut hotkey = RECT {
                left: row.right - hotkey_width,
                top: row.top,
                right: row.right - px(dpi, 12),
                bottom: row.bottom,
            };
            draw_text(
                hdc,
                &label,
                &mut hotkey,
                self.fonts.hotkey,
                if selected { MAUVE } else { OVERLAY0 },
                DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        }
    }
}

const DAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    rect: &mut RECT,
    font: HFONT,
    color: COLORREF,
    flags: u32,
) {
    if text.is_empty() || font.is_null() {
        return;
    }
    let old_font = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let wide = crate::wide(text);
    DrawTextW(hdc, wide.as_ptr(), -1, rect, flags);
    SelectObject(hdc, old_font);
}

unsafe fn fill_round(hdc: HDC, rect: &RECT, radius: i32, brush: HBRUSH) {
    let old_brush = SelectObject(hdc, brush as HGDIOBJ);
    let old_pen = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    RoundRect(
        hdc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius * 2,
        radius * 2,
    );
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
}

/// Runs one message handler at a time. A message sent while a handler is
/// already running (for example EN_CHANGE from clearing the edit box, or a
/// modal dialog's message loop) is ignored instead of taking a second
/// `&mut App`, which would be undefined behaviour.
fn with_app<R>(handler: impl FnOnce(&mut App) -> R) -> Option<R> {
    if IN_HANDLER.swap(true, Ordering::AcqRel) {
        return None;
    }
    let result = unsafe {
        let pointer = STATE.load(Ordering::Acquire);
        if pointer.is_null() {
            None
        } else {
            Some(handler(&mut *pointer))
        }
    };
    IN_HANDLER.store(false, Ordering::Release);
    result
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            let create = &*(lparam as *const CREATESTRUCTW);
            STATE.store(create.lpCreateParams as *mut App, Ordering::Release);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let _ = with_app(|app| app.paint());
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let brush = BG_BRUSH.load(Ordering::Acquire);
            if brush != 0 {
                let hdc = wparam as HDC;
                SetTextColor(hdc, TEXT);
                SetBkColor(hdc, BASE);
                return brush as isize;
            }
            0
        }
        WM_DRAWITEM => {
            let item = &*(lparam as *const DRAWITEMSTRUCT);
            if item.CtlID == LIST_ID as u32 {
                let _ = with_app(|app| app.draw_item(item));
                return 1;
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_MEASUREITEM => {
            let measure = &mut *(lparam as *mut MEASUREITEMSTRUCT);
            if measure.CtlID == LIST_ID as u32 {
                measure.itemHeight = px(CURRENT_DPI.load(Ordering::Acquire), ITEM_H) as u32;
                return 1;
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let notification = ((wparam >> 16) & 0xFFFF) as u32;
            let _ = with_app(|app| {
                if id == EDIT_ID && notification == EN_CHANGE {
                    app.update_results();
                } else if id == LIST_ID {
                    match notification {
                        LBN_SELCHANGE => {
                            let selected = SendMessageW(app.list, LB_GETCURSEL, 0, 0);
                            if selected >= 0 {
                                app.select_index(selected as usize);
                            }
                        }
                        LBN_DBLCLK => app.launch(None),
                        _ => {}
                    }
                }
            });
            0
        }
        WM_HOTKEY => {
            let _ = with_app(|app| app.toggle());
            0
        }
        SHOW_EXISTING => {
            let _ = with_app(|app| app.show());
            0
        }
        SHOW_WINDOW => {
            if !with_app(|app| app.visible).unwrap_or(false) {
                return 0;
            }
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
                let list = GetDlgItem(hwnd, LIST_ID as i32);
                let edit = GetDlgItem(hwnd, EDIT_ID as i32);
                InvalidateRect(hwnd, null(), 1);
                if !list.is_null() {
                    InvalidateRect(list, null(), 1);
                }
                UpdateWindow(hwnd);
                if !list.is_null() {
                    UpdateWindow(list);
                }
                if !edit.is_null() {
                    SetFocus(edit);
                }
            }
            0
        }
        REFRESH_RESULTS => {
            let _ = with_app(|app| app.update_results());
            0
        }
        WM_TIMER => {
            if wparam == TIMER_CLOCK {
                InvalidateRect(hwnd, null(), 0);
                let _ = with_app(|app| {
                    if app.visible {
                        schedule_clock(hwnd);
                    }
                });
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                let _ = with_app(|app| app.on_deactivate());
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_SETFOCUS => {
            let _ = with_app(|app| {
                if !app.edit.is_null() {
                    SetFocus(app.edit);
                }
            });
            0
        }
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, message, wparam, lparam);
            if hit == HTCLIENT as isize {
                HTCAPTION as isize
            } else {
                hit
            }
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xFFFF) as u32;
            let _ = with_app(|app| {
                app.set_dpi(dpi);
                let suggested = &*(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    suggested.left,
                    suggested.top,
                    px(dpi, WINDOW_W),
                    px(dpi, WINDOW_H),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                InvalidateRect(hwnd, null(), 0);
            });
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let _ = with_app(|app| app.shutdown());
            STATE.store(null_mut(), Ordering::Release);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe extern "system" fn edit_subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_PAINT {
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if GetWindowTextLengthW(hwnd) == 0 {
            let hdc = GetDC(hwnd);
            if !hdc.is_null() {
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect);
                rect.left += 6;
                let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
                let old_font = if font.is_null() {
                    null_mut()
                } else {
                    SelectObject(hdc, font as HGDIOBJ)
                };
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, OVERLAY0);
                let text = crate::wide("Search apps");
                DrawTextW(
                    hdc,
                    text.as_ptr(),
                    -1,
                    &mut rect,
                    DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
                if !old_font.is_null() {
                    SelectObject(hdc, old_font);
                }
                ReleaseDC(hwnd, hdc);
            }
        }
        return result;
    }
    if message == WM_KEYDOWN {
        let key = wparam as u16;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        let handled = with_app(|app| match key {
            VK_UP => {
                app.set_selected(-1);
                true
            }
            VK_DOWN => {
                app.set_selected(1);
                true
            }
            VK_TAB => {
                app.set_selected(if shift { -1 } else { 1 });
                true
            }
            VK_RETURN => {
                app.launch(None);
                true
            }
            VK_ESCAPE => {
                app.escape();
                true
            }
            VK_F1 => {
                app.show_status();
                true
            }
            VK_F5 => {
                app.refresh_apps();
                true
            }
            _ if ctrl => match key {
                VK_Q => {
                    DestroyWindow(app.hwnd);
                    true
                }
                VK_R => {
                    app.refresh_apps();
                    true
                }
                VK_S => {
                    app.toggle_startup();
                    true
                }
                0x31..=0x39 => {
                    app.launch(Some((key - 0x31) as usize));
                    true
                }
                _ => false,
            },
            _ => false,
        })
        .unwrap_or(false);
        if handled {
            return 0;
        }
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

unsafe extern "system" fn list_subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_MOUSEWHEEL {
        let _ = with_app(|app| {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
            if delta != 0 {
                app.set_selected(if delta > 0 { -1 } else { 1 });
            }
        });
        return 0;
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

pub fn run(start_hidden: bool) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Err(error) = run_inner(start_hidden) {
            let text = crate::wide(&error);
            let caption = crate::wide("Fint Launcher");
            MessageBoxW(
                null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

unsafe fn run_inner(start_hidden: bool) -> Result<(), String> {
    // Only one launcher may own the hotkeys. A second launch exits quietly at
    // sign-in, or asks the running instance to show itself.
    let mutex_name = crate::wide("FintLauncherSingleInstance");
    let mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
    if mutex.is_null() {
        return Err("Could not create the single-instance guard.".to_string());
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let class_name = crate::wide("FintLauncherWindow");
        let existing = FindWindowW(class_name.as_ptr(), null());
        if !existing.is_null() && !start_hidden {
            PostMessageW(existing, SHOW_EXISTING, 0, 0);
        }
        return Ok(());
    }

    let instance = GetModuleHandleW(null());
    if instance.is_null() {
        return Err("Could not get the application instance.".to_string());
    }

    let class_name = crate::wide("FintLauncherWindow");
    let icon = LoadIconW(instance, 1usize as *const u16);
    let icon = if icon.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        icon
    };
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: icon,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: icon,
    };
    if RegisterClassExW(&class) == 0 {
        return Err("Could not register the window class.".to_string());
    }

    let mut app = Box::new(App::new());
    let app_pointer = &mut *app as *mut App;
    let title = crate::wide("Fint Launcher");
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        px(96, WINDOW_W),
        px(96, WINDOW_H),
        null_mut(),
        null_mut(),
        instance,
        app_pointer as *const c_void,
    );
    if hwnd.is_null() {
        app.shutdown();
        return Err("Could not create the launcher window.".to_string());
    }

    if let Err(error) = app.init_ui(hwnd, instance) {
        app.shutdown();
        DestroyWindow(hwnd);
        return Err(error);
    }

    let dark: i32 = 1;
    let corner: i32 = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const i32 as *const c_void,
        4,
    );
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
        &corner as *const i32 as *const c_void,
        4,
    );

    app.register_hotkeys();
    if !start_hidden {
        app.refresh_apps();
        app.show();
    } else if !app.any_hotkey() {
        // Without a hotkey a hidden launcher would be unreachable.
        app.show();
    }

    let mut message = MSG::default();
    while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }

    app.shutdown();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{clock_delay_ms, footer_hint, hotkey_status, shell_failed};
    use windows_sys::Win32::Foundation::SYSTEMTIME;

    #[test]
    fn shell_execute_reports_failure_at_32_or_below() {
        assert!(shell_failed(0));
        assert!(shell_failed(32));
        assert!(!shell_failed(33));
    }

    #[test]
    fn recent_hint_only_shows_with_recent_apps_and_empty_query() {
        assert!(footer_hint(true, true).starts_with("RECENT FIRST"));
        assert!(!footer_hint(true, false).contains("RECENT"));
        assert!(footer_hint(false, true).contains("ESC clear"));
        assert!(!footer_hint(false, true).contains("RECENT"));
    }

    #[test]
    fn clock_timer_targets_the_next_minute_boundary() {
        let now = SYSTEMTIME {
            wSecond: 0,
            wMilliseconds: 0,
            ..SYSTEMTIME::default()
        };
        assert_eq!(clock_delay_ms(&now), 60_000);
        let now = SYSTEMTIME {
            wSecond: 30,
            wMilliseconds: 500,
            ..SYSTEMTIME::default()
        };
        assert_eq!(clock_delay_ms(&now), 29_500);
        let now = SYSTEMTIME {
            wSecond: 59,
            wMilliseconds: 900,
            ..SYSTEMTIME::default()
        };
        assert_eq!(clock_delay_ms(&now), 100);
    }

    #[test]
    fn hotkey_status_names_the_available_and_failed_combinations() {
        assert_eq!(hotkey_status(true, true), "Alt+Space / Ctrl+Alt+Space open");
        assert!(hotkey_status(true, false).contains("Ctrl+Alt+Space unavailable"));
        assert!(hotkey_status(false, true).contains("Alt+Space unavailable"));
        assert!(hotkey_status(false, false).contains("unavailable"));
    }
}
