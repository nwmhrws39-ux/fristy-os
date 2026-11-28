//! Real system metrics from documented APIs. Anything a given machine does
//! not expose is returned as `None` — never estimated.
//!
//! * CPU: `GetSystemTimes` deltas
//! * RAM: `GlobalMemoryStatusEx`
//! * GPU: PDH `\GPU Engine(*engtype_3D)\Utilization Percentage` (WDDM 2.4+)
//! * VRAM: PDH `\GPU Adapter Memory(*)\Dedicated Usage` + DXGI adapter desc
//! * Network: `GetIfTable2` octet deltas (physical/up interfaces)
//! * Disks: `GetLogicalDriveStringsW` + `GetDiskFreeSpaceExW` (fixed drives)
//! * Battery: `GetSystemPowerStatus`
//! * Self: `GetProcessMemoryInfo` / `GetProcessTimes`

use fristy_core::metrics::{cpu_percent, Disk, Snapshot};
use std::time::Instant;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

fn ft(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

struct Pdh {
    query: PDH_HQUERY,
    gpu: Option<PDH_HCOUNTER>,
    vram: Option<PDH_HCOUNTER>,
}

pub struct Sampler {
    prev_cpu: Option<(u64, u64, u64)>,
    prev_self: Option<(u64, Instant)>,
    prev_net: Option<(u64, u64, Instant)>,
    pdh: Option<Pdh>,
    vram_total: Option<u64>,
    cpus: u32,
}

// SAFETY: PDH query/counter handles are process-wide handles that PDH allows
// to be used from any thread; FRISTY only ever accesses a Sampler through a
// Mutex, so calls are never concurrent.
unsafe impl Send for Sampler {}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        let mut si = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut si) };
        Self { prev_cpu: None, prev_self: None, prev_net: None, pdh: open_pdh(), vram_total: dxgi_vram_total(), cpus: si.dwNumberOfProcessors.max(1) }
    }

    pub fn sample(&mut self) -> Snapshot {
        let mut s = Snapshot { timestamp_ms: chrono_ms(), ..Default::default() };
        // CPU
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_ok() {
            let cur = (ft(i), ft(k), ft(u));
            if let Some(p) = self.prev_cpu {
                s.cpu_percent = cpu_percent(p, cur);
            }
            self.prev_cpu = Some(cur);
        }
        // RAM
        let mut ms = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok() {
            s.ram_total_bytes = Some(ms.ullTotalPhys);
            s.ram_used_bytes = Some(ms.ullTotalPhys - ms.ullAvailPhys);
        }
        s.uptime_secs = Some(unsafe { GetTickCount64() } / 1000);
        // Battery
        let mut ps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut ps) }.is_ok() {
            // BatteryFlag 128 = no system battery; 255 = unknown
            if ps.BatteryFlag != 128 && ps.BatteryFlag != 255 && ps.BatteryLifePercent <= 100 {
                s.battery_percent = Some(ps.BatteryLifePercent);
            }
            s.on_ac = match ps.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            };
        }
        // GPU / VRAM
        if let Some(p) = &self.pdh {
            unsafe {
                if PdhCollectQueryData(p.query) == 0 {
                    s.gpu_percent = p.gpu.and_then(|c| sum_counter(c)).map(|v| v.min(100.0) as f32);
                    s.vram_used_bytes = p.vram.and_then(|c| sum_counter(c)).map(|v| v as u64);
                }
            }
        }
        s.vram_total_bytes = self.vram_total;
        // Network
        if let Some((rx, tx)) = net_octets() {
            let now = Instant::now();
            if let Some((prx, ptx, t)) = self.prev_net {
                let dt = now.duration_since(t).as_secs_f64();
                if dt > 0.05 && rx >= prx && tx >= ptx {
                    s.net_rx_bytes_per_sec = Some(((rx - prx) as f64 / dt) as u64);
                    s.net_tx_bytes_per_sec = Some(((tx - ptx) as f64 / dt) as u64);
                }
            }
            self.prev_net = Some((rx, tx, now));
        }
        s.disks = disks();
        // FRISTY's own footprint
        unsafe {
            let hp = GetCurrentProcess();
            let mut pmc = PROCESS_MEMORY_COUNTERS::default();
            if GetProcessMemoryInfo(hp, &mut pmc, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32).is_ok() {
                s.self_ram_bytes = Some(pmc.WorkingSetSize as u64);
            }
            let (mut c, mut e, mut kt, mut ut) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetProcessTimes(hp, &mut c, &mut e, &mut kt, &mut ut).is_ok() {
                let busy = ft(kt) + ft(ut);
                let now = Instant::now();
                if let Some((pb, pt)) = self.prev_self {
                    let wall = now.duration_since(pt).as_secs_f64() * 1e7 * self.cpus as f64;
                    if wall > 0.0 && busy >= pb {
                        s.self_cpu_percent = Some(((busy - pb) as f64 / wall * 100.0) as f32);
                    }
                }
                self.prev_self = Some((busy, now));
            }
        }
        s
    }
}

