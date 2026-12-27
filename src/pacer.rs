//! Built-in frame limiter backend: injects pacer_hook.dll and talks to it through shared memory.
use crate::shared::Shared;
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;

pub struct Sample {
    pub fps: f32,
    pub frametime_ms: f32,
    pub api: &'static str,
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{s, w, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::{Diagnostics::Debug::WriteProcessMemory, LibraryLoader::*,
        Memory::*, SystemInformation::GetTickCount, Threading::*};

    /// Mappings are kept open for the life of the app.
    static VIEWS: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

    pub fn shared(exe: &str) -> Option<&'static Shared> {
        let mut guard = VIEWS.lock().ok()?;
        let views = guard.get_or_insert_with(HashMap::new);
        let key = exe.to_lowercase();
        if !views.contains_key(&key) {
            let name = crate::shared::name(exe);
            let size = std::mem::size_of::<Shared>();
            unsafe {
                let map = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0,
                    size as u32, PCWSTR(name.as_ptr())).ok()?;
                let view = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, size);
                if view.Value.is_null() { return None; }
                views.insert(key.clone(), view.Value as usize);
            }
        }
        // SAFETY: never unmapped, and all fields are atomics.
        Some(unsafe { &*(views[&key] as *const Shared) })
    }

    unsafe fn load_library(process: HANDLE, path: &[u16]) -> windows::core::Result<()> {
        let mut wow = BOOL(0);
        IsWow64Process(process, &mut wow)?;
        if wow.as_bool() {
            return Err(windows::core::Error::new(windows::core::HRESULT(-1), "32-bit games are not supported"));
        }
        let bytes = path.len() * 2;
        let remote = VirtualAllocEx(process, None, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if remote.is_null() { return Err(windows::core::Error::from_win32()); }
        WriteProcessMemory(process, remote, path.as_ptr().cast(), bytes, None)?;
        let kernel = GetModuleHandleW(w!("kernel32.dll"))?;
        let load = GetProcAddress(kernel, s!("LoadLibraryW")).ok_or_else(windows::core::Error::from_win32)?;
        let thread = CreateRemoteThread(process, None, 0,
            Some(std::mem::transmute(load)), Some(remote), 0, None)?;
        // Only free the path once the thread has finished reading it.
        if WaitForSingleObject(thread, 3000).0 == 0 {
            let _ = VirtualFreeEx(process, remote, 0, MEM_RELEASE);
        }
        let _ = CloseHandle(thread);
        Ok(())
    }

    /// Loading a DLL that is already loaded does nothing, so this is safe to repeat.
    pub fn inject(pid: u32) -> Result<(), String> {
        let dll = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pacer_hook.dll");
        if !dll.is_file() { return Err("pacer_hook.dll must be in the same folder as the app.".into()); }
        let path: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let access = PROCESS_CREATE_THREAD | PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION
                | PROCESS_VM_WRITE | PROCESS_VM_READ;
            let process = OpenProcess(access, false, pid)
                .map_err(|e| format!("Cannot open the game ({e}). Try running as administrator."))?;
            let result = load_library(process, &path).map_err(|e| format!("Injection failed: {e}"));
            let _ = CloseHandle(process);
            result
        }
    }

    pub fn now() -> u32 { unsafe { GetTickCount() } }
}

#[cfg(windows)]
pub use win::inject;

/// Sets the cap (0 = none) and injects the hook into every given process of the game.
pub fn set_limit(exe: &str, pids: &[u32], fps: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        let shared = win::shared(exe).ok_or("Could not create shared memory.")?;
        shared.limit.store(fps, Relaxed);
        if fps == 0 { return Ok(()); }
        if pids.is_empty() { return Err("Start the game first, then apply.".into()); }
        for &pid in pids { win::inject(pid)?; }
    }
    let _ = (exe, pids, fps);
    Ok(())
}

/// Live data from the hook. None until the game has presented a frame in the last 2 seconds.
pub fn read(exe: &str) -> Option<Sample> {
    #[cfg(windows)]
    {
        if exe.is_empty() { return None; }
        let s = win::shared(exe)?;
        let tick = s.tick.load(Relaxed);
        if tick == 0 || win::now().wrapping_sub(tick) > 2000 { return None; }
        let api = match s.api.load(Relaxed) { 1 => "OpenGL", 11 => "D3D11", 12 => "D3D12", _ => "?" };
        return Some(Sample {
            fps: s.fps_x10.load(Relaxed) as f32 / 10.0,
            frametime_ms: s.frametime_us.load(Relaxed) as f32 / 1000.0,
            api,
        });
    }
    #[allow(unreachable_code)]
    { let _ = (exe, Relaxed, HashMap::<u8, u8>::new(), Mutex::new(())); None }
}
