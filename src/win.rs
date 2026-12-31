//! The few Win32 declarations FrostTask needs (no external crates).
use std::ffi::c_void;

pub type H = *mut c_void;
pub type W = *const u16;

#[repr(C)] #[derive(Clone, Copy, Default)] pub struct POINT { pub x: i32, pub y: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct RECT { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
#[repr(C)] pub struct PAINTSTRUCT { pub hdc: H, pub erase: i32, pub rc: RECT, pub restore: i32, pub inc: i32, pub reserved: [u8; 32] }
#[repr(C)] pub struct MSG { pub hwnd: H, pub message: u32, pub wparam: usize, pub lparam: isize, pub time: u32, pub pt: POINT }
#[repr(C)] pub struct WNDCLASSW {
    pub style: u32, pub proc_: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
    pub cls_extra: i32, pub wnd_extra: i32, pub instance: H, pub icon: H, pub cursor: H, pub brush: H, pub menu: W, pub class: W,
}
#[repr(C)] pub struct PROCESSENTRY32W {
    pub size: u32, pub usage: u32, pub pid: u32, pub heap: usize, pub module: u32, pub threads: u32,
    pub parent: u32, pub priority: i32, pub flags: u32, pub exe: [u16; 260],
}
#[repr(C)] pub struct MEMORYSTATUSEX {
    pub length: u32, pub load: u32, pub total: u64, pub avail: u64, pub total_page: u64, pub avail_page: u64,
    pub total_virtual: u64, pub avail_virtual: u64, pub avail_extended: u64,
}
#[repr(C)] pub struct MEMCOUNTERS {
    pub cb: u32, pub faults: u32, pub peak_ws: usize, pub working_set: usize, pub rest: [usize; 6],
}
#[repr(C)] pub struct PERFINFO {
    pub cb: u32, pub commit: usize, pub commit_limit: usize, pub commit_peak: usize, pub phys_total: usize,
    pub phys_avail: usize, pub cache: usize, pub kernel: usize, pub paged: usize, pub nonpaged: usize,
    pub page: usize, pub handles: u32, pub processes: u32, pub threads: u32,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    pub fn CreateWindowExW(ex: u32, class: W, title: W, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, inst: H, p: H) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(m: *mut MSG, h: H, a: u32, b: u32) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    pub fn PostQuitMessage(code: i32);
    pub fn FindWindowW(class: W, title: W) -> H;
    pub fn ShowWindow(h: H, cmd: i32) -> i32;
    pub fn SetForegroundWindow(h: H) -> i32;
    pub fn SetTimer(h: H, id: usize, ms: u32, f: *const c_void) -> usize;
    pub fn KillTimer(h: H, id: usize) -> i32;
    pub fn InvalidateRect(h: H, r: *const RECT, erase: i32) -> i32;
    pub fn BeginPaint(h: H, p: *mut PAINTSTRUCT) -> H;
    pub fn EndPaint(h: H, p: *const PAINTSTRUCT) -> i32;
    pub fn GetClientRect(h: H, r: *mut RECT) -> i32;
    pub fn ClientToScreen(h: H, p: *mut POINT) -> i32;
    pub fn FillRect(dc: H, r: *const RECT, brush: H) -> i32;
    pub fn DrawTextW(dc: H, s: W, n: i32, r: *mut RECT, flags: u32) -> i32;
    pub fn PaintDesktop(dc: H) -> i32;
    pub fn GetSystemMetrics(i: i32) -> i32;
    pub fn GetDC(h: H) -> H;
    pub fn ReleaseDC(h: H, dc: H) -> i32;
    pub fn GetDpiForSystem() -> u32;
    pub fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    pub fn LoadCursorW(inst: H, name: W) -> H;
    pub fn LoadIconW(inst: H, name: W) -> H;
    pub fn MessageBoxW(h: H, text: W, title: W, flags: u32) -> i32;
    pub fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, inst: H, thread: u32) -> H;
    pub fn CallNextHookEx(h: H, code: i32, w: usize, l: isize) -> isize;
    pub fn GetAsyncKeyState(key: i32) -> i16;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: H) -> H;
    pub fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    pub fn SelectObject(dc: H, o: H) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn DeleteDC(dc: H) -> i32;
    pub fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, rop: u32) -> i32;
    pub fn StretchBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, sw: i32, sh: i32, rop: u32) -> i32;
    pub fn SetStretchBltMode(dc: H, mode: i32) -> i32;
    pub fn CreateSolidBrush(color: u32) -> H;
    pub fn CreatePen(style: i32, width: i32, color: u32) -> H;
    pub fn MoveToEx(dc: H, x: i32, y: i32, old: *mut POINT) -> i32;
    pub fn LineTo(dc: H, x: i32, y: i32) -> i32;
    pub fn RoundRect(dc: H, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    pub fn CreateFontW(h: i32, w: i32, e: i32, o: i32, weight: i32, i: u32, u: u32, s: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, face: W) -> H;
    pub fn SetTextColor(dc: H, color: u32) -> u32;
    pub fn SetBkMode(dc: H, mode: i32) -> i32;
    pub fn GetStockObject(i: i32) -> H;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: W) -> H;
    pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> H;
    pub fn Process32FirstW(s: H, e: *mut PROCESSENTRY32W) -> i32;
    pub fn Process32NextW(s: H, e: *mut PROCESSENTRY32W) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    pub fn CloseHandle(h: H) -> i32;
    pub fn TerminateProcess(h: H, code: u32) -> i32;
    pub fn GetProcessTimes(h: H, create: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    pub fn K32GetProcessMemoryInfo(h: H, c: *mut MEMCOUNTERS, cb: u32) -> i32;
    pub fn K32GetPerformanceInfo(p: *mut PERFINFO, cb: u32) -> i32;
    pub fn QueryFullProcessImageNameW(h: H, flags: u32, buf: *mut u16, len: *mut u32) -> i32;
    pub fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    pub fn GlobalMemoryStatusEx(m: *mut MEMORYSTATUSEX) -> i32;
    pub fn GetTickCount64() -> u64;
    pub fn GetDiskFreeSpaceExW(path: W, free_user: *mut u64, total: *mut u64, free: *mut u64) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(h: H, verb: W, file: W, args: W, dir: W, show: i32) -> isize;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(h: H, attr: u32, value: *const c_void, size: u32) -> i32;
}
