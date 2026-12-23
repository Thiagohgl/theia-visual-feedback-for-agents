use image::RgbaImage;
use xcap::Monitor;

/// Hide the overlay before calling on Windows and Linux.
pub fn screen() -> Result<RgbaImage, String> {
    let display = cursor().and_then(|(x, y)| Monitor::from_point(x, y).ok());
    let monitor = match display {
        Some(monitor) => monitor,
        None => {
            // Wayland compositors may deliberately withhold the pointer location.
            let monitors = Monitor::all().map_err(|e| e.to_string())?;
            monitors
                .iter()
                .find(|m| m.is_primary().unwrap_or(false))
                .or_else(|| monitors.first())
                .cloned()
                .ok_or("No screen found.")?
        }
    };
    monitor
        .capture_image()
        .map_err(|e| format!("Screen capture failed. {e}"))
}

#[cfg(target_os = "windows")]
fn cursor() -> Option<(i32, i32)> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}

#[cfg(target_os = "linux")]
fn cursor() -> Option<(i32, i32)> {
    use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    let pointer = connection.query_pointer(root).ok()?.reply().ok()?;
    Some((pointer.root_x.into(), pointer.root_y.into()))
}
