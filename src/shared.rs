//! Memory block shared by the app and the hook DLL, one per game exe name.
use std::sync::atomic::AtomicU32;

#[repr(C)]
pub struct Shared {
    pub limit: AtomicU32,
    pub frametime_us: AtomicU32,
    pub fps_x10: AtomicU32,
    pub api: AtomicU32,
    pub tick: AtomicU32,
}

pub fn name(exe: &str) -> Vec<u16> {
    format!("Local\\FpsPacer_{}", exe.to_lowercase()).encode_utf16().chain([0]).collect()
}
