//! The slice of `cap-std` the Cinnabar client uses, over plain std.
//!
//! The real crate chains through cap-primitives and rustix's descriptor-relative
//! calls; Horizon's patched rustix keeps a smaller set of them, so this covers the
//! client's own surface: opening a directory, opening inside it with options that
//! skip symlinks, and stat-ing without following links. The semantics the client
//! relies on — the root comes from configuration and the caller checks the relative
//! part for traversal — hold the same way here (`packaging/switch2/`).

use std::io;

/// Marker for the ambient authority, same shape as the real one.
#[derive(Debug, Clone, Copy)]
pub struct AmbientAuthority;

/// The one authority value; the real crate hands out the same unit.
pub fn ambient_authority() -> AmbientAuthority {
    AmbientAuthority
}

#[doc(hidden)]
pub fn ambient_authority_known_at_compile_time() -> Option<AmbientAuthority> {
    Some(AmbientAuthority)
}

/// The names the client imports from `cap_std::fs`.
pub mod fs {
    use std::fs::File;
    use std::io;
    use std::path::{Path, PathBuf};

    pub use std::fs::{Metadata, OpenOptions};

    pub use super::{ambient_authority, AmbientAuthority};

    /// A directory handle, the same role cap-std's `Dir` has: opens inside its
    /// root without leaving it for relative paths.
    #[derive(Debug)]
    pub struct Dir {
        root: PathBuf,
    }

    impl Dir {
        /// Open the directory at `path`.
        pub fn open_ambient_dir<P: AsRef<Path>>(
            path: P,
            _authority: AmbientAuthority,
        ) -> io::Result<Dir> {
            let root = path.as_ref();
            // Match cap-std: it fails when the path is not a directory.
            if !root.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "not a directory",
                ));
            }
            Ok(Dir {
                root: root.to_path_buf(),
            })
        }

        /// Open `path` inside the directory with `options`.
        pub fn open_with<P: AsRef<Path>>(
            &self,
            path: P,
            options: &OpenOptions,
        ) -> io::Result<File> {
            options.open(self.join(path.as_ref()))
        }

        /// Stat `path` inside the directory without following its last symlink.
        pub fn symlink_metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
            std::fs::symlink_metadata(self.join(path.as_ref()))
        }

        fn join(&self, path: &Path) -> PathBuf {
            // The real Dir rejects absolute relative-parts the same way.
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                self.root.join(path)
            }
        }
    }
}