fn chrono_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn open_pdh() -> Option<Pdh> {
    unsafe {
        let mut q = PDH_HQUERY::default();
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
            return None;
        }
        let add = |path: &str| {
            let mut c = PDH_HCOUNTER::default();
            (PdhAddEnglishCounterW(q, &HSTRING::from(path), 0, &mut c) == 0).then_some(c)
        };
        let gpu = add(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
        let vram = add(r"\GPU Adapter Memory(*)\Dedicated Usage");
        let _ = PdhCollectQueryData(q); // prime rate counters
        Some(Pdh { query: q, gpu, vram })
    }
}

unsafe fn sum_counter(c: PDH_HCOUNTER) -> Option<f64> {
    let mut size = 0u32;
    let mut count = 0u32;
    let r = PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, None);
    if r != PDH_MORE_DATA || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
        return None;
    }
    let sl = std::slice::from_raw_parts(items, count as usize);
    let mut total = 0.0;
    let mut any = false;
    for it in sl {
        if it.FmtValue.CStatus == 0 {
            total += it.FmtValue.Anonymous.doubleValue;
            any = true;
        }
    }
    any.then_some(total)
}

fn dxgi_vram_total() -> Option<u64> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut best = 0u64;
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            if let Ok(d) = a.GetDesc1() {
                // skip the Microsoft Basic Render Driver (software)
                if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 {
                    best = best.max(d.DedicatedVideoMemory as u64);
                }
            }
            i += 1;
        }
        (best > 0).then_some(best)
    }
}

fn net_octets() -> Option<(u64, u64)> {
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() {
            return None;
        }
        let tbl = &*t;
        let rows = std::slice::from_raw_parts(tbl.Table.as_ptr(), tbl.NumEntries as usize);
        let (mut rx, mut tx) = (0u64, 0u64);
        for r in rows {
            // hardware interfaces that are up; skip loopback/tunnels
            if r.OperStatus == IfOperStatusUp && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.Type != 24 {
                rx += r.InOctets;
                tx += r.OutOctets;
            }
        }
        FreeMibTable(t as *const _);
        Some((rx, tx))
    }
}

pub fn disks() -> Vec<Disk> {
    let mut buf = [0u16; 256];
    let n = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    let mut out = Vec::new();
    for root in String::from_utf16_lossy(&buf[..n.min(buf.len())]).split('\0').filter(|s| !s.is_empty()) {
        let h = HSTRING::from(root);
        if unsafe { GetDriveTypeW(&h) } != 3 {
            continue; // DRIVE_FIXED only
        }
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(&h, None, Some(&mut total), Some(&mut free)) }.is_ok() {
            out.push(Disk { mount: root.to_string(), total_bytes: total, free_bytes: free });
        }
    }
    out
}
