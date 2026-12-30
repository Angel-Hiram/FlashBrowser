#!/usr/bin/env bash
# Cross-build the two portable launchers from Linux. See DEVELOPMENT.md.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
export RUSTUP_TOOLCHAIN=1.88.0
rustsrc="$(rustc --print sysroot)/lib/rustlib/src/rust/library/rtstartup"
if [[ ! -f "$rustsrc/rsbegin.rs" ]]; then
    echo 'Install rust-src with rustup component add rust-src --toolchain 1.88.0' >&2
    exit 1
fi

build() (
    local bits=$1 arch=$2
    local target="$arch-win7-windows-gnu"
    cd "$root/Win$bits"
    export CARGO_TARGET_DIR="${WIN7_BUILD_ROOT:-$PWD/target}/build$bits"
    export MINGW_CC="$arch-w64-mingw32-gcc"
    export "CC_${arch}_win7_windows_gnu=$MINGW_CC"
    export "AR_${arch}_win7_windows_gnu=$arch-w64-mingw32-ar"
    export WINDRES="$arch-w64-mingw32-windres"
    # Rust ships sources only for these targets. Build the matching startup
    # objects here and pass their absolute paths via a linker wrapper.
    export RUSTC_BOOTSTRAP=1
    mkdir -p "$CARGO_TARGET_DIR/crt"
    for obj in rsbegin rsend; do
        rustc --target "$target" --emit=obj "$rustsrc/$obj.rs" -o "$CARGO_TARGET_DIR/crt/$obj.o"
    done
    export "CARGO_TARGET_${arch^^}_WIN7_WINDOWS_GNU_RUSTFLAGS=-C link-arg=-B$CARGO_TARGET_DIR/crt/ -C link-arg=-Wl,--major-os-version,6,--minor-os-version,1,--major-subsystem-version,6,--minor-subsystem-version,1"
    cargo rustc --bin FlashBrowser --locked --release -Z build-std=std,panic_abort --target "$target" \
        -- -C "linker=$root/tools/win7-link"
    local exe="$CARGO_TARGET_DIR/$target/release/FlashBrowser.exe"
    python3 "$root/tools/check_win7.py" "$bits" "$exe"
    cp "$exe" "$CARGO_TARGET_DIR/FlashBrowser.exe"
    echo "Built $CARGO_TARGET_DIR/FlashBrowser.exe"
)

case "${1:-both}" in
    64) build 64 x86_64 ;;
    32) build 32 i686 ;;
    both) build 64 x86_64; build 32 i686 ;;
    *) echo 'Usage: ./build-win7.sh [32|64|both]' >&2; exit 2 ;;
esac
