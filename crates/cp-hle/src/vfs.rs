//! Xbox virtual drive path rewriter (`D:\`, `T:\`, `U:\`) with traversal guard.

use std::path::PathBuf;

/// Maps Xbox virtual drives (`D:\`, `T:\`, `U:\`) onto native Linux host paths.
#[derive(Debug, Clone)]
pub struct VirtualFs {
    game: PathBuf,
    temp: PathBuf,
    user: PathBuf,
}

impl VirtualFs {
    /// Constructs a virtual drive mapper for game (`D:`), temp (`T:`), and user (`U:`).
    #[must_use]
    pub const fn new(game: PathBuf, temp: PathBuf, user: PathBuf) -> Self {
        Self { game, temp, user }
    }

    /// Resolves an Xbox drive path into a safe host path, rejecting traversal.
    #[must_use]
    pub fn resolve(&self, guest_path: &str) -> Option<PathBuf> {
        let mut chars = guest_path.chars();
        let drive = chars.next()?.to_ascii_uppercase();
        if chars.next() != Some(':') {
            return None;
        }
        let base = match drive {
            'D' => &self.game,
            'T' => &self.temp,
            'U' => &self.user,
            _ => return None,
        };
        let rest = chars.as_str().trim_start_matches(['\\', '/']);
        let mut out = base.clone();
        for segment in rest.split(['\\', '/']) {
            if segment.is_empty() || segment == "." {
                continue;
            }
            if segment == ".." {
                return None;
            }
            out.push(segment);
        }
        Some(out)
    }
}
