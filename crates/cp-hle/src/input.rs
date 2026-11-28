//! Pure `GameInput` HLE state machine mapping Linux keyboard/mouse and `DualSense`
//! controller reports into Xbox `GameInput` gamepad state.

use std::collections::BTreeSet;

/// Xbox `GameInput` `A` button bit (also `DualSense` Cross).
pub const BTN_A: u32 = 1;
/// Xbox `GameInput` `B` button bit (also `DualSense` Circle).
pub const BTN_B: u32 = 1 << 1;
/// Xbox `GameInput` `X` button bit (also `DualSense` Square).
pub const BTN_X: u32 = 1 << 2;
/// Xbox `GameInput` `Y` button bit (also `DualSense` Triangle).
pub const BTN_Y: u32 = 1 << 3;
/// Xbox `GameInput` Menu (Start) button bit (also `DualSense` Options).
pub const BTN_MENU: u32 = 1 << 4;
/// Xbox `GameInput` Left Bumper (`LB`) button bit (also `DualSense` L1).
pub const BTN_LB: u32 = 1 << 5;
/// Xbox `GameInput` Right Bumper (`RB`) button bit (also `DualSense` R1).
pub const BTN_RB: u32 = 1 << 6;
/// Xbox `GameInput` View (Back/Share) button bit.
pub const BTN_VIEW: u32 = 1 << 7;
/// Xbox `GameInput` D-pad Up bit.
pub const BTN_DPAD_UP: u32 = 1 << 8;
/// Xbox `GameInput` D-pad Down bit.
pub const BTN_DPAD_DOWN: u32 = 1 << 9;
/// Xbox `GameInput` D-pad Left bit.
pub const BTN_DPAD_LEFT: u32 = 1 << 10;
/// Xbox `GameInput` D-pad Right bit.
pub const BTN_DPAD_RIGHT: u32 = 1 << 11;
/// Xbox `GameInput` Left Thumbstick click (`L3`).
pub const BTN_L3: u32 = 1 << 12;
/// Xbox `GameInput` Right Thumbstick click (`R3`).
pub const BTN_R3: u32 = 1 << 13;

/// Xbox `GameInput` impulse-trigger and rumble haptic motor levels (`[0.0, 1.0]`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HapticState {
    /// Low-frequency left grip motor.
    pub left_motor: f32,
    /// High-frequency right grip motor.
    pub right_motor: f32,
    /// Left impulse trigger motor.
    pub left_trigger: f32,
    /// Right impulse trigger motor.
    pub right_trigger: f32,
}

const STICK_DEADZONE: f32 = 0.08;

/// Normalized Xbox `GameInput` gamepad snapshot returned to the guest title.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GamepadState {
    /// Bitmask of `BTN_*` flags currently pressed.
    pub buttons: u32,
    /// Left thumbstick horizontal axis in `[-1.0, 1.0]`.
    pub left_x: f32,
    /// Left thumbstick vertical axis in `[-1.0, 1.0]`.
    pub left_y: f32,
    /// Right thumbstick horizontal axis in `[-1.0, 1.0]`.
    pub right_x: f32,
    /// Right thumbstick vertical axis in `[-1.0, 1.0]`.
    pub right_y: f32,
    /// Left trigger pressure in `[0.0, 1.0]`.
    pub left_trigger: f32,
    /// Right trigger pressure in `[0.0, 1.0]`.
    pub right_trigger: f32,
}

/// Host keyboard and mouse inputs mapped into virtual Xbox gamepad controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HostKey {
    /// Forward (`left_y = +1.0`).
    W,
    /// Left (`left_x = -1.0`).
    A,
    /// Backward (`left_y = -1.0`).
    S,
    /// Right (`left_x = +1.0`).
    D,
    /// Jump / confirm (`BTN_A`).
    Space,
    /// Sprint / modifier (`BTN_LB`).
    Shift,
    /// Pause / menu (`BTN_MENU`).
    Escape,
    /// Fire / primary action (`right_trigger = 1.0`).
    MouseLeft,
    /// Aim / secondary action (`left_trigger = 1.0`).
    MouseRight,
}

/// Normalized Linux `evdev` / `DualSense` controller input frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DualSenseReport {
    /// Normalized `BTN_*` button bitmask (Cross=`BTN_A`, Circle=`BTN_B`, etc.).
    pub buttons: u32,
    /// Left stick X/Y in `[-1.0, 1.0]`.
    pub left_stick: [f32; 2],
    /// Right stick X/Y in `[-1.0, 1.0]`.
    pub right_stick: [f32; 2],
    /// L2/R2 analog triggers in `[0.0, 1.0]`.
    pub triggers: [f32; 2],
}

