//! TDD specs for `cp_vk_sys::window` and `cp_vk_sys::input_bridge`.

use cp_hle::{BTN_A, GamepadState, HostKey};
use cp_vk_sys::input_bridge::{format_hud_title, map_mouse_button, map_winit_key};
use cp_vk_sys::window::WindowConfig;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

#[test]
fn default_window_config_targets_720p_unlimited_frames() {
    let cfg = WindowConfig::default();
    assert_eq!(cfg.width, 1280);
    assert_eq!(cfg.height, 720);
    assert_eq!(cfg.max_frames, None);
    assert!(cfg.title.contains("Vulkan"));

    let rt = cp_config::RuntimeConfig::linux_nvidia_ada_30g();
    let upscaled = WindowConfig::from_runtime_config(&rt, 60);
    assert_eq!(upscaled.width, 3840);
    assert_eq!(upscaled.height, 2160);
    assert!(upscaled.title.contains("Quality"));
    assert!(upscaled.title.contains("2560x1440->3840x2160"));
}

#[test]
fn maps_winit_keys_mouse_and_formats_live_hud_title() {
    assert_eq!(map_winit_key(KeyCode::KeyW), Some(HostKey::W));
    assert_eq!(map_winit_key(KeyCode::Space), Some(HostKey::Space));
    assert_eq!(map_winit_key(KeyCode::Escape), Some(HostKey::Escape));
    assert_eq!(map_winit_key(KeyCode::F12), None);
    assert_eq!(map_mouse_button(MouseButton::Left), Some(HostKey::MouseLeft));
    assert_eq!(map_mouse_button(MouseButton::Middle), None);

    let pad = GamepadState {
        buttons: BTN_A,
        left_x: -1.0,
        left_y: 1.0,
        ..GamepadState::default()
    };
    let hud = format_hud_title("ArchiBox", 144.0, 7.25, pad);
    assert!(hud.contains("144 FPS"));
    assert!(hud.contains("p99 7.25ms"));
    assert!(hud.contains("L(-1.0,1.0)"));
    assert!(hud.contains("BTN:0x01"));
}
