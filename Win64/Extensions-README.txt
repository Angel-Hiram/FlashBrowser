FLASH BROWSER   /   PORTABLE EXTENSIONS

  Only use trusted Manifest V2 extensions compatible with Chromium 87.
  Every extension in this folder can run with its requested permissions
  without a separate installation prompt. Review the files before adding them.
  A valid signature checks integrity. It does not establish trust.

  1. Close all Flash Browser windows and let the browser exit.
  2. Put a signed .crx file or an unpacked folder directly under Extensions.
     Examples
       Extensions\Example.crx
       Extensions\My Add-on\manifest.json
     Extract ordinary ZIP files first. The manifest must be at the top level
     of each unpacked folder. Keep only one copy of each extension.
  3. Start FlashBrowser.exe. Check chrome://extensions for loaded items.
     No Developer mode or portable.json change is needed.

  To update, replace the .crx or folder while the browser is closed.
  To remove, move it out of Extensions. Reopen FlashBrowser.exe after either
  change. No online updates or background folder monitoring are performed.
  The old extensions list in portable.json is ignored, including on upgrades.
  Move any disabled or untrusted items out before starting the new build.

  CRX2 and CRX3 describe packaging. Neither enables Manifest V3.
  For packages with the same signing key the newest compatible version wins.
  Keep the same key for updates to retain the ID. An unpacked extension
  without a key can change ID when its location changes.

  Data\Extensions.log lists selected files and skipped packages on startup.
  Chromium may still reject an incompatible extension. Use a short installation
  path without commas. CRX archives must be signed, stored or deflated, at
  most 96 MiB each and at most 256 MiB unpacked. Links are unsupported.
  Data\Crx contains generated copies only. To reclaim space or repair the
  cache, close the browser and delete Data\Crx. Keep your original packages.
