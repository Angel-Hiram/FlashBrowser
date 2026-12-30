# Flash Browser Portable 1.0.1 • Windows source

Open **Win64** for x64 or **Win32** for x86. Each folder is an independent Cargo project with its own pinned engine, plug-in checksums, artwork, tests and build tools. Start in that folder's README.md. Keep the two build directories separate.

## Where to edit

| Feature | Files in either edition |
|---|---|
| Launcher and Windows file picker | src/main.rs, src/win.rs |
| Taskbar identity, shortcut and restart handling | src/taskbar.rs |
| Portable settings, Flash permissions and SWF viewer | src/browser.rs, portable.json, assets/player.html |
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
