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
