//! The follow-symlinks switch the client sets on its opens, over plain std.
//!
//! The real crate's traits plug into cap-std's `Dir`; with the Switch stub of
//! cap-std in `packaging/switch2/stubs/`, the one piece the client actually calls
//! is `follow`, which maps onto std's own `follow_symlinks`.

use std::fs::OpenOptions;

/// Whether an open follows the last symlink, the real crate's two choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowSymlinks {
    /// Follow it, which is std's default.
    Yes,
    /// Stop at the link itself (`O_NOFOLLOW`).
    No,
}

/// Timestamp pair for `set_times`, mirroring the real crate's enum: two concrete
/// times, or "both now".
#[derive(Debug, Clone, Copy)]
pub enum SystemTimeSpec {
    /// Stamp with these two timestamps (access, modification).
    AbsoluteTimes(std::time::SystemTime, std::time::SystemTime),

    /// Stamp both with the current time.
    Now,
}

/// The `follow` method the client calls before handing options to `Dir::open_with`.
pub trait OpenOptionsFollowExt {
    /// Set whether the open follows the last symlink.
    fn follow(&mut self, follow: FollowSymlinks) -> &mut Self;
}

impl OpenOptionsFollowExt for OpenOptions {
    fn follow(&mut self, follow: FollowSymlinks) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        match follow {
            // Following is std's default; nothing to set.
            FollowSymlinks::Yes => self,
            FollowSymlinks::No => {
                // `O_NOFOLLOW` of the Switch's newlib (`sys/_default_fcntl.h`: 0x100000).
                self.custom_flags(0x0010_0000);
                self
            }
        }
    }
}
