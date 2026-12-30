# Flash Browser 1.0.2 • Windows 64-bit

## Windows 7 and newer

For a compatibility launcher, run `./build-win7.sh 64` from the repository root. See [build prerequisites and testing](../DEVELOPMENT.md#windows-7-and-newer). Use `--bin target/build64` when packaging this edition.

## Standard LLVM-MinGW launcher

Use Rust 1.88.0 with LLVM-MinGW on Linux. Put the LLVM-MinGW bin directory on PATH and install a native host C compiler. Install the Rust target with rustup. Set UNWIND_DIR to an absolute directory containing the matching x86_64 LLVM-MinGW static libunwind.a. Run the following in this directory with Bash.

```bash
rustup target add x86_64-pc-windows-gnullvm
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export AR_x86_64_pc_windows_gnullvm=llvm-ar
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export UNWIND_DIR="$(dirname "$(command -v x86_64-w64-mingw32-clang)")/../x86_64-w64-mingw32/lib"
export WINDRES=x86_64-w64-mingw32-windres
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-gnullvm
```

The build stages only the static libunwind.a for the launcher. Do not add the entire LLVM-MinGW lib directory to RUSTFLAGS. It also contains the import library for libunwind.dll. The packaging step rejects launchers with that dependency.

To try just the launcher, close Flash Browser and copy target/x86_64-pc-windows-gnullvm/release/FlashBrowser.exe into a fresh extraction of the matching Windows 64-bit portable ZIP. Run FlashBrowser.exe --verify on Windows and check Data/verification.txt.

## Assemble the complete ZIP

Install Python 3.11 or later, pefile 2024.8.26 and 7-Zip (7z on PATH) or libarchive-c with native libarchive. Use the original Hibbiki **64-bit** chrome.nosync.7z listed in NOTICES.txt. Supply an authorized unmodified 64-bit PPAPI DLL, also identified as Plugins/64bit.dll in the matching portable release. Replace the example paths below with your input files.

```bash
python3 -m pip install pefile==2024.8.26
python3 tools/package.py --bin target/x86_64-pc-windows-gnullvm/release --engine /path/to/chrome.nosync.7z --plugin /path/to/64bit.dll
```

Output is dist/FlashBrowser-1.0.2-Portable-Win64.zip. The packager validates the exact binary inputs and checks the customized Chromium binaries against assets/chrome-*.sha256. Native changes are version-specific. The two editions have different offsets and hashes. See the archive's top-level README for a file guide and safety notes.
