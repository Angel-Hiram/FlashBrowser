<div align="center">
  <img src="Win64/home/icon.png" alt="Flash Browser" width="96">
  <h1>Flash Browser</h1>
  <p>Play classic Flash games, revisit archived websites, and open local SWF files on Windows.</p>
  <p><strong>Source v1.0.1</strong> · Windows x64 and x86 · Portable · 53 interface languages</p>
  <p><a href="#download">Download</a> · <a href="#play-a-flash-game">Play a game</a> · <a href="#control-flash-playback">Playback settings</a> · <a href="#build-from-source">Build from source</a></p>
</div>

Flash Browser pairs **Chromium 87.0.4280.141** with **Adobe Flash Player 32.0.0.371**. It runs Flash content through the original PPAPI plug-in. A Rust launcher manages the portable profile, local files, extensions, and Windows taskbar shortcut.

> [!WARNING]
> Chromium 87 and Flash Player no longer receive security fixes. **Flash runs automatically on every HTTP and HTTPS site by default**, including embedded content. Use only trusted content in an isolated environment, preferably offline. Avoid entering personal information.

> [!NOTE]
> ChatGPT Codex assisted with all of Flash Browser's code and documentation. AI-generated code and instructions may contain errors.

## What changed in 1.0.1

- The round Flash Browser logo appears on the launcher, New Tab page and About page.
- Both Windows launchers include the runtime needed to start without a separate `libunwind.dll`.
- Windows shortcuts use a dedicated icon file. Each edition extracts into its own versioned folder.

## Download

[**Open the latest portable release**](https://github.com/Angel-Hiram/FlashBrowser/releases/latest) and expand **Assets**. Choose **Win64** for 64-bit Windows or **Win32** for 32-bit Windows. The version on the release page may differ from the source version above.

Unsure which one to choose? Open **Settings → System → About** in Windows and check **System type**.

1. Close Flash Browser and unpin any previous shortcut. Extract the entire ZIP into a new writable folder. Avoid commas in the folder path.
2. Launch **`FlashBrowser.exe`**. In version 1.0.1, keep `FlashBrowser-Round.ico` beside the launcher.
3. To pin it to the taskbar, right-click the **Flash Browser** shortcut created in that folder after the first launch. If you move the folder, open the launcher again and replace the old pin.

The **Code → Download ZIP** option on GitHub downloads the project source. To run the browser without compiling it, use a portable release above.

## Play a Flash game

**From your computer** — Run `Open SWF.cmd` and choose a `.swf` file, or drag the file onto `FlashBrowser.exe`. If prompted, click the plug-in area and select **Allow**.

**From a website** — Enter the address of a trusted Flash site in the address bar. The bundled player handles compatible content automatically.

If a game opens to a blank screen, it may need files or services from its original website. The local player restricts networking and script access. A standalone SWF is the best choice for offline play.

## Control Flash playback

Close all browser windows before editing `portable.json`. To limit automatic playback to one site, replace the value of `flash_sites` with the origin you trust. For example, this configuration allows automatic playback only on the listed HTTPS sites.

```json
{
  "flash": true,
  "flash_sites": ["https://www.minigamers.com", "https://www.macrojuegos.com"],
  "home": true,
  "extensions": []
}
```

- **Ask first** — Set `"flash_sites": []`, restart, and turn on **Ask first** at `chrome://settings/content/flash`.
- **Disable the bundled player** — Set `"flash": false` and restart.

The site list persists across restarts. Chromium clears permissions granted manually at the end of a session.

## Add extensions

Place a trusted, compatible **Manifest V2** extension in the `Extensions` folder and restart Flash Browser. Use a signed `.crx` file or an unpacked folder with `manifest.json` at its top level. No configuration edit is needed.

Open `chrome://extensions` to check what loaded. Chromium 87 does not support modern Manifest V3 extensions in this build. Review each extension before adding it because it can run with its requested permissions without a separate installation prompt.

## Everyday controls

| Task | How |
| --- | --- |
| Open Flash Browser Home | Press **Ctrl+T** |
| Show or hide the bookmarks bar | Press **Ctrl+Shift+B** |
| Change the interface language | Open **Settings → Languages**, select a display language, and relaunch |
| Toggle hardware acceleration | Open **Settings → System** and restart |
| Back up bookmarks and settings | Close the browser and copy the `Data` folder |

Home follows the browser language and uses Google for searches. Downloads go to the Windows Downloads folder by default. Password saving, automatic sign-in, and printing are disabled.

## Build from source

Each edition has its own Rust project, build instructions, and checksums for the required binaries.

- [Windows x64 build guide](Win64/README.md)
- [Windows x86 build guide](Win32/README.md)
- [Source layout and dependencies](DEVELOPMENT.md)

The project includes the Rust launcher, Home page, Chromium customization tools, and tests. Building the full portable distribution requires the matching prebuilt Chromium archive and an authorized Adobe Flash Player plug-in.

## Credits and notices

Based on the original FlashBrowser project by Maatt and contributors. Thanks to the Chromium Authors and Hibbiki for the Windows Chromium builds.

See the [Chromium license](Win64/CHROMIUM-LICENSE.txt) and the [x64](Win64/NOTICES.txt) or [x86](Win32/NOTICES.txt) notices for component credits and licensing details. Adobe Flash Player is proprietary. Flash Browser is an independent project and is not affiliated with or endorsed by Adobe or Google.
