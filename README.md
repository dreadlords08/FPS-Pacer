# FPS Pacer (Rust)
<img width="1919" height="1000" alt="image" src="https://github.com/user-attachments/assets/4b850963-8356-4eba-aa17-a1b338cf8274" />

FPS Pacer is basically a GUI for RTSS (RivaTuner Statistics Server): pick a game, choose an FPS limit, and RTSS does the actual frame limiting.

This is a just-for-fun project, built entirely with Claude AI.

## Downloads

You need both of these:

1. **RTSS** (RivaTuner Statistics Server): [official download on Guru3D](https://www.guru3d.com/download/rtss-rivatuner-statistics-server-download). Install it and keep it running.
2. **rtss-cli** v1.0.0: [download from GitHub](https://github.com/xanderfrangos/rtss-cli/releases/tag/v1.0.0). Put `rtss-cli.exe` in the same folder as the app.

## Important requirements

- Windows 10/11 x64
- RivaTuner Statistics Server (RTSS) installed and running
- `rtss-cli.exe` beside `recelix-fps-pacer.exe` or in `PATH`
- Rust toolchain only if building from source

RTSS is the component that hooks the game's presentation path and applies the cap. Keep RTSS running while playing. Compatibility depends on the game, graphics API, RTSS detection level, and anti-cheat policy. Do not use injection-based tools in games whose rules prohibit them.

## Build on Windows

Install Rust from https://rustup.rs, then open PowerShell in this folder:

```powershell
rustup update stable
rustup target add x86_64-pc-windows-msvc
cargo build --release
```

Executable output:
`target\\release\\recelix-fps-pacer.exe`

## RTSS CLI

The app applies a selected game's profile using:

```powershell
rtss-cli.exe property:set game.exe FramerateLimit 60
```

To remove the cap, it sets the value to `0`.

## Current scope

Included:
- Desktop UI with a pop-out window
- Live FPS, frametime graph and graphics API from RTSS
- CPU, GPU and RAM usage, plus GPU temperature
- Running-process picker and manual `.exe` picker
- Common FPS presets and custom integer FPS
- Apply / disable actions
- Always-on-top window toggle
- Per-game RTSS profile integration

Not included yet:
- System tray / start-with-Windows
- Built-in DirectX/Vulkan hook
- Standalone frame limiter without RTSS

This is a hobby prototype. Check that the limit really applies in your game before relying on it.
