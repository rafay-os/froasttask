//! FrostTask: a small frosted task manager. Ctrl + Shift + Esc opens it.
#![windows_subsystem = "windows"]
#![allow(non_snake_case, clippy::upper_case_acronyms)]

mod stats;
mod win;

use stats::Stats;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use win::*;

const MSG_SHOW: u32 = 0x8001;
const ACCENT: u32 = 0xD4A84E;
const TINT: u32 = 0x10161F;
const CRITICAL: [&str; 8] = ["system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe"];

#[derive(Clone, Copy, PartialEq)]
enum Sort { Name, Pid, Cpu, Memory, Threads }

#[derive(Clone, Copy)]
enum Click { Tab(usize), Header(Sort), Row(u32), End, Location, Admin, Quit }

struct App {
    stats: Stats,
    page: usize, // 0 = processes, 1 = performance
    sort: Sort,
    descending: bool,
    search: String,
    selected: Option<(u32, u64)>, // pid and start time
    scroll: usize,
    visible: usize,               // rows that fit on screen
    order: Vec<usize>,            // filtered and sorted indexes into stats.list
    zones: Vec<(RECT, Click)>,    // clickable areas from the last paint
    wallpaper: H,                 // blurred copy of the desktop, screen sized
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App {
        stats: Stats::default(), page: 0, sort: Sort::Cpu, descending: true, search: String::new(),
        selected: None, scroll: 0, visible: 1, order: vec![], zones: vec![], wallpaper: null_mut(),
    });
    static WINDOW: Cell<H> = Cell::new(null_mut());
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn rgb(c: u32) -> u32 {
    (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16)
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1048576.0;
    if mb >= 1024.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{mb:.1} MB") }
}

fn arrange(app: &mut App) {
    let needle = app.search.to_lowercase();
    let list = &app.stats.list;
    app.order = (0..list.len())
        .filter(|&i| list[i].name.to_lowercase().contains(&needle) || list[i].pid.to_string() == needle)
        .collect();
    let (sort, descending) = (app.sort, app.descending);
    app.order.sort_by(|&a, &b| {
        let (x, y) = (&list[a], &list[b]);
        let o = match sort {
            Sort::Name => x.name.to_lowercase().cmp(&y.name.to_lowercase()),
            Sort::Pid => x.pid.cmp(&y.pid),
            Sort::Cpu => x.cpu.total_cmp(&y.cpu).then(x.memory.cmp(&y.memory)),
            Sort::Memory => x.memory.cmp(&y.memory),
            Sort::Threads => x.threads.cmp(&y.threads),
        };
        if descending { o.reverse() } else { o }
    });
}

// ---------------------------------------------------------------- drawing

/// The desktop wallpaper, shrunk and stretched back: a cheap, smooth blur.
unsafe fn make_wallpaper() -> H {
    let (w, h) = (GetSystemMetrics(78).max(1), GetSystemMetrics(79).max(1)); // all monitors
    let screen = GetDC(null_mut());
    let (full, tiny) = (CreateCompatibleDC(screen), CreateCompatibleDC(screen));
    let big = CreateCompatibleBitmap(screen, w, h);
    let small = CreateCompatibleBitmap(screen, w / 24 + 1, h / 24 + 1);
    let (old_full, old_tiny) = (SelectObject(full, big), SelectObject(tiny, small));
    fill(full, RECT { left: 0, top: 0, right: w, bottom: h }, TINT);
    PaintDesktop(full);
    SetStretchBltMode(tiny, 4);
    SetStretchBltMode(full, 4);
    StretchBlt(tiny, 0, 0, w / 24, h / 24, full, 0, 0, w, h, 0x00CC_0020);
    StretchBlt(full, 0, 0, w, h, tiny, 0, 0, w / 24, h / 24, 0x00CC_0020);
    // darken: keep about a third of the wallpaper's brightness, like tinted glass
    let shade = CreateCompatibleBitmap(screen, w, h);
    let old_shade = SelectObject(tiny, shade);
    fill(tiny, RECT { left: 0, top: 0, right: w, bottom: h }, 0x555A66);
    BitBlt(full, 0, 0, w, h, tiny, 0, 0, 0x0088_00C6); // multiply-like AND
    SelectObject(tiny, old_shade);
    DeleteObject(shade);
    SelectObject(full, old_full);
    SelectObject(tiny, old_tiny);
    DeleteObject(small);
    DeleteDC(full);
    DeleteDC(tiny);
    ReleaseDC(null_mut(), screen);
    big
}