/// Stateful pure `GameInput` mapper combining keyboard/mouse and `DualSense` inputs.
#[derive(Debug, Clone, Default)]
pub struct InputMapper {
    pressed: BTreeSet<HostKey>,
    mouse_dx: f32,
    mouse_dy: f32,
    dualsense: Option<DualSenseReport>,
    haptics: HapticState,
}

impl InputMapper {
    /// Creates an idle input mapper with no keys pressed and no controller attached.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets controller rumble and impulse-trigger motor intensities (clamped to `[0.0, 1.0]`).
    pub fn set_haptics(&mut self, haptics: HapticState) {
        self.haptics = HapticState {
            left_motor: haptics.left_motor.clamp(0.0, 1.0),
            right_motor: haptics.right_motor.clamp(0.0, 1.0),
            left_trigger: haptics.left_trigger.clamp(0.0, 1.0),
            right_trigger: haptics.right_trigger.clamp(0.0, 1.0),
        };
    }

    /// Returns the current controller haptic motor intensities.
    #[must_use]
    pub const fn haptics(&self) -> HapticState {
        self.haptics
    }

    /// Updates the pressed state of a host keyboard or mouse button.
    pub fn set_key(&mut self, key: HostKey, down: bool) {
        if down {
            self.pressed.insert(key);
        } else {
            self.pressed.remove(&key);
        }
    }

    /// Accumulates relative mouse look deltas for the next `poll_gamepad` frame.
    pub fn add_mouse_delta(&mut self, dx: f32, dy: f32) {
        self.mouse_dx += dx;
        self.mouse_dy += dy;
    }

    /// Stores the latest `DualSense` report from the host input layer.
    pub fn set_dualsense(&mut self, report: DualSenseReport) {
        self.dualsense = Some(report);
    }

    /// Produces a unified `GamepadState` snapshot and consumes accumulated mouse deltas.
    #[must_use]
    pub fn poll_gamepad(&mut self) -> GamepadState {
        let mut state = self.keyboard_mouse_state();
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
        if let Some(ds) = self.dualsense {
            merge_dualsense(&mut state, ds);
        }
        state
    }

    fn keyboard_mouse_state(&self) -> GamepadState {
        let has = |k: HostKey| self.pressed.contains(&k);
        let mut buttons = 0_u32;
        if has(HostKey::Space) {
            buttons |= BTN_A;
        }
        if has(HostKey::Shift) {
            buttons |= BTN_LB;
        }
        if has(HostKey::Escape) {
            buttons |= BTN_MENU;
        }
        GamepadState {
            buttons,
            left_x: axis_pair(has(HostKey::D), has(HostKey::A)),
            left_y: axis_pair(has(HostKey::W), has(HostKey::S)),
            right_x: self.mouse_dx.clamp(-1.0, 1.0),
            right_y: self.mouse_dy.clamp(-1.0, 1.0),
            left_trigger: if has(HostKey::MouseRight) { 1.0 } else { 0.0 },
            right_trigger: if has(HostKey::MouseLeft) { 1.0 } else { 0.0 },
        }
    }
}

fn axis_pair(pos: bool, neg: bool) -> f32 {
    f32::from(i8::from(pos) - i8::from(neg))
}

fn apply_deadzone(v: f32) -> f32 {
    let clamped = v.clamp(-1.0, 1.0);
    if clamped.abs() < STICK_DEADZONE {
        0.0
    } else {
        clamped
    }
}

fn pick_stronger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
}

fn merge_dualsense(dst: &mut GamepadState, ds: DualSenseReport) {
    dst.buttons |= ds.buttons;
    dst.left_x = pick_stronger(dst.left_x, apply_deadzone(ds.left_stick[0]));
    dst.left_y = pick_stronger(dst.left_y, apply_deadzone(ds.left_stick[1]));
    dst.right_x = pick_stronger(dst.right_x, apply_deadzone(ds.right_stick[0]));
    dst.right_y = pick_stronger(dst.right_y, apply_deadzone(ds.right_stick[1]));
    dst.left_trigger = dst.left_trigger.max(ds.triggers[0].clamp(0.0, 1.0));
    dst.right_trigger = dst.right_trigger.max(ds.triggers[1].clamp(0.0, 1.0));
}
