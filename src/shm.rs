//! Read-only, bounds-checked access to a named Windows shared memory block.

/// Reads the u32 at a byte offset, or None if out of bounds.
pub type ReadU32<'a> = dyn Fn(usize) -> Option<u32> + 'a;

/// Runs `use_view` on the block. Returns None if the block does not exist or cannot be opened.
#[cfg(windows)]
pub fn with_view<T>(name: &str, use_view: impl FnOnce(&ReadU32) -> T) -> Option<T> {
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
    }
    const FILE_MAP_READ: u32 = 4;

    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: the name is null-terminated, the view is read-only, every read is
    // bounds-checked against the mapped region, and both resources are released.
    unsafe {
        let map = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if map.is_null() {
            return None;
        }
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        if view.is_null() {
            CloseHandle(map);
            return None;
        }
        let mut info: MemoryInfo = std::mem::zeroed();
        let len = if VirtualQuery(view, &mut info, std::mem::size_of::<MemoryInfo>()) == 0 {
            0
        } else {
            info.region_size
        };
        let result = use_view(&|off: usize| {
            (off.checked_add(4)? <= len).then(|| std::ptr::read_unaligned(view.add(off) as *const u32))
        });
        UnmapViewOfFile(view);
        CloseHandle(map);
        Some(result)
    }
}

#[cfg(not(windows))]
pub fn with_view<T>(_name: &str, _use_view: impl FnOnce(&ReadU32) -> T) -> Option<T> {
    None
}
