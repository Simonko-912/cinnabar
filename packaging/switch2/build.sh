#!/usr/bin/env bash
# Builds the Cinnabar client for the Nintendo Switch 2 as one NRO, the way horizon-nx2 does:
# the nightly Rust with -Z build-std against the bevy-horizon target spec, the platform layer
# from horizon-nx's third_party (its winit horizon backend reads libounce's touchscreen and
# npad), and the Vulkan driver from the Switch 2 portlibs (ouncevk). The Go core is not
# rebuilt: the C++/Go-free client crates and the pinned protocol carry the join themselves
# through the bridge's in-process path.
#
#   packaging/switch2/build.sh            -> /tmp/cinnabar-nx2/cinnabar.nro
#
# Needs: rustup nightly-2026-10-04 with rust-src, devkitA64 under $HOME/dkp (ounce-devkit).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DKP="${HOME}/dkp"
OUT=/tmp/cinnabar-nx2
JOBS="${JOBS:-8}"
NIGHTLY="${NIGHTLY:-nightly-2026-10-04}"

export DEVKITPRO="$DKP"
export PATH="$DKP/devkitA64/bin:$DKP/tools/bin:$HOME/.cargo/bin:$PATH"
# cc-rs picks the host gcc for the target's C files unless told otherwise; the devkitA64
# gcc knows armv8-a and the NRO's libc.
export CC_aarch64_nintendo_horizon="$DKP/devkitA64/bin/aarch64-none-elf-gcc"
export AR_aarch64_nintendo_horizon="$DKP/devkitA64/bin/aarch64-none-elf-ar"
export CARGO_TARGET_DIR="$OUT/target"
# std is built from source and does not see the workspace's [patch]; the config files patch it too.
mkdir -p "$OUT"

CONFIG="--config $ROOT/packaging/switch2/cargo-bevy-horizon.toml --config $ROOT/packaging/switch2/cargo-patch.toml"

# std is its own workspace and does not see the [patch] here; the config-file patch applies to
# it, but std's Cargo.lock must move to the patched libc first (same steps as horizon-nx's
# packaging/switch/build.sh). The current_exe patch makes std report the NRO's path on horizon.
STD_LIB="$(rustc "+$NIGHTLY" --print sysroot)/lib/rustlib/src/rust/library"
bash /root/.openclaw/workspace/horizon-nx/packaging/switch/patch-std.sh "$STD_LIB"
cargo "+$NIGHTLY" update $CONFIG -p libc --manifest-path "$STD_LIB/Cargo.toml" >/dev/null
if grep -A2 "^name = \"libc\"" "$STD_LIB/Cargo.lock" | grep -q "^source = "; then
    echo "error: std would build against crates.io libc, not bevy-horizon patches/libc" >&2
    exit 1
fi

# Same rule for our own lock: the patched libc is 0.2.190, so the lock must sit on it or cargo
# silently keeps the crates.io one (horizon-nx's build.sh checks this too).
cargo "+$NIGHTLY" update $CONFIG -p libc --precise 0.2.190 >/dev/null

echo "==> compiling cinnabar for aarch64-nintendo-horizon"
# The console accepts a smaller load: opt-level=z lands the image near the 87 MB the
# OS gives an app (a 122 MB image was killed at load, before main ran). Debug tables
# go to the host copy, never into the NRO.
CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_DEBUG=false CARGO_PROFILE_RELEASE_STRIP=true cargo "+$NIGHTLY" build --release -j "$JOBS" $CONFIG \
    -Z build-std=core,alloc,std,panic_abort -Z json-target-spec \
    --target "$ROOT/packaging/switch2/aarch64-nintendo-horizon.json" \
    -p cinnabar --bin cinnabar --no-default-features

BIN="$CARGO_TARGET_DIR/aarch64-nintendo-horizon/release/cinnabar"
[ -f "$BIN" ] || { echo "error: no binary at $BIN" >&2; exit 1; }

echo "==> packaging cinnabar.nro"
nacptool --create "Minecraft" "Cinnabar" "0.2.1" "$OUT/cinnabar.nacp"
elf2nro "$BIN" "$OUT/cinnabar.nro" --nacp="$OUT/cinnabar.nacp" \
    --icon="$ROOT/packaging/icons/icon-256.png"
ls -la "$OUT/cinnabar.nro"
echo "done: $OUT/cinnabar.nro (copy it to switch/cinnabar/ on the SD card)"
