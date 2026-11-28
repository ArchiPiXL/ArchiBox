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

    let words = vec![0x0723_0203, 0x0001_0600, 0, 12, 0, 0x0001_0000];
    cache.put(k_nv, &words)?;
    assert_eq!(cache.get(k_nv), Some(words));
    assert_eq!(cache.get(k_amd), None);

    // Exact 5-word minimum header must succeed; 4-word header must be rejected.
    let k_min = CacheKey::compute(b"min5", "wave32-paired", "v1");
    let min_words = vec![0x0723_0203, 0x0001_0600, 0, 12, 0];
    cache.put(k_min, &min_words)?;
    assert_eq!(cache.get(k_min), Some(min_words));

    // Too-short and corrupt non-SPIR-V payloads must be rejected by get().
    let k_short = CacheKey::compute(b"short", "wave32-paired", "v1");
    cache.put(k_short, &[0x0723_0203, 0x0001_0600, 0, 12])?;
    assert_eq!(cache.get(k_short), None);

    let k_bad = CacheKey::compute(b"corrupt", "wave32-paired", "v1");
    cache.put(k_bad, &[0xDEAD_BEEF, 1, 2, 3, 4])?;
    assert_eq!(cache.get(k_bad), None);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn bad_cache_persists_and_invalidates_on_fingerprint_change() -> io::Result<()> {
    let path = env::temp_dir().join(format!("cp-bad-cache-{}.txt", std::process::id()));
    let _ = fs::remove_file(&path);

    let key = CacheKey::compute(b"broken-shader", "wave32-paired", "rev-1");
    let key2 = CacheKey::compute(b"broken-shader-2", "wave32-paired", "rev-1");
    let mut bad = BadCache::load(path.clone(), "compiler-rev-1");
    assert!(bad.is_empty());
    assert_eq!(bad.len(), 0);
    bad.mark_bad(key);
    assert!(!bad.is_empty());
    assert_eq!(bad.len(), 1);
    bad.mark_bad(key2);
    assert_eq!(bad.len(), 2);
    assert!(bad.is_bad(key));
    assert!(bad.is_bad(key2));
    bad.save()?;

    let reloaded = BadCache::load(path.clone(), "compiler-rev-1");
    assert!(reloaded.is_bad(key));
    assert_eq!(reloaded.len(), 2);

    let invalidated = BadCache::load(path.clone(), "compiler-rev-2");
    assert!(invalidated.is_empty());
    assert!(!invalidated.is_bad(key));

    let _ = fs::remove_file(&path);
    Ok(())
}
