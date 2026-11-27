//! Pure `winit` -> `cp-hle::InputMapper` translation and live HUD title formatting.

use cp_hle::{GamepadState, HostKey};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// Translates a `winit` physical key code into a `cp-hle` [`HostKey`].
#[must_use]
pub const fn map_winit_key(code: KeyCode) -> Option<HostKey> {
    match code {
        KeyCode::KeyW => Some(HostKey::W),
        KeyCode::KeyA => Some(HostKey::A),
        KeyCode::KeyS => Some(HostKey::S),
        KeyCode::KeyD => Some(HostKey::D),
        KeyCode::Space => Some(HostKey::Space),
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Some(HostKey::Shift),
        KeyCode::Escape => Some(HostKey::Escape),
        _ => None,
    }
}

/// Translates a `winit` mouse button into a `cp-hle` [`HostKey`].
#[must_use]
pub const fn map_mouse_button(button: MouseButton) -> Option<HostKey> {
    match button {
        MouseButton::Left => Some(HostKey::MouseLeft),
        MouseButton::Right => Some(HostKey::MouseRight),
        _ => None,
    }
}

/// Formats the live window title bar with FPS, `p99` frame time, and `GameInput` telemetry.
#[must_use]
pub fn format_hud_title(base: &str, fps: f64, p99_ms: f32, pad: GamepadState) -> String {
    format!(
        "{base} | {fps:.0} FPS | p99 {p99_ms:.2}ms | L({:.1},{:.1}) BTN:0x{:02X}",
        pad.left_x, pad.left_y, pad.buttons
    )
}
