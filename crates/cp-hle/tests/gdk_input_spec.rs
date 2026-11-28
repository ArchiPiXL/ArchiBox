//! Tests for full `GameInput` buttons/haptics (`INP-01`) and offline `XUser`/`XGameSave` (`GDK-01`).

use cp_hle::{
    BTN_DPAD_UP, BTN_L3, BTN_R3, BTN_VIEW, DualSenseReport, HapticState, InputMapper, VirtualFs,
    XGameSaveStore, XUserProfile,
};

#[test]
fn input_mapper_supports_dpad_l3_r3_view_and_clamped_haptics() {
    let mut mapper = InputMapper::new();
    mapper.set_dualsense(DualSenseReport {
        buttons: BTN_DPAD_UP | BTN_L3 | BTN_R3 | BTN_VIEW,
        ..DualSenseReport::default()
    });
    let state = mapper.poll_gamepad();
    assert_eq!(state.buttons, BTN_DPAD_UP | BTN_L3 | BTN_R3 | BTN_VIEW);

    mapper.set_haptics(HapticState {
        left_motor: 1.5,
        right_motor: -0.2,
        left_trigger: 0.4,
        right_trigger: 0.8,
    });
    assert_eq!(
        mapper.haptics(),
        HapticState {
            left_motor: 1.0,
            right_motor: 0.0,
            left_trigger: 0.4,
            right_trigger: 0.8,
        }
    );
}

#[test]
fn gdk_offline_xuser_and_xgamesave_persist_blobs_on_disk() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("cp_hle_gdk_{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    let vfs = VirtualFs::new(root.clone(), root.clone(), root.clone());
    let store = XGameSaveStore::new(vfs, XUserProfile::offline_default());
    assert_eq!(store.profile().gamertag, "ArchiPlayer");

    store.write_blob("slot0", "world.sav", b"GTA6_SAVE_V1")?;
    store.write_blob("slot0", "meta.json", b"{\"chapter\":1}")?;
    assert_eq!(store.read_blob("slot0", "world.sav")?, b"GTA6_SAVE_V1");
    assert_eq!(
        store.list_blobs("slot0")?,
        vec![String::from("meta.json"), String::from("world.sav")]
    );
    assert!(store.write_blob("../escape", "bad", b"x").is_err());
    assert!(store.delete_blob("slot0", "meta.json")?);
    assert!(!store.delete_blob("slot0", "meta.json")?);

    std::fs::remove_dir_all(&root)?;
    Ok(())
}