unsafe fn fill(dc: H, r: RECT, color: u32) {
    let b = CreateSolidBrush(rgb(color));
    FillRect(dc, &r, b);
    DeleteObject(b);
}

struct Painter { dc: H, scale: f32, font: H, small: H, big: H }

impl Painter {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale) as i32
    }
    unsafe fn text(&self, t: &str, font: H, color: u32, mut r: RECT, right: bool) {
        SelectObject(self.dc, font);
        SetTextColor(self.dc, rgb(color));
        let w: Vec<u16> = t.encode_utf16().collect();
        // single line, vertically centred, no "&" shortcuts, "..." when too long
        DrawTextW(self.dc, w.as_ptr(), w.len() as i32, &mut r, 0x24 | 0x800 | 0x8000 | if right { 2 } else { 0 });
    }
    unsafe fn card(&self, r: RECT, color: u32) {
        let (brush, pen) = (CreateSolidBrush(rgb(color)), CreatePen(0, 1, rgb(color)));
        let (b, p) = (SelectObject(self.dc, brush), SelectObject(self.dc, pen));
        RoundRect(self.dc, r.left, r.top, r.right, r.bottom, self.s(12), self.s(12));
        SelectObject(self.dc, b);
        SelectObject(self.dc, p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
    unsafe fn graph(&self, r: RECT, title: &str, value: &str, history: &[f32]) {
        self.card(r, 0x171F2B);
        let top = RECT { left: r.left + self.s(16), top: r.top + self.s(8), right: r.right - self.s(16), bottom: r.top + self.s(44) };
        self.text(title, self.font, 0xAEB9C7, top, false);
        self.text(value, self.big, 0xFFFFFF, top, true);
        let (left, right, bottom) = (r.left + self.s(16), r.right - self.s(16), r.bottom - self.s(14));
        let height = bottom - r.top - self.s(56);
        let pen = CreatePen(0, self.s(2), rgb(ACCENT));
        let old = SelectObject(self.dc, pen);
        for (i, v) in history.iter().enumerate() {
            let x = right - (history.len() - 1 - i) as i32 * (right - left) / 59;
            let y = bottom - (height as f32 * v / 100.0) as i32;
            if i == 0 { MoveToEx(self.dc, x, y, null_mut()); } else { LineTo(self.dc, x, y); }
        }
        SelectObject(self.dc, old);
        DeleteObject(pen);
    }
}

unsafe fn font(px: f32, weight: i32) -> H {
    CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr())
}

