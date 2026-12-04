//! bevy-horizon side: the slice of quork the client's tree actually uses.
//!
//! Upstream quork pulls in `nix` for `is_root()` and a few OS probes. Horizon's newlib has
//! enough of those but the point stays small: discord-presence only needs the `ListVariants`
//! trait and its derive, so this stand-in carries exactly those over plain std, and nothing
//! else from the original surface. Everything else in the tree reaches quork through the same
//! two paths.

pub mod prelude {
    pub use crate::traits::list::ListVariants;

    #[cfg(feature = "macros")]
    pub use crate::macros::*;
}

#[cfg(feature = "macros")]
pub mod macros {
    pub use quork_proc::ListVariants;
}

pub mod traits {
    pub mod list;
}
