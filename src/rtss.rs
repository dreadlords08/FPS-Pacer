//! Writes the frame rate limit into RTSS profiles.
//!
//! RTSS ships `RTSSHooks64.dll` with functions for editing profiles (the RTSS SDK
//! "profile interface"). It is loaded from the RTSS install folder into this app
//! only; nothing is copied, and nothing is put into a game by this app.

/// Writes `FramerateLimit` to the game's RTSS profile (0 = no cap) and verifies it.
#[cfg(windows)]
pub fn set_limit(exe_name: &str, fps: u32) -> Result<(), String> {
    win::set_limit(exe_name, fps)
}

#[cfg(not(windows))]
pub fn set_limit(_exe_name: &str, _fps: u32) -> Result<(), String> {
    Err("RTSS is only available on Windows.".into())
}

#[cfg(windows)]
mod win {
    use std::{ffi::{c_void, CString, OsString}, os::windows::ffi::{OsStrExt, OsStringExt}, path::PathBuf, sync::OnceLock};

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(path: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: isize, subkey: *const u16, value: *const u16, flags: u32,
            kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }

    /// Signatures from RTSSProfileInterface in the RTSS SDK.
    struct Api {
        load: unsafe extern "C" fn(*const u8),
        save: unsafe extern "C" fn(*const u8),
        get: unsafe extern "C" fn(*const u8, *mut u8, u32) -> i32,
        set: unsafe extern "C" fn(*const u8, *mut u8, u32) -> i32,
        update: unsafe extern "C" fn(),
    }

    const PROPERTY: &[u8] = b"FramerateLimit\0";

    fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// The RTSS install folder, from the registry, else the default location.
    fn install_dir() -> Option<PathBuf> {
        const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
        const RRF_RT_REG_SZ: u32 = 0x2;
        let mut buffer = [0u16; 520];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the buffer and its size in bytes match, and the strings are terminated.
        let status = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, wide(r"SOFTWARE\WOW6432Node\Unwinder\RTSS").as_ptr(),
                wide("InstallDir").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(), &mut size)
        };
        if status == 0 {
            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            return Some(PathBuf::from(OsString::from_wide(&buffer[..len])));
        }
        std::env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("RivaTuner Statistics Server"))
    }

    fn load() -> Result<Api, String> {
        let path = install_dir().map(|d| d.join("RTSSHooks64.dll")).filter(|p| p.is_file())
            .ok_or("RTSS was not found. Install RivaTuner Statistics Server.")?;
        // SAFETY: the full path points at the DLL inside the RTSS folder, and each
        // function is cast to the signature the RTSS SDK declares for that export.
        unsafe {
            let module = LoadLibraryW(wide(&path).as_ptr());
            if module.is_null() {
                return Err(format!("Could not load {}.", path.display()));
            }
            macro_rules! export {
                ($name:literal) => {{
                    let address = GetProcAddress(module, concat!($name, "\0").as_ptr());
                    if address.is_null() {
                        return Err(concat!("This RTSS version lacks ", $name, ". Update RTSS.").to_string());
                    }
                    std::mem::transmute(address)
                }};
            }
            Ok(Api {
                load: export!("LoadProfile"),
                save: export!("SaveProfile"),
                get: export!("GetProfileProperty"),
                set: export!("SetProfileProperty"),
                update: export!("UpdateProfiles"),
            })
        }
    }

    pub fn set_limit(exe_name: &str, fps: u32) -> Result<(), String> {
        static API: OnceLock<Api> = OnceLock::new();
        // A failure is not remembered, so installing RTSS later works without a restart.
        let api = match API.get() {
            Some(api) => api,
            None => {
                let loaded = load()?;
                API.get_or_init(|| loaded)
            }
        };
        let profile = CString::new(exe_name).map_err(|_| "Invalid executable name.")?;
        let profile = profile.as_ptr().cast::<u8>();
        let mut value = fps;
        let mut saved = u32::MAX;
        // SAFETY: the strings are terminated and each property buffer is 4 bytes, as stated.
        // These calls share state inside the DLL; only the UI thread makes them.
        unsafe {
            (api.load)(profile);
            if (api.set)(PROPERTY.as_ptr(), (&mut value as *mut u32).cast(), 4) == 0 {
                return Err("RTSS did not accept the value.".into());
            }
            (api.save)(profile);
            (api.update)();
            // Read it back from disk: saving reports nothing if it fails.
            (api.load)(profile);
            (api.get)(PROPERTY.as_ptr(), (&mut saved as *mut u32).cast(), 4);
        }
        if saved != fps {
            return Err("RTSS did not save the value. Try running this app as administrator.".into());
        }
        Ok(())
    }
}
