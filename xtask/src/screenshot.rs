//! Captures the screen while the app runs, with the tools each system has.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Starts the app, waits until it shows data, captures the screen into
/// `file`, and stops the app.
pub fn of_app(mut app: Command, file: &Path, wait: Duration) -> Result<(), String> {
    let _ = std::fs::remove_file(file);
    let mut child = app
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start the app: {e}"))?;
    std::thread::sleep(wait);
    let result = match child.try_wait() {
        Ok(Some(status)) => Err(format!("the app ended early with {status}")),
        _ => capture(file),
    };
    let _ = child.kill();
    let _ = child.wait();
    result?;
    if file.exists() {
        Ok(())
    } else {
        Err("the capture tool wrote no file".to_owned())
    }
}

#[cfg(target_os = "macos")]
fn capture(file: &Path) -> Result<(), String> {
    // Bring the app to the front first. A new process does not always get
    // the front when a script started it.
    let script = format!(
        "tell application \"System Events\" to set frontmost of (first process whose name is \"{}\") to true",
        crate::APP
    );
    let _ = Command::new("osascript").args(["-e", &script]).status();
    std::thread::sleep(Duration::from_millis(500));
    tool(Command::new("screencapture").arg("-x").arg(file))
}

#[cfg(target_os = "windows")]
fn capture(file: &Path) -> Result<(), String> {
    // Without DPI awareness, Windows gives the screen size in scaled pixels,
    // so at a scale of 125% the capture holds only the top-left 80%.
    let script = format!(
        "Add-Type -Name Dpi -Namespace User32 -MemberDefinition \
         '[DllImport(\"user32.dll\")] public static extern bool SetProcessDPIAware();'; \
         [User32.Dpi]::SetProcessDPIAware() | Out-Null; \
         Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; \
         $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height; \
         $g = [System.Drawing.Graphics]::FromImage($bmp); \
         $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); \
         $bmp.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png)",
        file.display().to_string().replace('\'', "''")
    );
    tool(Command::new("powershell").args(["-NoProfile", "-Command", &script]))
}

/// Linux and other X11 systems. In CI and in a container, run the command
/// below `xvfb-run`.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn capture(file: &Path) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() {
        return Err("DISPLAY is not set; run below xvfb-run".to_owned());
    }
    // ImageMagick first, then two common desktop tools.
    let attempts: [(&str, &[&str]); 3] = [
        ("import", &["-window", "root"]),
        ("scrot", &["--overwrite"]),
        ("gnome-screenshot", &["-f"]),
    ];
    let mut errors = Vec::new();
    for (program, args) in attempts {
        match tool(Command::new(program).args(args).arg(file)) {
            Ok(()) => return Ok(()),
            Err(error) => errors.push(error),
        }
    }
    Err(errors.join("; "))
}

fn tool(command: &mut Command) -> Result<(), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    match command.stdin(Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} ended with {status}")),
        Err(error) => Err(format!("cannot start {program}: {error}")),
    }
}
