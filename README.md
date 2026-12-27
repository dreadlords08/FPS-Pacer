# FPS Pacer (Rust)
<img width="1919" height="1000" alt="image" src="https://github.com/user-attachments/assets/4b850963-8356-4eba-aa17-a1b338cf8274" />

A small per-game FPS limiter with its own hook DLL. No RTSS needed.

Keep `recelix-fps-pacer.exe` and `pacer_hook.dll` in the same folder, start the game, then apply a limit.

- Windows 10/11 x64, 64-bit games only.
- Supports Direct3D 11, Direct3D 12 and OpenGL. No Vulkan or Direct3D 9.
- The limiter injects a DLL into the game. **Do not use it on online or anti-cheat protected games: you risk a ban.**

Build: `cargo build --release --workspace`, or run the "Build Windows EXE" GitHub Action.
