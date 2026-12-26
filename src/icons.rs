//! Extracts an .exe's icon as an image, and lists processes that own a visible window.

use eframe::egui::ColorImage;
use std::{collections::HashSet, path::Path};

#[cfg(windows)]
pub use windows::{load, windowed_pids};

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{ffi::c_void, mem, os::windows::ffi::OsStrExt, ptr};

    type Handle = *mut c_void;

    #[repr(C)]
    struct IconInfo { is_icon: i32, x: u32, y: u32, mask: Handle, color: Handle }

    #[repr(C)]
    struct BitmapHeader {
        size: u32, width: i32, height: i32, planes: u16, bits: u16,
        compression: u32, image_size: u32, ppm_x: i32, ppm_y: i32, used: u32, important: u32,
        colors: [u32; 4],
    }

    #[link(name = "user32")]
    extern "system" {
        fn PrivateExtractIconsW(file: *const u16, index: i32, cx: i32, cy: i32, icons: *mut Handle, ids: *mut u32, count: u32, flags: u32) -> u32;
        fn GetIconInfo(icon: Handle, info: *mut IconInfo) -> i32;
        fn DestroyIcon(icon: Handle) -> i32;
        fn GetDC(window: Handle) -> Handle;
        fn ReleaseDC(window: Handle, dc: Handle) -> i32;
        fn EnumWindows(callback: unsafe extern "system" fn(Handle, isize) -> i32, data: isize) -> i32;
        fn IsWindowVisible(window: Handle) -> i32;
        fn GetWindowTextLengthW(window: Handle) -> i32;
        fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn GetDIBits(dc: Handle, bitmap: Handle, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapHeader, usage: u32) -> i32;
        fn DeleteObject(object: Handle) -> i32;
    }

    const SIZE: usize = 64;

    pub fn load(path: &Path) -> Option<ColorImage> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: every handle is checked and released; the pixel buffer and header
        // match the 64x64 32-bit bitmap requested from GetDIBits.
        unsafe {
            let mut icon: Handle = ptr::null_mut();
            let found = PrivateExtractIconsW(wide.as_ptr(), 0, SIZE as i32, SIZE as i32, &mut icon, ptr::null_mut(), 1, 0);
            if found == 0 || found == u32::MAX || icon.is_null() {
                return None;
            }
            let mut info: IconInfo = mem::zeroed();
            if GetIconInfo(icon, &mut info) == 0 {
                DestroyIcon(icon);
                return None;
            }
            let mut header: BitmapHeader = mem::zeroed();
            header.size = 40;
            header.width = SIZE as i32;
            header.height = -(SIZE as i32); // top-down rows
            header.planes = 1;
            header.bits = 32;
            let mut pixels = vec![0u8; SIZE * SIZE * 4];
            let dc = GetDC(ptr::null_mut());
            let lines = if info.color.is_null() {
                0
            } else {
                GetDIBits(dc, info.color, 0, SIZE as u32, pixels.as_mut_ptr(), &mut header, 0)
            };
            ReleaseDC(ptr::null_mut(), dc);
            DeleteObject(info.color);
            DeleteObject(info.mask);
            DestroyIcon(icon);
            if lines != SIZE as i32 {
                return None;
            }
            let opaque = pixels.chunks_exact(4).all(|p| p[3] == 0); // old icons without alpha
            for p in pixels.chunks_exact_mut(4) {
                p.swap(0, 2); // BGRA to RGBA
                if opaque {
                    p[3] = 255;
                }
            }
            Some(ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &pixels))
        }
    }

    unsafe extern "system" fn collect(window: Handle, data: isize) -> i32 {
        if IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            (*(data as *mut HashSet<u32>)).insert(pid);
        }
        1
    }

    pub fn windowed_pids() -> HashSet<u32> {
        let mut pids = HashSet::new();
        // SAFETY: the set outlives the synchronous enumeration.
        unsafe { EnumWindows(collect, &mut pids as *mut _ as isize) };
        pids
    }
}

#[cfg(not(windows))]
pub fn load(_: &Path) -> Option<ColorImage> { None }
#[cfg(not(windows))]
pub fn windowed_pids() -> HashSet<u32> { HashSet::new() }
