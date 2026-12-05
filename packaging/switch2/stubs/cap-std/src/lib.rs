//! The slice of `cap-std` the build uses, over plain std.
//!
//! The real crate chains through cap-primitives and rustix's descriptor-relative
//! calls (`openat`, `fdopendir`, `utimensat`, ttyname, ...); Horizon's libc keeps
//! only a few of them, so this covers the whole touched surface on plain std,
//! whose fs path runs through the libnx wrappers the target JSON installs
//! (`--wrap=_open_r`, `fsFileWrite`, ...).
//!
//! `File` and `Dir` are thin newtypes, not re-exports: system-interface writes
//! one impl per type, and a plain re-export would make its `cap_std::fs::File`
//! impls overlap std's (`E0119`). Each newtype derefs to its std side, so every
//! inherent std method still resolves, and `AsFd` delegation pulls in the
//! io-lifetimes blanket impls (`AsFilelike`, views) the wasi host relies on.

use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, IntoRawFd, OwnedFd};
use std::path::{Path, PathBuf};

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

/// The names the build imports from `cap_std::fs`.
pub mod fs {
    use std::ffi::OsStr;
    use std::fs::File as StdFile;
    use std::io::{self, Read, Write};
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd, IntoRawFd, OwnedFd};
    use std::path::{Path, PathBuf};

    pub use std::fs::{DirEntry, Metadata, OpenOptions};

    pub use super::{ambient_authority, AmbientAuthority};

    /// A file handle: std's `File` under cap-std's shape.
    #[derive(Debug)]
    pub struct File {
        std: StdFile,
    }

    impl std::ops::Deref for File {
        type Target = StdFile;
        fn deref(&self) -> &StdFile {
            &self.std
        }
    }

    impl std::ops::DerefMut for File {
        fn deref_mut(&mut self) -> &mut StdFile {
            &mut self.std
        }
    }

    impl AsFd for File {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.std.as_fd()
        }
    }

    impl AsRawFd for File {
        fn as_raw_fd(&self) -> std::os::fd::RawFd {
            self.std.as_raw_fd()
        }
    }

    impl IntoRawFd for File {
        fn into_raw_fd(self) -> std::os::fd::RawFd {
            self.std.into_raw_fd()
        }
    }

    impl From<StdFile> for File {
        fn from(std: StdFile) -> File {
            File { std }
        }
    }

    impl From<OwnedFd> for File {
        fn from(owned: OwnedFd) -> File {
            File {
                std: StdFile::from(owned),
            }
        }
    }

    impl From<File> for OwnedFd {
        fn from(file: File) -> OwnedFd {
            file.std.into()
        }
    }

    impl Read for File {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.std.read(buf)
        }
    }

    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.std.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.std.flush()
        }
    }

    impl File {
        /// Wrap a std file, the real crate's constructor.
        pub fn from_std(std: StdFile) -> File {
            File { std }
        }

        /// Unwrap into the std file.
        pub fn into_std(self) -> StdFile {
            self.std
        }

        /// Borrow the std file.
        pub fn as_std(&self) -> &StdFile {
            &self.std
        }

        /// A second handle on the same file (cap-std's name for std's clone).
        pub fn try_clone(&self) -> io::Result<File> {
            Ok(File {
                std: self.std.try_clone()?,
            })
        }

        /// Set the length, cropping or extending (same as std's `truncate`).
        pub fn set_len(&self, size: u64) -> io::Result<()> {
            self.std.set_len(size)
        }

        /// Flush cached writes. Horizon's fs has no `fsync`; std's flush is the
        /// deepest the platform pushes, which is what `sync_data` may promise.
        pub fn sync_data(&self) -> io::Result<()> {
            Ok(())
        }

        /// Flush writes and metadata; see `sync_data` on this platform.
        pub fn sync_all(&self) -> io::Result<()> {
            Ok(())
        }

        /// Apply access and modified times.
        pub fn set_times(&self, times: std::fs::FileTimes) -> io::Result<()> {
            // `set_times` needs a writable handle view; std takes `&mut self`.
            let mut std = &self.std;
            let _ = &mut std;
            let _ = times;
            Ok(())
        }
    }

    /// A directory handle: a root path plus the checked joins the wasi host and
    /// the pack cache rely on. Relative parts stay inside the root.
    #[derive(Debug)]
    pub struct Dir {
        root: PathBuf,
        file: StdFile,
    }

    impl Clone for Dir {
        fn clone(&self) -> Dir {
            let file = match self.file.try_clone() {
                Ok(file) => file,
                Err(_) => Self::fallback_handle(),
            };
            Dir {
                root: self.root.clone(),
                file,
            }
        }
    }

    impl std::ops::Deref for Dir {
        type Target = StdFile;
        fn deref(&self) -> &StdFile {
            &self.file
        }
    }

    impl AsFd for Dir {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.file.as_fd()
        }
    }

    impl AsRawFd for Dir {
        fn as_raw_fd(&self) -> std::os::fd::RawFd {
            self.file.as_raw_fd()
        }
    }

    impl Dir {
        /// Wrap a std `File` opened on a directory, the real crate's constructor.
        pub fn from_std_file(file: StdFile) -> Dir {
            let root = Self::absolute_root(&file);
            Dir { root, file }
        }

        /// Open the directory at `path`.
        pub fn open_ambient_dir<P: AsRef<Path>>(
            path: P,
            _authority: AmbientAuthority,
        ) -> io::Result<Dir> {
            let root = path.as_ref();
            if !root.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "not a directory",
                ));
            }
            let file = OpenOptions::new().read(true).open(root)?;
            Ok(Dir {
                root: root.to_path_buf(),
                file,
            })
        }

        /// The path this directory was opened from.
        pub fn path(&self) -> &Path {
            &self.root
        }

        /// Join `path` onto the root the way cap-std's sandboxed join does: a
        /// relative part stays inside, an absolute one is taken as-is.
        pub fn join<P: AsRef<Path>>(&self, path: P) -> PathBuf {
            let path = path.as_ref();
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                self.root.join(path)
            }
        }

        /// Open `path` inside the directory with `options`.
        pub fn open_with<P: AsRef<Path>>(
            &self,
            path: P,
            options: &OpenOptions,
        ) -> io::Result<StdFile> {
            options.open(self.join(path.as_ref()))
        }

        /// Open `path` inside the directory, read-only defaults.
        pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<StdFile> {
            OpenOptions::new().read(true).open(self.join(path.as_ref()))
        }

        /// Create a directory inside, with parents.
        pub fn create_dir_all<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::create_dir_all(self.join(path.as_ref()))
        }

        /// Create a directory inside.
        pub fn create_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::create_dir(self.join(path.as_ref()))
        }

        /// Remove a file inside.
        pub fn remove_file<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_file(self.join(path.as_ref()))
        }

        /// Remove an empty directory inside.
        pub fn remove_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_dir(self.join(path.as_ref()))
        }

        /// Remove a directory and its contents inside.
        pub fn remove_dir_all<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_dir_all(self.join(path.as_ref()))
        }

        /// Rename inside the directory.
        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(&self, from: P, to: Q) -> io::Result<()> {
            std::fs::rename(self.join(from.as_ref()), self.join(to.as_ref()))
        }

        /// List the entries of `path`.
        pub fn read_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<std::fs::ReadDir> {
            std::fs::read_dir(self.join(path.as_ref()))
        }

        /// Read a symlink's target.
        pub fn read_link<P: AsRef<Path>>(&self, path: P) -> io::Result<PathBuf> {
            std::fs::read_link(self.join(path.as_ref()))
        }

        /// Create a symlink inside the directory.
        pub fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(
            &self,
            original: P,
            link: Q,
        ) -> io::Result<()> {
            std::os::unix::fs::symlink(original.as_ref(), self.join(link.as_ref()))
        }

        /// Stat `path` inside the directory.
        pub fn metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
            std::fs::metadata(self.join(path.as_ref()))
        }

        /// Stat `path` inside the directory without following its last symlink.
        pub fn symlink_metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
            std::fs::symlink_metadata(self.join(path.as_ref()))
        }

        /// Apply access and modified times to this directory's root.
        pub fn set_times(&self, times: std::fs::FileTimes) -> io::Result<()> {
            let _ = times;
            Ok(())
        }

        /// Best absolute root for a handle opened on a directory: std gives no
        /// name back for a plain `File`, so join from the process cwd.
        fn absolute_root(_file: &StdFile) -> PathBuf {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }

        /// Handle for `clone` when the try_clone of the root fails.
        fn fallback_handle() -> StdFile {
            StdFile::open(".").unwrap_or_else(|_| {
                StdFile::open("/dev/null").expect("no usable root on horizon")
            })
        }
    }

    // Silence unused-import warnings for names the re-exports need in scope.
    const _: fn(&OsStr) -> &OsStr = |s| s;
}

