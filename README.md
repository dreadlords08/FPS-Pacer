# FPS Pacer (Rust)
<img width="1919" height="1000" alt="image" src="https://github.com/user-attachments/assets/4b850963-8356-4eba-aa17-a1b338cf8274" />

A Windows desktop GUI prototype for per-game FPS limits. It uses RTSS as the actual frame-limiting backend rather than pretending that a GUI timer can cap another process.

## Important requirements

- Windows 10/11 x64
- RivaTuner Statistics Server (RTSS) installed and running
- `rtss-cli.exe` available beside `Recelix-FPS-Pacer.exe` or in `PATH`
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

Install RTSS and obtain a compatible `rtss-cli.exe` build from:
https://github.com/xanderfrangos/rtss-cli

Put `rtss-cli.exe` beside the built app, or add its folder to PATH.

The app applies a selected game's profile using:

```powershell
rtss-cli.exe property:set game.exe FramerateLimit 60
```

To remove the cap, it sets the value to `0`.

## Current scope

Included:
- Dark desktop UI
- Running-process picker and manual `.exe` picker
- Common FPS presets and custom integer FPS
- Apply / disable actions
- Always-on-top window toggle
- Per-game RTSS profile integration

Not included yet:
- Live FPS telemetry or frametime graph
- System tray / start-with-Windows
- Built-in DirectX/Vulkan hook
- Standalone frame limiter without RTSS

This is a first prototype. Verify the RTSS CLI command against your installed RTSS version before relying on it in games.
