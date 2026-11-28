//! TDD specs for `cp-patches` (atomic byte-verified renderer port patches).

use cp_patches::{BytePatch, PatchError, PatchRegistry};

#[test]
fn applies_verified_patches_and_leaves_image_untouched_on_mismatch() -> Result<(), PatchError> {
    let mut reg = PatchRegistry::new();
    reg.register(BytePatch {
        id: "port-constants",
        offset: 2,
        expected: &[0x90, 0x90],
        replacement: &[0xCC, 0xCC],
    });
    reg.register(BytePatch {
        id: "port-descriptors",
        offset: 6,
        expected: &[0xAA, 0xBB],
        replacement: &[0x11, 0x22],
    });

    let mut bad_image = [0x00, 0x00, 0x90, 0x90, 0x00, 0x00, 0xFF, 0xFF];
    let err = reg.apply_all(&mut bad_image);
    assert_eq!(err, Err(PatchError::ExpectedBytesMismatch("port-descriptors")));
    // Atomic guarantee: first patch must NOT have mutated bad_image!
    assert_eq!(bad_image[2..4], [0x90, 0x90]);

    let mut good_image = [0x00, 0x00, 0x90, 0x90, 0x00, 0x00, 0xAA, 0xBB];
    let applied = reg.apply_all(&mut good_image)?;
    assert_eq!(applied, 2);
    assert_eq!(good_image, [0x00, 0x00, 0xCC, 0xCC, 0x00, 0x00, 0x11, 0x22]);
    Ok(())
}

#[test]
fn rejects_overlapping_patch_ranges() {
    let mut reg = PatchRegistry::new();
    reg.register(BytePatch {
        id: "first",
        offset: 1,
        expected: &[0xAA, 0xBB, 0xCC],
        replacement: &[0x11, 0x22, 0x33],
    });
    reg.register(BytePatch {
        id: "overlap",
        offset: 3,
        expected: &[0xCC, 0xDD],
        replacement: &[0x44, 0x55],
    });
    let mut img = [0x00, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE];
    let err = reg.apply_all(&mut img);
    assert_eq!(err, Err(PatchError::OverlappingRange("overlap")));
    if let Err(e) = err {
        assert!(e.to_string().contains("overlap"));
    }
    assert_eq!(img, [0x00, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE]);
}

#[test]
fn allows_adjacent_non_overlapping_patch_ranges() -> Result<(), PatchError> {
    let mut img = [0x00, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE];
    let mut adj = PatchRegistry::new();
    adj.register(BytePatch {
        id: "right",
        offset: 4,
        expected: &[0xDD, 0xEE],
        replacement: &[0x44, 0x55],
    });
    adj.register(BytePatch {
        id: "left",
        offset: 1,
        expected: &[0xAA, 0xBB, 0xCC],
        replacement: &[0x11, 0x22, 0x33],
    });
    assert_eq!(adj.apply_all(&mut img)?, 2);
    assert_eq!(img, [0x00, 0x11, 0x22, 0x33, 0x44, 0x55]);

    let mut adj_rev = PatchRegistry::new();
    adj_rev.register(BytePatch {
        id: "left",
        offset: 1,
        expected: &[0x11, 0x22, 0x33],
        replacement: &[0xAA, 0xBB, 0xCC],
    });
    adj_rev.register(BytePatch {
        id: "right",
        offset: 4,
        expected: &[0x44, 0x55],
        replacement: &[0xDD, 0xEE],
    });
    assert_eq!(adj_rev.apply_all(&mut img)?, 2);
    assert_eq!(img, [0x00, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE]);
    Ok(())
}