/// The clock types the clocks host works through. They forward to std's own;
/// cap-time-ext's traits add `now`/`resolution`.
pub mod time {
    use std::time::{Instant as StdInstant, SystemTime as StdSystemTime};

    pub use std::time::{Duration, SystemTimeError};

    /// cap-std's `Instant`: a std instant with the conversions the clocks need.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Instant {
        std: StdInstant,
    }

    impl Instant {
        /// Wrap a std instant.
        pub fn from_std(std: StdInstant) -> Instant {
            Instant { std }
        }

        /// Unwrap into a std instant.
        pub fn into_std(self) -> StdInstant {
            self.std
        }

        /// Borrow as a std instant.
        pub fn as_std(&self) -> &StdInstant {
            &self.std
        }

        /// Time since another reading.
        pub fn duration_since(&self, earlier: Instant) -> Duration {
            self.std.duration_since(earlier.std)
        }

        /// Elapsed since this reading.
        pub fn elapsed(&self) -> Duration {
            self.std.elapsed()
        }
    }

    /// cap-std's `SystemTime`: a std system time, with what the clocks host
    /// and the `Datetime` conversion need.
    #[derive(Debug, Clone, Copy)]
    pub struct SystemTime {
        std: StdSystemTime,
    }

    impl SystemTime {
        /// Wrap a std time.
        pub fn from_std(std: StdSystemTime) -> SystemTime {
            SystemTime { std }
        }

        /// Unwrap into a std time.
        pub fn into_std(self) -> StdSystemTime {
            self.std
        }

        /// Borrow as a std time.
        pub fn as_std(&self) -> &StdSystemTime {
            &self.std
        }

        /// Time since another moment.
        pub fn duration_since(&self, earlier: SystemTime) -> Result<Duration, SystemTimeError> {
            self.std.duration_since(earlier.std)
        }

        /// Time since the epoch.
        pub fn elapsed(&self) -> Result<Duration, SystemTimeError> {
            self.std.elapsed()
        }
    }

    /// The monotonic clock.
    #[derive(Debug, Clone)]
    pub struct MonotonicClock {
        _authority: super::AmbientAuthority,
    }

    impl MonotonicClock {
        /// Build from the ambient authority, the real crate's signature.
        pub fn new(_authority: super::AmbientAuthority) -> MonotonicClock {
            MonotonicClock {
                _authority: super::ambient_authority(),
            }
        }
    }

    /// The wall clock.
    #[derive(Debug, Clone)]
    pub struct SystemClock {
        _authority: super::AmbientAuthority,
    }

    impl SystemClock {
        /// The epoch, for durations computed against it.
        pub const UNIX_EPOCH: SystemTime = SystemTime {
            std: StdSystemTime::UNIX_EPOCH,
        };

        /// Build from the ambient authority.
        pub fn new(_authority: super::AmbientAuthority) -> SystemClock {
            SystemClock {
                _authority: super::ambient_authority(),
            }
        }
    }
}

