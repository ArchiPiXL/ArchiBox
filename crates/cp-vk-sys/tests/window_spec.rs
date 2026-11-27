//! TDD spec for `cp_vk_sys::window::WindowConfig`.

use cp_vk_sys::window::WindowConfig;

#[test]
fn default_window_config_targets_720p_unlimited_frames() {
    let cfg = WindowConfig::default();
    assert_eq!(cfg.width, 1280);
    assert_eq!(cfg.height, 720);
    assert_eq!(cfg.max_frames, None);
    assert!(cfg.title.contains("Vulkan"));
}
