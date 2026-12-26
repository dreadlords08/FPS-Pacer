//! Thin wrapper around rtss-cli.exe (https://github.com/xanderfrangos/rtss-cli).
//!
//! rtss-cli exits with code 0 even for unknown commands, and can print "OK"
//! without having saved anything, so every write is read back.

use std::process::Command;

fn run(cli: &str, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(cli);
    command.args(args);
    // rtss-cli is a console program: without this a console window flashes on every call.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let out = command
        .output()
        .map_err(|e| format!("Could not launch {cli}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{cli} failed ({})", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Writes `FramerateLimit` to the game's RTSS profile (0 = no cap) and verifies it.
pub fn set_limit(cli: &str, exe_name: &str, fps: u32) -> Result<(), String> {
    let value = fps.to_string();
    let reply = run(cli, &["property:set", exe_name, "FramerateLimit", &value])?;
    if reply != "OK" {
        return Err("rtss-cli did not accept the command.".into());
    }
    let saved = run(cli, &["property:get", exe_name, "FramerateLimit"])?;
    if saved.parse::<u32>() != Ok(fps) {
        return Err(format!(
            "RTSS did not save the value (read back \"{saved}\"). Try running this app as administrator."
        ));
    }
    Ok(())
}
