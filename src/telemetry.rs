//! Reads real frame data that RTSS publishes in shared memory ("RTSSSharedMemoryV2").
//! Field layout follows RTSSSharedMemory.h from the RTSS SDK. Read-only.

pub struct Sample {
    pub fps: f32,
    /// Duration of the most recent frame, in milliseconds.
    pub frametime_ms: f32,
    pub api: &'static str,
}

const MAX_PATH: usize = 260;

/// `read` returns the u32 at a byte offset, or None if out of bounds.
/// Returns Ok(None) when the game has not rendered a frame in the last 2 seconds.
fn parse(read: impl Fn(usize) -> Option<u32>, exe_name: &str, now_ms: u32) -> Result<Option<Sample>, String> {
    let get = |off: usize| read(off).ok_or_else(|| "RTSS data is incomplete.".to_string());
    // Header: signature, version, app entry size, app array offset, app array count.
    let version = get(4)?;
    if get(0)? != u32::from_be_bytes(*b"RTSS") || version < 0x0002_0000 {
        return Err("Unsupported RTSS shared memory. Update RTSS.".into());
    }
    let (size, start, count) = (get(8)? as usize, get(12)? as usize, get(16)? as usize);

    let mut best: Option<(u32, Sample)> = None;
    for i in 0..count.min(1024) {
        // Entry: pid 0, name 4, flags 264, time0 268, time1 272, frames 276, frametime 280.
        let e = start + i * size;
        if get(e)? == 0 {
            continue;
        }
        let mut name = Vec::with_capacity(MAX_PATH);
        for w in 0..MAX_PATH / 4 {
            name.extend_from_slice(&get(e + 4 + w * 4)?.to_le_bytes());
        }
        let path = String::from_utf8_lossy(name.split(|&b| b == 0).next().unwrap_or(&[]));
        let file = path.rsplit('\\').next().unwrap_or("");
        if !file.eq_ignore_ascii_case(exe_name) {
            continue;
        }
        let (flags, t0, t1) = (get(e + 264)?, get(e + 268)?, get(e + 272)?);
        let (frames, us) = (get(e + 276)?, get(e + 280)?);
        let age = now_ms.wrapping_sub(t1) as i32;
        if age > 2000 || t1 <= t0 || us == 0 {
            continue;
        }
        // Older layouts encode the API differently, so do not guess.
        let api = if version < 0x0002_000A {
            "?"
        } else {
            match flags & 0xFFFF {
                1 => "OpenGL",
                2 => "DirectDraw",
                3 => "D3D8",
                4 => "D3D9",
                5 => "D3D9Ex",
                6 => "D3D10",
                7 => "D3D11",
                8 | 9 => "D3D12",
                10 => "Vulkan",
                _ => "?",
            }
        };
        let sample = Sample {
            fps: 1000.0 * frames as f32 / (t1 - t0) as f32,
            frametime_ms: us as f32 / 1000.0,
            api,
        };
        if best.as_ref().is_none_or(|(t, _)| t1 > *t) {
            best = Some((t1, sample));
        }
    }
    Ok(best.map(|(_, s)| s))
}

#[cfg(windows)]
pub fn read(exe_name: &str) -> Result<Option<Sample>, String> {
    use std::ffi::c_void;

    #[repr(C)]
    struct MemoryInfo {
        base: *const c_void,
        allocation_base: *const c_void,
        allocation_protect: u32,
        partition_id: u16,
        region_size: usize,
        state: u32,
        protect: u32,
        kind: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
        fn MapViewOfFile(map: *mut c_void, access: u32, high: u32, low: u32, bytes: usize) -> *const u8;
        fn UnmapViewOfFile(view: *const u8) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn VirtualQuery(address: *const u8, info: *mut MemoryInfo, length: usize) -> usize;
        fn GetTickCount() -> u32;
    }
    const FILE_MAP_READ: u32 = 4;

    let name: Vec<u16> = "RTSSSharedMemoryV2\0".encode_utf16().collect();
    // SAFETY: the name is null-terminated, the view is read-only, every read is
    // bounds-checked against the mapped region, and both resources are released.
    unsafe {
        let map = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if map.is_null() {
            return Err("Cannot read RTSS data. Is RTSS running? If it is, run this app as administrator.".into());
        }
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        if view.is_null() {
            CloseHandle(map);
            return Err("Cannot open RTSS shared memory.".into());
        }
        let mut info: MemoryInfo = std::mem::zeroed();
        let len = if VirtualQuery(view, &mut info, std::mem::size_of::<MemoryInfo>()) == 0 {
            0
        } else {
            info.region_size
        };
        let result = parse(
            |off| {
                (off.checked_add(4)? <= len)
                    .then(|| std::ptr::read_unaligned(view.add(off) as *const u32))
            },
            exe_name,
            GetTickCount(),
        );
        UnmapViewOfFile(view);
        CloseHandle(map);
        result
    }
}

#[cfg(not(windows))]
pub fn read(_exe_name: &str) -> Result<Option<Sample>, String> {
    Err("Telemetry needs Windows.".into())
}
