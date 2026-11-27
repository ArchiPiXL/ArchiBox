//! TDD specification tests for `cp-cache`.

use cp_cache::{BadCache, CacheKey, SpirvCache};
use std::env;
use std::fs;
use std::io;

#[test]
fn roundtrips_spirv_words_and_distinguishes_profiles() -> io::Result<()> {
    let dir = env::temp_dir().join(format!("cp-cache-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let cache = SpirvCache::new(dir.clone());

    let k_nv = CacheKey::compute(b"shader-bytes", "wave32-paired", "v1");
    let k_amd = CacheKey::compute(b"shader-bytes", "wave64-native", "v1");
    assert_ne!(k_nv, k_amd);
    assert_eq!(cache.get(k_nv), None);

    let words = vec![0x0723_0203, 0x0001_0600, 0, 12, 0];
    cache.put(k_nv, &words)?;
    assert_eq!(cache.get(k_nv), Some(words));
    assert_eq!(cache.get(k_amd), None);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn bad_cache_persists_and_invalidates_on_fingerprint_change() -> io::Result<()> {
    let path = env::temp_dir().join(format!("cp-bad-cache-{}.txt", std::process::id()));
    let _ = fs::remove_file(&path);

    let key = CacheKey::compute(b"broken-shader", "wave32-paired", "rev-1");
    let mut bad = BadCache::load(path.clone(), "compiler-rev-1");
    assert!(bad.is_empty());
    bad.mark_bad(key);
    assert_eq!(bad.len(), 1);
    assert!(bad.is_bad(key));
    bad.save()?;

    let reloaded = BadCache::load(path.clone(), "compiler-rev-1");
    assert!(reloaded.is_bad(key));
    assert_eq!(reloaded.len(), 1);

    let invalidated = BadCache::load(path.clone(), "compiler-rev-2");
    assert!(invalidated.is_empty());
    assert!(!invalidated.is_bad(key));

    let _ = fs::remove_file(&path);
    Ok(())
}