unsafe fn draw(app: &mut App, dc: H, width: i32, height: i32) {
    let scale = GetDpiForSystem() as f32 / 96.0;
    let g = Painter { dc, scale, font: font(14.0 * scale, 400), small: font(12.0 * scale, 400), big: font(22.0 * scale, 600) };
    let rc = |l, t, r, b| RECT { left: l, top: t, right: r, bottom: b };
    SetBkMode(dc, 1);
    app.zones.clear();
    let m = g.s(16);

    // tabs and search box
    for (i, name) in ["Processes", "Performance"].iter().enumerate() {
        let r = rc(m + i as i32 * g.s(128), g.s(12), m + i as i32 * g.s(128) + g.s(120), g.s(46));
        if app.page == i {
            g.card(r, 0x263142);
            fill(dc, rc(r.left + g.s(14), r.bottom - g.s(3), r.right - g.s(14), r.bottom), ACCENT);
        }
        g.text(name, g.font, if app.page == i { 0xFFFFFF } else { 0x9AA6B6 }, rc(r.left + g.s(20), r.top, r.right, r.bottom), false);
        app.zones.push((r, Click::Tab(i)));
    }
    let footer = height - g.s(56);

    if app.page == 0 {
        let search = rc(m + g.s(272), g.s(12), width - m, g.s(46));
        g.card(search, 0x171F2B);
        let (hint, color) = if app.search.is_empty() { ("Type to search by name or PID", 0x748093) } else { (app.search.as_str(), 0xFFFFFF) };
        g.text(hint, g.font, color, rc(search.left + g.s(14), search.top, search.right - g.s(10), search.bottom), false);

        let right = width - m - g.s(12);
        let columns = [
            (Sort::Name, "Name", m + g.s(12), right - g.s(350), false),
            (Sort::Pid, "PID", right - g.s(340), right - g.s(270), true),
            (Sort::Cpu, "CPU", right - g.s(260), right - g.s(180), true),
            (Sort::Memory, "Memory", right - g.s(170), right - g.s(70), true),
            (Sort::Threads, "Threads", right - g.s(65), right, true),
        ];
        for (key, name, l, r, align) in columns {
            let cell = rc(l, g.s(58), r, g.s(86));
            let mark = if app.sort != key { "" } else if app.descending { "  \u{25BE}" } else { "  \u{25B4}" };
            g.text(&format!("{name}{mark}"), g.small, if app.sort == key { ACCENT } else { 0x9AA6B6 }, cell, align);
            app.zones.push((cell, Click::Header(key)));
        }

        let row = g.s(28);
        app.visible = ((footer - g.s(90)) / row).max(1) as usize;
        app.scroll = app.scroll.min(app.order.len().saturating_sub(app.visible));
        for (n, &i) in app.order.iter().skip(app.scroll).take(app.visible).enumerate() {
            let p = &app.stats.list[i];
            let top = g.s(90) + n as i32 * row;
            let r = rc(m, top, width - m, top + row);
            let chosen = app.selected == Some((p.pid, p.started));
            if chosen {
                g.card(r, 0x2C394D);
                fill(dc, rc(r.left, top + g.s(6), r.left + g.s(3), top + row - g.s(6)), ACCENT);
            }
            let values = [
                p.name.clone(),
                p.pid.to_string(),
                format!("{:.1}%", p.cpu),
                p.memory.map(size).unwrap_or_else(|| "\u{2014}".into()),
                p.threads.to_string(),
            ];
            for ((_, _, l, rr, align), v) in columns.iter().zip(&values) {
                g.text(v, g.font, if chosen { 0xFFFFFF } else { 0xDDE3EC }, rc(*l, top, *rr, top + row), *align);
            }
            app.zones.push((r, Click::Row(p.pid)));
        }
    } else {
        let s = &app.stats;
        let half = (footer - g.s(62) - g.s(110)) / 2;
        let memory = format!("{} / {}", size(s.mem_used), size(s.mem_total));
        g.graph(rc(m, g.s(62), width - m, g.s(62) + half), "CPU", &format!("{:.0}%", s.cpu), &s.cpu_history);
        g.graph(rc(m, g.s(70) + half, width - m, g.s(70) + 2 * half), "Memory", &memory, &s.memory_history);
        let up = GetTickCount64() / 1000;
        let facts = [
            ("Processes", s.list.len().to_string()),
            ("Threads", s.threads.to_string()),
            ("Handles", s.handles.to_string()),
            ("Committed", size(s.committed)),
            ("Cached", size(s.cached)),
            ("C: free", size(s.disk_free)),
            ("C: total", size(s.disk_total)),
            ("Up time", format!("{}d {:02}:{:02}:{:02}", up / 86400, up / 3600 % 24, up / 60 % 60, up % 60)),
        ];
        let cell = (width - 2 * m) / 4;
        for (i, (name, value)) in facts.iter().enumerate() {
            let x = m + (i % 4) as i32 * cell;
            let y = g.s(80) + 2 * half + (i / 4) as i32 * g.s(46);
            g.text(name, g.small, 0x8591A1, rc(x + g.s(8), y, x + cell, y + g.s(18)), false);
            g.text(value, g.font, 0xFFFFFF, rc(x + g.s(8), y + g.s(18), x + cell, y + g.s(40)), false);
        }
    }

    // footer
    let summary = format!("CPU {:.0}%    Memory {:.0}%", app.stats.cpu, 100.0 * app.stats.mem_used as f64 / app.stats.mem_total.max(1) as f64);
    g.text(&summary, g.small, 0xAEB9C7, rc(m, footer, width / 2, height), false);
    let mut x = width - m;
    for (label, w, click) in [("End task", 96, Click::End), ("Open location", 118, Click::Location), ("Run as admin", 112, Click::Admin), ("Quit", 62, Click::Quit)] {
        let r = rc(x - g.s(w), footer + g.s(11), x, footer + g.s(45));
        let primary = matches!(click, Click::End) && app.selected.is_some();
        g.card(r, if primary { ACCENT } else { 0x222C3B });
        g.text(label, g.small, if primary { 0x14100A } else { 0xDDE3EC }, rc(r.left + g.s(14), r.top, r.right, r.bottom), false);
        app.zones.push((r, click));
        x = r.left - g.s(8);
    }
    SelectObject(dc, GetStockObject(13));
    DeleteObject(g.font);
    DeleteObject(g.small);
    DeleteObject(g.big);
}

