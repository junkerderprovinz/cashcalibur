//! Room on the disk that is kept free, so that the app can still write when
//! people have filled up the rest.

use std::fs::File;
use std::path::Path;

use crate::auth::Who;
use crate::error::{Error, Result};

const MB: u64 = 1 << 20;
/// A change that lets the database grow by no more than this is an everyday one.
const SMALL: u64 = 32 << 10;

/// How much of a disk is free, in bytes.
#[derive(Clone, Copy)]
pub struct Space {
    pub free: u64,
    pub whole: u64,
}

/// Who fills the disk. The first ones may leave less of it than the others.
#[derive(Clone, Copy)]
pub enum Filler {
    Backup = 1,
    Owner = 2,
    Invited = 3,
}

impl Filler {
    pub fn of(who: &Who) -> Filler {
        if who.owner { Filler::Owner } else { Filler::Invited }
    }
}

impl Space {
    /// Asks the system. None where it does not say, as on some network drives.
    pub fn of(folder: &Path) -> Option<Space> {
        #[cfg(unix)]
        {
            let disk = rustix::fs::statvfs(folder).ok()?;
            let space = Space { free: disk.f_bavail * disk.f_frsize, whole: disk.f_blocks * disk.f_frsize };
            (space.whole > 0).then_some(space)
        }
        #[cfg(not(unix))]
        {
            let _ = folder;
            None
        }
    }

    fn spare(&self) -> u64 {
        (self.whole / 16).clamp(16 * MB, 128 * MB)
    }

    /// Turns down a file that would not leave enough.
    pub fn must_take(&self, bytes: u64, from: Filler) -> Result {
        if self.free >= bytes.saturating_add(from as u64 * self.spare()) { Ok(()) } else { Err(Error::Invalid("disk_full")) }
    }

    /// The same for a change by which the database grows. Everyday ones go on
    /// to the last, except for those of invited people, who would otherwise
    /// take the room the owner needs to delete something.
    pub fn must_grow(&self, bytes: u64, from: Filler) -> Result {
        let everyday = bytes <= SMALL && (matches!(from, Filler::Owner) || self.free >= self.spare());
        // It goes to the log of the database first.
        if bytes == 0 || everyday { Ok(()) } else { self.must_take(2 * bytes, from) }
    }
}

/// Makes the names in a folder outlast a power cut, where a folder can be synced.
pub fn sync_folder(folder: &Path) {
    if let Ok(folder) = File::open(folder) {
        let _ = folder.sync_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_disk_keeps_less_free_than_a_large_one() {
        let fits = |free: u64, whole: u64| Space { free: free * MB, whole: whole * MB }.must_take(0, Filler::Backup).is_ok();
        assert!(fits(16, 200) && !fits(15, 200));
        assert!(fits(64, 1024) && !fits(63, 1024));
        assert!(fits(128, 4 << 20) && !fits(127, 4 << 20));
    }

    #[cfg(unix)]
    #[test]
    fn the_system_says_how_much_is_free() {
        let space = Space::of(&std::env::temp_dir()).unwrap();
        assert!(space.free <= space.whole);
    }
}
