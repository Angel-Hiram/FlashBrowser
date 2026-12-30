# Flash Browser Portable 1.0.2 • Windows source

Open **Win64** for x64 or **Win32** for x86. Each folder is an independent Cargo project with its own pinned engine, plug-in checksums, artwork, tests and build tools. Start in that folder's README.md. Keep the two build directories separate.

## Where to edit

| Feature | Files in either edition |
|---|---|
| Launcher and Windows error messages | src/main.rs, src/win.rs |
| Taskbar identity, shortcut and restart handling | src/taskbar.rs |
| Portable settings and website Flash permissions | src/browser.rs, portable.json |
| Extension discovery and CRX validation | src/extensions.rs, src/crx.rs |
| Built-in new tab | home/index.html, home/native.js, home/home.css, home/_locales, tools/native_home.py |
| Menus and print behavior | tools/menu.py |
| Settings, About and language packs | tools/settings.py, tools/simple_settings.py, tools/about_security.py, tools/branding.py |
| Icons and Windows metadata | assets, build.rs, tools/brand.py |
| Distribution | tools/package.py, START HERE.txt, NOTICES.txt, CHROMIUM-LICENSE.txt |

The active Home page is built into Chromium. Some earlier Home extension files and tests remain for reference. Run the packager after editing Home or other browser resources. The Rust build alone only updates the launcher and its embedded assets.

## External components

The browser uses prebuilt Chromium 87.0.4280.141 and Adobe Flash Player 32.0.0.371 PPAPI. This archive contains the Flash Browser project and its customization tools. It excludes third-party browser binaries, the upstream Chromium tree, proprietary Adobe source, user profiles and build caches. Each edition's NOTICES.txt lists input sources, checksums and licensing information. Chromium source is available at https://chromium.googlesource.com/chromium/src/+/refs/tags/87.0.4280.141/ .

Both runtimes are unsupported. Flash is enabled automatically for HTTP and HTTPS by default. Use only trusted material in an isolated environment, preferably offline. Do not use sensitive accounts.

## Windows 7 and newer

Use the compatibility build for Windows 7 SP1, 8, 8.1, 10 and 11 on x86 or x64 PCs. The default LLVM-MinGW build in each edition's README can import ProcessPrng and WaitOnAddress on startup. The compatibility build uses Rust's win7 targets and MinGW-w64 GCC with the system MSVCRT runtime. The PE header specifies Windows 6.1. The manifests declare the compatible versions through Windows 10 and 11, which share a compatibility ID. Browser and Flash versions stay unchanged.

### Build from Linux

Use a checkout in a path without spaces, Bash, rustup, Python 3.11+ with pefile 2024.8.26, and a native C compiler. On Debian 12, install gcc-mingw-w64-i686-win32 and gcc-mingw-w64-x86-64-win32 with their development headers and binutils. Ensure i686-w64-mingw32-gcc and x86_64-w64-mingw32-gcc resolve to the win32 thread variants. Use the matching ar and windres tools.

Run these commands at the repository root.

```bash
rustup toolchain install 1.88.0 --profile minimal --component rust-src
python3 -m pip install pefile==2024.8.26
chmod +x build-win7.sh tools/win7-link
./build-win7.sh
```

Pass 32 or 64 to build one edition. Rust 1.88.0 has no prebuilt standard library for these tier 3 targets. The script enables RUSTC_BOOTSTRAP=1 within each build to use Cargo's unstable build-std feature with the matching Rust sources. It compiles the Rust startup objects, links the GUI executable, and checks its architecture, header versions and known incompatible imports. These checks cannot guarantee native compatibility.

| Edition | Launcher | Packager option from the edition directory |
| --- | --- | --- |
| Win32 | Win32/target/build32/FlashBrowser.exe | `--bin target/build32` |
| Win64 | Win64/target/build64/FlashBrowser.exe | `--bin target/build64` |

Use the matching edition's packaging instructions with the option above, or replace only FlashBrowser.exe in a fresh copy of the corresponding 1.0.2 portable folder. Use distinct output names to keep compatibility builds separate.

### Validate on Windows

On each fully updated target OS, extract the complete matching ZIP to a new writable folder. In that folder, run the following from Command Prompt.

```bat
start /wait "" FlashBrowser.exe --verify
type Data\verification.txt
```

Check for a fresh report verifying both Chromium and Flash. Separately open the launcher, check the shortcut and taskbar icon, and test embedded Flash content on a trusted site in an isolated environment. Close and relaunch to check profile persistence. On older systems the bundled Chromium graphics components may require Microsoft's Universal CRT update. Do not download individual DLLs from third-party sites.