/// Draw off screen first so the window never flickers.
unsafe fn paint(hwnd: H) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let (w, h) = (r.right.max(1), r.bottom.max(1));
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, h);
    let old = SelectObject(dc, bmp);
    fill(dc, r, TINT);
    APP.with_borrow_mut(|app| {
        // show the part of the blurred wallpaper that lies behind the window
        let mut origin = POINT::default();
        ClientToScreen(hwnd, &mut origin);
        let source = CreateCompatibleDC(screen);
        let previous = SelectObject(source, app.wallpaper);
        BitBlt(dc, 0, 0, w, h, source, origin.x - GetSystemMetrics(76), origin.y - GetSystemMetrics(77), 0x00CC_0020);
        SelectObject(source, previous);
        DeleteDC(source);
        draw(app, dc, w, h);
    });
    BitBlt(screen, 0, 0, w, h, dc, 0, 0, 0x00CC_0020);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

// ---------------------------------------------------------------- actions

unsafe fn redraw() {
    InvalidateRect(WINDOW.get(), null(), 0);
}

unsafe fn update() {
    APP.with_borrow_mut(|app| {
        app.stats.refresh();
        arrange(app);
    });
    redraw();
}

unsafe fn show() {
    let hwnd = WINDOW.get();
    APP.with_borrow_mut(|app| {
        if !app.wallpaper.is_null() {
            DeleteObject(app.wallpaper);
        }
        app.wallpaper = make_wallpaper();
        app.search.clear();
    });
    update();
    ShowWindow(hwnd, 9);
    SetForegroundWindow(hwnd);
    SetTimer(hwnd, 1, 1000, null());
}

/// Closing only hides: no timer runs, so it uses no CPU while waiting for the hotkey.
unsafe fn hide() {
    KillTimer(WINDOW.get(), 1);
    ShowWindow(WINDOW.get(), 0);
}

unsafe fn message(text: &str, flags: u32) -> i32 {
    MessageBoxW(WINDOW.get(), wide(text).as_ptr(), wide("FrostTask").as_ptr(), flags)
}

fn selection() -> Option<(u32, u64, String)> {
    APP.with_borrow(|app| {
        let (pid, started) = app.selected?;
        let p = app.stats.list.iter().find(|p| p.pid == pid && p.started == started)?;
        Some((pid, started, p.name.clone()))
    })
}

unsafe fn end_task() {
    let Some((pid, started, name)) = selection() else { return };
    if pid <= 4 || CRITICAL.contains(&name.to_lowercase().as_str()) {
        message(&format!("{name} is part of Windows. Ending it would crash the PC, so FrostTask will not."), 0x30);
        return;
    }
    // warning icon, Yes / No, "No" preselected
    if message(&format!("End {name} (PID {pid})?\nUnsaved work in it will be lost."), 0x134) != 6 {
        return;
    }
    let h = OpenProcess(0x1001, 0, pid);
    let mut done = false;
    if !h.is_null() {
        // make sure the PID still belongs to the process the person picked
        let (mut now, mut a, mut b, mut c) = (0, 0, 0, 0);
        if GetProcessTimes(h, &mut now, &mut a, &mut b, &mut c) != 0 && now == started {
            done = TerminateProcess(h, 1) != 0;
        }
        CloseHandle(h);
    }
    if !done {
        message("Could not end it. It may have closed already, or it needs \"Run as admin\".", 0x30);
    }
    update();
}

unsafe fn open_location() {
    let Some((pid, _, _)) = selection() else { return };
    let h = OpenProcess(0x1000, 0, pid);
    if h.is_null() {
        return;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(h);
    if ok != 0 {
        let args = format!("/select,\"{}\"", String::from_utf16_lossy(&buf[..len as usize]));
        ShellExecuteW(null_mut(), null(), wide("explorer.exe").as_ptr(), wide(&args).as_ptr(), null(), 1);
    }
}

unsafe fn run_as_admin() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = wide(&exe.to_string_lossy());
    if ShellExecuteW(null_mut(), wide("runas").as_ptr(), exe.as_ptr(), wide("--elevated").as_ptr(), null(), 1) > 32 {
        PostQuitMessage(0);
    }
}

