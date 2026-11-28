//! TDD specs for pure `GameInput` HLE state machine (`cp-hle::input`).

use cp_hle::{
    BTN_A, BTN_B, BTN_LB, BTN_MENU, BTN_RB, BTN_X, BTN_Y, DualSenseReport, GamepadState, HostKey,
    InputMapper,
};

#[test]
fn maps_wasd_mouse_and_buttons_into_xbox_gamepad_state() {
    let mut mapper = InputMapper::new();
    mapper.set_key(HostKey::W, true);
    mapper.set_key(HostKey::A, true);
    mapper.set_key(HostKey::Space, true);
    mapper.set_key(HostKey::Shift, true);
    mapper.set_key(HostKey::Escape, true);
    mapper.set_key(HostKey::MouseLeft, true);
    mapper.set_key(HostKey::MouseRight, true);
    mapper.add_mouse_delta(0.5, -0.25);

    let state: GamepadState = mapper.poll_gamepad();
    assert_eq!(state.buttons, BTN_A | BTN_LB | BTN_MENU);
    assert!((state.left_x + 1.0).abs() < f32::EPSILON);
    assert!((state.left_y - 1.0).abs() < f32::EPSILON);
    assert!((state.right_x - 0.5).abs() < f32::EPSILON);
    assert!((state.right_y + 0.25).abs() < f32::EPSILON);
    assert!((state.left_trigger - 1.0).abs() < f32::EPSILON);
    assert!((state.right_trigger - 1.0).abs() < f32::EPSILON);

    // Mouse delta is consumed on poll; releasing keys clears axes and buttons.
    mapper.set_key(HostKey::W, false);
    mapper.set_key(HostKey::D, true);
    mapper.set_key(HostKey::S, true);
    let next = mapper.poll_gamepad();
    assert!((next.right_x).abs() < f32::EPSILON);
    assert!((next.left_x).abs() < f32::EPSILON);
    assert!((next.left_y + 1.0).abs() < f32::EPSILON);
}

#[test]
fn maps_dualsense_report_with_deadzone_and_all_face_buttons() {
    assert_eq!(
        [BTN_A, BTN_B, BTN_X, BTN_Y, BTN_MENU, BTN_LB, BTN_RB],
        [1, 2, 4, 8, 16, 32, 64]
    );
    let mut mapper = InputMapper::new();
    mapper.set_dualsense(DualSenseReport {
        buttons: BTN_A | BTN_B | BTN_X | BTN_Y | BTN_MENU | BTN_LB | BTN_RB,
        left_stick: [0.02, 0.75],
        right_stick: [-0.9, 0.08],
        triggers: [0.4, 0.85],
    });

    let state: GamepadState = mapper.poll_gamepad();
    assert_eq!(
        state.buttons,
        BTN_A | BTN_B | BTN_X | BTN_Y | BTN_MENU | BTN_LB | BTN_RB
    );
    assert!((state.left_x).abs() < f32::EPSILON);
    assert!((state.left_y - 0.75).abs() < f32::EPSILON);
    assert!((state.right_x + 0.9).abs() < f32::EPSILON);
    // Exact deadzone threshold (0.08) must pass through untouched (kills `<` -> `<=`).
    assert!((state.right_y - 0.08).abs() < f32::EPSILON);
    assert!((state.left_trigger - 0.4).abs() < f32::EPSILON);
    assert!((state.right_trigger - 0.85).abs() < f32::EPSILON);

    // Equal-magnitude tie-breaker picks DualSense (`b`) over keyboard (`a`) (kills `>` -> `>=`).
    mapper.set_key(HostKey::D, true);
    mapper.set_dualsense(DualSenseReport {
        buttons: 0,
        left_stick: [-1.0, 0.0],
        right_stick: [0.0, 0.0],
        triggers: [0.0, 0.0],
    });
    let tied = mapper.poll_gamepad();
    assert!((tied.left_x - 1.0).abs() < f32::EPSILON);
}
