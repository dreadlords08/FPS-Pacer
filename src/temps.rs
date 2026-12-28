//! GPU temperature and power draw.
//! NVIDIA cards are read through NVML, which comes with the driver.
//! MSI Afterburner's shared memory (layout from MAHMSharedMemory.h) is used if it is running.

use crate::shm;

#[derive(Default, Clone, Copy)]
pub struct Temps {
    pub gpu: Option<f32>,
}

fn parse(read: &shm::ReadU32) -> Option<Temps> {
    // Header: signature, version, header size, entry count, entry size.
    if read(0)? != u32::from_be_bytes(*b"MAHM") || read(4)? >> 16 != 2 {
        return None;
    }
    let (start, count, size) = (read(8)? as usize, read(12)? as usize, read(16)? as usize);
    let mut temps = Temps::default();
    for i in 0..count.min(1024) {
        let entry = start + i * size;
        let mut name = [0u8; 32];
        for (w, chunk) in name.chunks_exact_mut(4).enumerate() {
            chunk.copy_from_slice(&read(entry + w * 4)?.to_le_bytes());
        }
        let name = name.split(|&b| b == 0).next().unwrap_or(&[]);
        // The value follows five 260-byte strings.
        let value = f32::from_bits(read(entry + 1300)?);
        if !(value > 0.0 && value < 150.0) {
            continue;
        }
        match name {
            b"GPU temperature" | b"GPU1 temperature" => temps.gpu = temps.gpu.or(Some(value)),
            _ => {}
        }
    }
    Some(temps)
}

pub struct Sensors {
    nvml: Option<nvml::Gpu>,
}

impl Sensors {
    pub fn new() -> Self {
        Self { nvml: nvml::Gpu::new() }
    }

    pub fn read(&self) -> Temps {
        let mut temps = shm::with_view("MAHMSharedMemory", |r| parse(r)).flatten().unwrap_or_default();
        if temps.gpu.is_none() {
            temps.gpu = self.nvml.as_ref().and_then(|g| g.temperature());
        }
        temps
    }

    /// GPU power in watts. Only NVIDIA cards that report it.
    pub fn gpu_watts(&self) -> Option<f32> {
        self.nvml.as_ref().and_then(|g| g.watts())
    }
}

#[cfg(windows)]
mod nvml {
    use std::{ffi::c_void, mem};

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
    }
    const SEARCH_SYSTEM32: u32 = 0x800;

    type Init = unsafe extern "C" fn() -> i32;
    type ByIndex = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type Temperature = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;
    type Power = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;

    pub struct Gpu {
        device: *mut c_void,
        temperature: Temperature,
        power: Option<Power>,
    }

    impl Gpu {
        pub fn new() -> Option<Self> {
            let dll: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
            // SAFETY: the driver's DLL is loaded from System32 only, and each symbol
            // is checked and cast to its documented NVML signature.
            unsafe {
                let lib = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), SEARCH_SYSTEM32);
                if lib.is_null() {
                    return None;
                }
                let symbol = |name: &[u8]| {
                    let p = GetProcAddress(lib, name.as_ptr());
                    (!p.is_null()).then_some(p)
                };
                let init: Init = mem::transmute::<*const c_void, Init>(symbol(b"nvmlInit_v2\0")?);
                let by_index = mem::transmute::<*const c_void, ByIndex>(symbol(b"nvmlDeviceGetHandleByIndex_v2\0")?);
                let temperature = mem::transmute::<*const c_void, Temperature>(symbol(b"nvmlDeviceGetTemperature\0")?);
                let mut device = std::ptr::null_mut();
                if init() != 0 || by_index(0, &mut device) != 0 {
                    return None;
                }
                let power = symbol(b"nvmlDeviceGetPowerUsage\0").map(|p| mem::transmute::<*const c_void, Power>(p));
                Some(Self { device, temperature, power })
            }
        }

        pub fn watts(&self) -> Option<f32> {
            let mut milliwatts = 0;
            // SAFETY: the device handle came from NVML and the out-pointer is valid.
            (unsafe { (self.power?)(self.device, &mut milliwatts) } == 0).then_some(milliwatts as f32 / 1000.0)
        }

        pub fn temperature(&self) -> Option<f32> {
            let mut value = 0;
            // SAFETY: the device handle came from NVML; 0 selects the GPU die sensor.
            (unsafe { (self.temperature)(self.device, 0, &mut value) } == 0).then_some(value as f32)
        }
    }
}

#[cfg(not(windows))]
mod nvml {
    pub struct Gpu;
    impl Gpu {
        pub fn new() -> Option<Self> { None }
        pub fn temperature(&self) -> Option<f32> { None }
        pub fn watts(&self) -> Option<f32> { None }
    }
}