unsafe fn click(x: i32, y: i32, double: bool) {
    let hit = APP.with_borrow(|app| {
        app.zones.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|z| z.1)
    });
    let Some(hit) = hit else { return };
    match hit {
        Click::End => return end_task(),
        Click::Location => return open_location(),
        Click::Admin => return run_as_admin(),
        Click::Quit => return PostQuitMessage(0),
        _ => {}
    }
    APP.with_borrow_mut(|app| match hit {
        Click::Tab(i) => app.page = i,
        Click::Header(key) => {
            app.descending = if app.sort == key { !app.descending } else { key != Sort::Name };
            app.sort = key;
            arrange(app);
        }
        Click::Row(pid) => app.selected = app.stats.list.iter().find(|p| p.pid == pid).map(|p| (p.pid, p.started)),
        _ => {}
    });
    redraw();
    if double && matches!(hit, Click::Row(_)) {
        open_location();
    }
}

fn move_selection(app: &mut App, step: isize) {
    if app.order.is_empty() {
        return;
    }
    let at = app.order.iter().position(|&i| Some((app.stats.list[i].pid, app.stats.list[i].started)) == app.selected);
    let next = at.map_or(0, |a| (a as isize + step).clamp(0, app.order.len() as isize - 1) as usize);
    let p = &app.stats.list[app.order[next]];
    app.selected = Some((p.pid, p.started));
    if next < app.scroll {
        app.scroll = next;
    } else if next >= app.scroll + app.visible {
        app.scroll = next + 1 - app.visible;
    }
}

unsafe extern "system" fn window_proc(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    match msg {
        0x000F => paint(hwnd),               // paint
        0x0014 => return 1,                  // no background erase
        0x0003 | 0x0005 => redraw(),         // moved or resized
        0x0113 => update(),                  // timer
        0x0010 => hide(),                    // close button
        0x0002 => PostQuitMessage(0),
        MSG_SHOW => show(),
        0x0201 => click(x, y, false),
        0x0203 => click(x, y, true),
        0x020A => {
            let up = ((wp >> 16) as u16 as i16) > 0;
            APP.with_borrow_mut(|app| {
                app.scroll = if up { app.scroll.saturating_sub(3) } else { app.scroll + 3 };
            });
            redraw();
        }
        0x0100 => match wp {
            0x1B => {
                if APP.with_borrow_mut(|app| {
                    let empty = app.search.is_empty();
                    app.search.clear();
                    arrange(app);
                    empty
                }) {
                    hide();
                } else {
                    redraw();
                }
            }
            0x2E => end_task(),
            0x74 => update(),
            0x09 => {
                APP.with_borrow_mut(|app| app.page = 1 - app.page);
                redraw();
            }
            0x26 | 0x28 => {
                APP.with_borrow_mut(|app| move_selection(app, if wp == 0x26 { -1 } else { 1 }));
                redraw();
            }
            _ => {}
        },
        0x0102 => {
            // typing filters the list
            APP.with_borrow_mut(|app| {
                match char::from_u32(wp as u32) {
                    Some('\u{8}') => { app.search.pop(); }
                    Some(c) if !c.is_control() && app.page == 0 => app.search.push(c),
                    _ => return,
                }
                app.scroll = 0;
                arrange(app);
            });
            redraw();
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe extern "system" fn keyboard_hook(code: i32, wp: usize, lp: isize) -> isize {
    if code >= 0 && (wp == 0x100 || wp == 0x104) && *(lp as *const u32) == 0x1B
        && GetAsyncKeyState(0x11) < 0 && GetAsyncKeyState(0x10) < 0
    {
        PostMessageW(WINDOW.get(), MSG_SHOW, 0, 0);
        return 1; // keep Windows from opening its own Task Manager
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let class = wide("FrostTaskWindow");
        let running = FindWindowW(class.as_ptr(), null());
        if !running.is_null() && !has("--elevated") {
            PostMessageW(running, MSG_SHOW, 0, 0);
            return;
        }
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            style: 8, // double clicks
            proc_: Some(window_proc), cls_extra: 0, wnd_extra: 0, instance,
            icon: LoadIconW(null_mut(), 32512 as W), cursor: LoadCursorW(null_mut(), 32512 as W),
            brush: null_mut(), menu: null(), class: class.as_ptr(),
        });
        let s = |v: u32| (v * GetDpiForSystem() / 96) as i32;
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide("FrostTask").as_ptr(), 0x00CF_0000,
            s(140), s(80), s(780), s(620), null_mut(), null_mut(), instance, null_mut());
        if hwnd.is_null() {
            return;
        }
        WINDOW.set(hwnd);
        let dark: i32 = 1;
        DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), 4); // dark title bar
        SetWindowsHookExW(13, keyboard_hook, instance, 0);
        if !has("--hidden") {
            show();
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