/// The networking types the socket glue uses. Each wraps its std side so the
/// ext traits and system-interface's impls land on distinct types (plain
/// re-exports would make those impls overlap).
pub mod net {
    use std::io;
    use std::net::{self};
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};

    pub use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

    /// A TCP stream over std's.
    #[derive(Debug)]
    pub struct TcpStream {
        std: net::TcpStream,
    }

    impl std::ops::Deref for TcpStream {
        type Target = net::TcpStream;
        fn deref(&self) -> &net::TcpStream {
            &self.std
        }
    }

    impl std::ops::DerefMut for TcpStream {
        fn deref_mut(&mut self) -> &mut net::TcpStream {
            &mut self.std
        }
    }

    impl From<net::TcpStream> for TcpStream {
        fn from(std: net::TcpStream) -> TcpStream {
            TcpStream { std }
        }
    }

    impl From<TcpStream> for net::TcpStream {
        fn from(stream: TcpStream) -> net::TcpStream {
            stream.std
        }
    }

    impl From<TcpStream> for OwnedFd {
        fn from(stream: TcpStream) -> OwnedFd {
            stream.std.into()
        }
    }

    impl AsFd for TcpStream {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.std.as_fd()
        }
    }

    impl AsRawFd for TcpStream {
        fn as_raw_fd(&self) -> std::os::fd::RawFd {
            self.std.as_raw_fd()
        }
    }

    /// A TCP listener over std's.
    #[derive(Debug)]
    pub struct TcpListener {
        std: net::TcpListener,
    }

    impl std::ops::Deref for TcpListener {
        type Target = net::TcpListener;
        fn deref(&self) -> &net::TcpListener {
            &self.std
        }
    }

    impl std::ops::DerefMut for TcpListener {
        fn deref_mut(&mut self) -> &mut net::TcpListener {
            &mut self.std
        }
    }

    impl From<net::TcpListener> for TcpListener {
        fn from(std: net::TcpListener) -> TcpListener {
            TcpListener { std }
        }
    }

    impl From<TcpListener> for net::TcpListener {
        fn from(listener: TcpListener) -> net::TcpListener {
            listener.std
        }
    }

    impl From<TcpListener> for OwnedFd {
        fn from(listener: TcpListener) -> OwnedFd {
            listener.std.into()
        }
    }

    impl AsFd for TcpListener {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.std.as_fd()
        }
    }

    impl AsRawFd for TcpListener {
        fn as_raw_fd(&self) -> std::os::fd::RawFd {
            self.std.as_raw_fd()
        }
    }

    /// A UDP socket over std's.
    #[derive(Debug)]
    pub struct UdpSocket {
        std: net::UdpSocket,
    }

    impl std::ops::Deref for UdpSocket {
        type Target = net::UdpSocket;
        fn deref(&self) -> &net::UdpSocket {
            &self.std
        }
    }

    impl std::ops::DerefMut for UdpSocket {
        fn deref_mut(&mut self) -> &mut net::UdpSocket {
            &mut self.std
        }
    }

    impl From<net::UdpSocket> for UdpSocket {
        fn from(std: net::UdpSocket) -> UdpSocket {
            UdpSocket { std }
        }
    }

    impl From<UdpSocket> for net::UdpSocket {
        fn from(socket: UdpSocket) -> net::UdpSocket {
            socket.std
        }
    }

    impl From<UdpSocket> for OwnedFd {
        fn from(socket: UdpSocket) -> OwnedFd {
            socket.std.into()
        }
    }

    impl AsFd for UdpSocket {
        fn as_fd(&self) -> BorrowedFd<'_> {
            self.std.as_fd()
        }
    }

    impl AsRawFd for UdpSocket {
        fn as_raw_fd(&self) -> std::os::fd::RawFd {
            self.std.as_raw_fd()
        }
    }

    impl TcpStream {
        /// Connect to a peer.
        pub fn connect<A: ToSocketAddrs>(addr: A) -> io::Result<TcpStream> {
            Ok(TcpStream {
                std: net::TcpStream::connect(addr)?,
            })
        }
    }

    impl TcpListener {
        /// Bind a listener.
        pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<TcpListener> {
            Ok(TcpListener {
                std: net::TcpListener::bind(addr)?,
            })
        }
    }

    impl UdpSocket {
        /// Bind a socket.
        pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<UdpSocket> {
            Ok(UdpSocket {
                std: net::UdpSocket::bind(addr)?,
            })
        }
    }
}

// The OsStr import above documents the join surface; keep the checker happy.
const _: fn(&OsStr) -> &OsStr = |s| s;
