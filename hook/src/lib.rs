//! Injected into the game: waits before each present call to hold the FPS limit.
#![cfg(windows)]
#[path = "../../src/shared.rs"]
mod shared;

use retour::RawDetour;
use shared::Shared;
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{s, w, Interface, HRESULT, PCWSTR};
use windows::Win32::Foundation::{BOOL, HMODULE, INVALID_HANDLE_VALUE};
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*, Dxgi::*};
use windows::Win32::System::{LibraryLoader::*, Memory::*, SystemInformation::GetTickCount};
use windows::Win32::UI::WindowsAndMessaging::*;

static SHARED: OnceLock<usize> = OnceLock::new();
static PRESENT: AtomicUsize = AtomicUsize::new(0);
static PRESENT1: AtomicUsize = AtomicUsize::new(0);
static SWAP: AtomicUsize = AtomicUsize::new(0);

struct Clock { next: Instant, last: Instant, window: Instant, frames: u32 }
static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);
thread_local!(static DEPTH: Cell<u32> = const { Cell::new(0) });

/// Runs `call` with pacing, only for the outermost present (Present may call Present1).
fn paced<T>(api: u32, call: impl FnOnce() -> T) -> T {
    let depth = DEPTH.get();
    if depth == 0 { pace(api); }
    DEPTH.set(depth + 1);
    let result = call();
    DEPTH.set(depth);
    result
}

fn pace(api: u32) {
    let Some(&address) = SHARED.get() else { return };
    // SAFETY: the view stays mapped for the life of the process.
    let shared = unsafe { &*(address as *const Shared) };
    let Ok(mut guard) = CLOCK.lock() else { return };
    let now = Instant::now();
    let c = guard.get_or_insert(Clock { next: now, last: now, window: now, frames: 0 });
    let limit = shared.limit.load(Relaxed);
    if limit > 0 {
        let step = Duration::from_secs_f64(1.0 / limit as f64);
        // Sleep most of the wait, spin the last millisecond for accuracy.
        if let Some(left) = c.next.checked_duration_since(now) {
            if left > Duration::from_millis(1) { std::thread::sleep(left - Duration::from_millis(1)); }
            while Instant::now() < c.next { std::hint::spin_loop(); }
        }
        // After a stall, restart the schedule instead of bursting to catch up.
        let after = Instant::now();
        c.next = if after > c.next + step { after + step } else { c.next + step };
    }
    let end = Instant::now();
    shared.frametime_us.store((end - c.last).as_micros() as u32, Relaxed);
    c.last = end;
    c.frames += 1;
    let span = (end - c.window).as_secs_f32();
    if span >= 0.5 {
        shared.fps_x10.store((c.frames as f32 * 10.0 / span) as u32, Relaxed);
        c.window = end;
        c.frames = 0;
    }
    shared.api.store(api, Relaxed);
    shared.tick.store(unsafe { GetTickCount() }, Relaxed);
}

type Present = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type Present1 = unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> HRESULT;
type Swap = unsafe extern "system" fn(*mut c_void) -> BOOL;

unsafe fn dxgi_api(chain: *mut c_void) -> u32 {
    let is11 = IDXGISwapChain::from_raw_borrowed(&chain)
        .is_some_and(|c| c.GetDevice::<ID3D11Device>().is_ok());
    if is11 { 11 } else { 12 }
}

unsafe extern "system" fn present(chain: *mut c_void, sync: u32, flags: u32) -> HRESULT {
    let original: Present = std::mem::transmute(PRESENT.load(Relaxed));
    if flags & 1 != 0 { return original(chain, sync, flags); } // DXGI_PRESENT_TEST
    paced(dxgi_api(chain), || original(chain, sync, flags))
}

unsafe extern "system" fn present1(chain: *mut c_void, sync: u32, flags: u32, p: *const c_void) -> HRESULT {
    let original: Present1 = std::mem::transmute(PRESENT1.load(Relaxed));
    if flags & 1 != 0 { return original(chain, sync, flags, p); }
    paced(dxgi_api(chain), || original(chain, sync, flags, p))
}

unsafe extern "system" fn swap_buffers(dc: *mut c_void) -> BOOL {
    let original: Swap = std::mem::transmute(SWAP.load(Relaxed));
    paced(1, || original(dc))
}

unsafe fn hook(target: *const (), replacement: *const (), slot: &AtomicUsize) {
    if let Ok(detour) = RawDetour::new(target, replacement) {
        slot.store(detour.trampoline() as *const () as usize, Relaxed);
        if detour.enable().is_ok() { std::mem::forget(detour); }
    }
}

/// Creates a throwaway swap chain to find the addresses of Present and Present1.
unsafe fn hook_dxgi() -> windows::core::Result<()> {
    let window = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("pacer"), WS_OVERLAPPED,
        0, 0, 8, 8, None, None, None, None)?;
    let desc = DXGI_SWAP_CHAIN_DESC {
        BufferDesc: DXGI_MODE_DESC { Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: window,
        Windowed: true.into(),
        ..Default::default()
    };
    let mut chain: Option<IDXGISwapChain> = None;
    let made = D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(),
        D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&desc), Some(&mut chain),
        None, None, None);
    if let (Ok(()), Some(chain)) = (&made, &chain) {
        hook(chain.vtable().Present as *const (), present as *const (), &PRESENT);
        if let Ok(one) = chain.cast::<IDXGISwapChain1>() {
            hook(one.vtable().Present1 as *const (), present1 as *const (), &PRESENT1);
        }
    }
    let _ = DestroyWindow(window);
    made
}

unsafe fn start() {
    let mut path = [0u16; 1024];
    let len = GetModuleFileNameW(None, &mut path) as usize;
    let full = String::from_utf16_lossy(&path[..len]);
    let name = shared::name(full.rsplit('\\').next().unwrap_or(""));
    let size = std::mem::size_of::<Shared>();
    let Ok(map) = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0,
        size as u32, PCWSTR(name.as_ptr())) else { return };
    let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size);
    if view.Value.is_null() { return; }
    let _ = SHARED.set(view.Value as usize);
    let _ = hook_dxgi();
    if let Ok(gl) = GetModuleHandleW(w!("opengl32.dll")) {
        if let Some(f) = GetProcAddress(gl, s!("wglSwapBuffers")) {
            hook(f as *const (), swap_buffers as *const (), &SWAP);
        }
    }
}

#[no_mangle]
extern "system" fn DllMain(_: HMODULE, reason: u32, _: *mut c_void) -> BOOL {
    // Hooking must not happen under the loader lock, so it runs on its own thread.
    if reason == 1 { std::thread::spawn(|| unsafe { start() }); }
    true.into()
}
