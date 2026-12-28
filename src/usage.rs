//! System-wide CPU, RAM and GPU usage, and CPU and GPU power.
//! GPU load comes from the Windows "GPU Engine" performance counters (3D engine),
//! so it works with NVIDIA, AMD and Intel.
//! CPU power comes from the Windows "Energy Meter" counters, which need no driver
//! or admin rights but do not exist on every PC.

use crate::temps::{Sensors, Temps};
use std::collections::HashMap;
use sysinfo::System;

#[derive(Default)]
pub struct Usage {
    pub cpu: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    /// None when Windows does not expose the counter (or on the first reading).
    pub gpu: Option<f32>,
    pub temps: Temps,
    /// CPU package power in watts; None when Windows has no energy meter for it.
    pub cpu_watts: Option<f32>,
    pub gpu_watts: Option<f32>,
}

pub struct Monitor {
    system: System,
    gpu: Option<pdh::Counter>,
    power: Option<pdh::Counter>,
    sensors: Sensors,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            gpu: pdh::Counter::new(r"\GPU Engine(*engtype_3D)\Utilization Percentage"),
            power: pdh::Counter::new(r"\Energy Meter(*)\Power"),
            sensors: Sensors::new(),
        }
    }

    /// Call about once a second; CPU and GPU load are measured between calls.
    pub fn sample(&mut self) -> Usage {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        Usage {
            cpu: self.system.global_cpu_usage(),
            ram_used: self.system.used_memory(),
            ram_total: self.system.total_memory(),
            gpu: self.gpu.as_mut().and_then(|c| c.sample()).and_then(|items| busiest_gpu(&items)),
            cpu_watts: self.power.as_mut().and_then(|c| c.sample()).and_then(|items| package_watts(&items)),
            gpu_watts: self.sensors.gpu_watts(),
            temps: self.sensors.read(),
        }
    }
}

/// One entry per process and engine. Add them up per GPU, show the busiest GPU.
fn busiest_gpu(items: &[(String, f64)]) -> Option<f32> {
    let mut per_gpu: HashMap<&str, f64> = HashMap::new();
    for (name, value) in items {
        let adapter = name.split_once("luid_").map_or("", |(_, rest)| rest);
        let adapter = adapter.split("_eng_").next().unwrap_or("");
        *per_gpu.entry(adapter).or_default() += value;
    }
    per_gpu.values().copied().reduce(f64::max).map(|v| v.min(100.0) as f32)
}

/// Sums the whole-package meters ("RAPL_Package0_PKG", in milliwatts), leaving out
/// the per-core and other parts that are already inside them.
fn package_watts(items: &[(String, f64)]) -> Option<f32> {
    let packages: Vec<f64> = items.iter()
        .filter(|(name, _)| name.to_ascii_uppercase().ends_with("_PKG"))
        .map(|(_, milliwatts)| *milliwatts)
        .collect();
    let total: f64 = packages.iter().sum();
    (total > 0.0).then_some((total / 1000.0) as f32)
}

#[cfg(windows)]
mod pdh {
    use std::ffi::c_void;

    #[repr(C)]
    struct Item {
        name: *const u16,
        status: u32,
        value: f64,
    }

    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut *mut c_void) -> u32;
        fn PdhAddEnglishCounterW(query: *mut c_void, path: *const u16, user: usize, counter: *mut *mut c_void) -> u32;
        fn PdhCollectQueryData(query: *mut c_void) -> u32;
        fn PdhGetFormattedCounterArrayW(counter: *mut c_void, format: u32, size: *mut u32, count: *mut u32, items: *mut Item) -> u32;
        fn PdhCloseQuery(query: *mut c_void) -> u32;
    }
    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    const PDH_FMT_DOUBLE: u32 = 0x200;

    pub struct Counter {
        query: *mut c_void,
        counter: *mut c_void,
    }

    impl Counter {
        /// `path` is the English counter path, so it works on any Windows language.
        pub fn new(path: &str) -> Option<Self> {
            let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
            // SAFETY: valid out-pointers and a null-terminated path; Drop closes the query.
            unsafe {
                let mut query = std::ptr::null_mut();
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                let mut this = Self { query, counter: std::ptr::null_mut() };
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut this.counter) != 0 {
                    return None;
                }
                PdhCollectQueryData(query);
                Some(this)
            }
        }

        /// Name and value of every instance of the counter.
        pub fn sample(&mut self) -> Option<Vec<(String, f64)>> {
            // SAFETY: PDH is asked for the size first; the buffer is 8-byte aligned
            // and at least that large, and the name pointers point inside it.
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let (mut size, mut count) = (0u32, 0u32);
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut()) != PDH_MORE_DATA {
                    return None;
                }
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let items = buffer.as_mut_ptr().cast::<Item>();
                if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                    return None;
                }
                let items = std::slice::from_raw_parts(items, count as usize);
                Some(items.iter().filter(|i| i.status <= 1).map(|item| {
                    let mut len = 0;
                    while *item.name.add(len) != 0 {
                        len += 1;
                    }
                    (String::from_utf16_lossy(std::slice::from_raw_parts(item.name, len)), item.value)
                }).collect())
            }
        }
    }

    impl Drop for Counter {
        fn drop(&mut self) {
            // SAFETY: the query came from PdhOpenQueryW and is closed once.
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(not(windows))]
mod pdh {
    pub struct Counter;
    impl Counter {
        pub fn new(_path: &str) -> Option<Self> { None }
        pub fn sample(&mut self) -> Option<Vec<(String, f64)>> { None }
    }
}
