//! Reading processes and system load.
use crate::win::*;
use std::collections::HashMap;

pub struct Process {
    pub pid: u32,
    pub name: String,
    pub threads: u32,
    pub cpu: f32,
    pub memory: Option<u64>, // None: Windows does not let us look
    pub started: u64,        // tells apart two processes that reused one PID
}

#[derive(Default)]
pub struct Stats {
    pub list: Vec<Process>,
    pub cpu: f32,
    pub cpu_history: Vec<f32>,
    pub memory_history: Vec<f32>,
    pub mem_total: u64,
    pub mem_used: u64,
    pub committed: u64,
    pub cached: u64,
    pub handles: u32,
    pub threads: u32,
    pub disk_total: u64,
    pub disk_free: u64,
    previous: HashMap<u32, (u64, u64)>, // pid -> (started, cpu time)
    idle: u64,
    total: u64,
}

impl Stats {
    pub fn refresh(&mut self) {
        unsafe {
            let (mut idle, mut kernel, mut user) = (0, 0, 0);
            GetSystemTimes(&mut idle, &mut kernel, &mut user);
            let total = kernel + user; // kernel time includes idle time
            let elapsed = total.saturating_sub(self.total);
            if self.total != 0 && elapsed > 0 {
                self.cpu = (100.0 * (1.0 - idle.saturating_sub(self.idle) as f32 / elapsed as f32)).clamp(0.0, 100.0);
            }
            let first = self.total == 0;
            self.idle = idle;
            self.total = total;

            let mut now = HashMap::new();
            self.list.clear();
            let snapshot = CreateToolhelp32Snapshot(2, 0);
            if snapshot as isize != -1 {
                let mut e: PROCESSENTRY32W = std::mem::zeroed();
                e.size = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                let mut more = Process32FirstW(snapshot, &mut e);
                while more != 0 {
                    if e.pid != 0 {
                        let n = e.exe.iter().position(|&c| c == 0).unwrap_or(260);
                        let mut p = Process {
                            pid: e.pid, name: String::from_utf16_lossy(&e.exe[..n]),
                            threads: e.threads, cpu: 0.0, memory: None, started: 0,
                        };
                        let h = OpenProcess(0x1000, 0, e.pid);
                        if !h.is_null() {
                            let (mut started, mut exit, mut k, mut u) = (0, 0, 0, 0);
                            if GetProcessTimes(h, &mut started, &mut exit, &mut k, &mut u) != 0 {
                                p.started = started;
                                if let Some(&(was, time)) = self.previous.get(&e.pid) {
                                    if was == started && elapsed > 0 {
                                        p.cpu = 100.0 * (k + u).saturating_sub(time) as f32 / elapsed as f32;
                                    }
                                }
                                now.insert(e.pid, (started, k + u));
                            }
                            let mut m: MEMCOUNTERS = std::mem::zeroed();
                            let size = std::mem::size_of::<MEMCOUNTERS>() as u32;
                            m.cb = size;
                            if K32GetProcessMemoryInfo(h, &mut m, size) != 0 {
                                p.memory = Some(m.working_set as u64);
                            }
                            CloseHandle(h);
                        }
                        self.list.push(p);
                    }
                    more = Process32NextW(snapshot, &mut e);
                }
                CloseHandle(snapshot);
            }
            self.previous = now;

            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.length = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            GlobalMemoryStatusEx(&mut m);
            self.mem_total = m.total;
            self.mem_used = m.total - m.avail;

            let mut p: PERFINFO = std::mem::zeroed();
            if K32GetPerformanceInfo(&mut p, std::mem::size_of::<PERFINFO>() as u32) != 0 {
                self.committed = p.commit as u64 * p.page as u64;
                self.cached = p.cache as u64 * p.page as u64;
                self.handles = p.handles;
                self.threads = p.threads;
            }
            let root: Vec<u16> = "C:\\\0".encode_utf16().collect();
            let (mut free_user, mut total_disk, mut free) = (0, 0, 0);
            if GetDiskFreeSpaceExW(root.as_ptr(), &mut free_user, &mut total_disk, &mut free) != 0 {
                self.disk_total = total_disk;
                self.disk_free = free;
            }

            if !first {
                push(&mut self.cpu_history, self.cpu);
                push(&mut self.memory_history, 100.0 * self.mem_used as f32 / self.mem_total.max(1) as f32);
            }
        }
    }
}

fn push(history: &mut Vec<f32>, value: f32) {
    history.push(value);
    if history.len() > 60 {
        history.remove(0);
    }
}
