//! Horizon installs keep every file next to the NRO on the SD card; the loader passes the NRO's
//! own path as `argv[0]`, which std's Horizon patch reports through `current_exe`.

use std::path::{Path, PathBuf};

use super::InstallLayout;

impl InstallLayout {
    /// `executable` is the NRO (`sdmc:/switch/cinnabar/cinnabar.nro`). Its folder holds the
    /// bundle that mirrors a checkout's `.local/`: `resources/` with the compiled carriers,
    /// so no first-run preparation runs on the console, and the config/data/run trees sit
    /// beside it. The core and shader-pack compiler are linked into the NRO and run on
    /// threads, like iOS.
    #[must_use]
    pub fn horizon(executable: &Path) -> Self {
        let card_root = executable
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("sdmc:/switch/cinnabar"));
        let resource_root = card_root.join("resources");
        Self {
            compiled_assets: resource_root.join("assets/compiled"),
            physics_registry: resource_root
                .join("assets")
                .join(assets::carriers::physics_registry_basename()),
            resource_root,
            shaderpack_worker: executable.to_path_buf(),
            core_executable: executable.to_path_buf(),
            user_config_root: card_root.join("config"),
            user_data_root: card_root.join("data"),
            transient_runtime_root: card_root.join("run"),
            runtime_root: card_root.join("run"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bundled carriers load in place; settings and saves stay beside the NRO on the card.
    #[test]
    fn horizon_layout_keeps_everything_below_the_nro_folder() {
        let executable = Path::new("sdmc:/switch/cinnabar/cinnabar.nro");
        let layout = InstallLayout::horizon(executable);
        let card = Path::new("sdmc:/switch/cinnabar");
        assert_eq!(layout.resource_root, card.join("resources"));
        assert_eq!(
            layout.compiled_assets,
            card.join("resources/assets/compiled")
        );
        // Bundled carriers make this a development-style install: no first-run preparation.
        assert!(!layout.is_installed());
        assert_eq!(layout.user_config_root, card.join("config"));
        assert_eq!(layout.user_data_root, card.join("data"));
        assert_eq!(layout.runtime_root, card.join("run"));
        assert_eq!(layout.shaderpack_worker, executable);
    }

    /// An NRO at the card root still resolves its siblings from `sdmc:` itself.
    #[test]
    fn horizon_layout_survives_a_rooted_nro_path() {
        let layout = InstallLayout::horizon(Path::new("sdmc:/cinnabar.nro"));
        assert_eq!(layout.user_data_root, Path::new("sdmc:/data"));
    }
}
