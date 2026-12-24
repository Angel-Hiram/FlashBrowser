//! Resolve all portable paths from the launcher, never from the calling shell.
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
};
use tempfile::NamedTempFile;
use url::Url;

pub const CHROMIUM: &str = "87.0.4280.141";
pub const FLASH: &str = "32.0.0.371";
const FLASH_HASH: &str = "1e99bf9f2dacd48bbc558fe622b0e97610cc68881f80680a26101cc4aff7d3aa";
const EXE_HASH: &str = include_str!("../assets/chrome-exe.sha256");
const DLL_HASH: &str = include_str!("../assets/chrome-dll.sha256");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub flash: bool,
    #[serde(default = "web_sites")]
    pub flash_sites: Vec<String>,
    pub home: bool,
    // Accept older portable.json files. The directory is the source of truth.
    #[serde(default)]
    pub extensions: Vec<String>,
}
fn web_sites() -> Vec<String> {
    vec!["http://*".into(), "https://*".into()]
}

impl Config {
    fn automatic_sites(&self) -> Result<Vec<String>> {
        if !self.flash {
            return Ok(Vec::new());
        }
        let mut sites = Vec::new();
        for site in &self.flash_sites {
            if matches!(site.as_str(), "https://*" | "http://*") {
                sites.push(site.clone());
                continue;
            }
            let u = Url::parse(site).context("Use HTTP or HTTPS site addresses in flash_sites.")?;
            ensure!(
                matches!(u.scheme(), "https" | "http")
                    && u.has_host()
                    && u.username().is_empty()
                    && u.password().is_none()
                    && !site.contains(['*', ',', '@', '[', ']', '%'])
                    && u.path() == "/"
                    && u.query().is_none()
                    && u.fragment().is_none(),
                "Use a site like https://www.macrojuegos.com without a path in flash_sites."
            );
            sites.push(format!(
                "{}://{}:{}",
                u.scheme(),
                u.host_str().unwrap(),
                u.port_or_known_default().unwrap()
            ));
        }
        Ok(sites)
    }

    pub fn load(root: &Path) -> Result<Self> {
        serde_json::from_slice(
            &fs::read(root.join("portable.json"))
                .context("Extract the whole ZIP including portable.json.")?,
        )
        .context("Invalid portable.json")
    }
}
fn verify(path: &Path, hash: &str) -> Result<()> {
    let mut file = fs::File::open(path)
        .with_context(|| format!("Missing {}. Extract the entire ZIP.", path.display()))?;
    let mut state = Sha256::new();
    std::io::copy(&mut file, &mut state)?;
    ensure!(
        format!("{:x}", state.finalize()) == hash.trim(),
        "{} did not match this release. Re-extract a clean copy.",
        path.display()
    );
    Ok(())
}
pub fn check(root: &Path, config: &Config, full: bool) -> Result<()> {
    let browser = root.join("Browser");
    verify(&browser.join("chrome.exe"), EXE_HASH)?;
    let runtime = browser.join(CHROMIUM);
    for name in [
        "chrome.dll",
        "resources.pak",
        "icudtl.dat",
        "chrome_elf.dll",
        "Locales/en-US.pak",
    ] {
        ensure!(
            runtime.join(name).is_file(),
            "Chromium {CHROMIUM} is incomplete. Missing {name}."
        );
    }
    if full {
        verify(&runtime.join("chrome.dll"), DLL_HASH)?;
    }
    if config.flash {
        verify(&root.join("Plugins/64bit.dll"), FLASH_HASH)?;
    }
    Ok(())
}
// Earlier portable releases explicitly saved <app>/Downloads. Chromium stores
// the previous executable as a UTF-16LE path alongside the profile, so a moved
// install can recognize that old default without guessing from the folder name.
fn old_install(user_data: &Path) -> Option<std::path::PathBuf> {
    let bytes = fs::read(user_data.join("Last Browser")).ok()?;
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect::<Vec<_>>();
    let name = String::from_utf16(&units).ok()?;
    let path = Path::new(name.trim_end_matches('\0'));
    if !path.ends_with("Browser/chrome.exe") {
        return None;
    }
    Some(path.parent()?.parent()?.to_owned())
}

fn save_json(target: &Path, val: &Value, previous: Option<&[u8]>) -> Result<()> {
    let mut file = NamedTempFile::new_in(target.parent().context("Invalid preferences path")?)?;
    serde_json::to_writer(&mut file, val)?;
    file.as_file().sync_all()?;
    if let Some(previous) = previous {
        ensure!(
            fs::read(target)? == previous,
            "Close all browser windows before upgrading."
        );
        file.persist(target)?;
        return Ok(());
    }
    match file.persist_noclobber(target) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn initialize_single_user(root: &Path, user_data: &Path, target: &Path) -> Result<()> {
    // Run once before the first single-user launch. Do not mutate live settings on
    // later launches or remove other profiles, login data or encryption keys.
    let marker = user_data.join("Default/FlashBrowserSingleUser");
    if marker.try_exists()? {
        return Ok(());
    }
    let state = user_data.join("Local State");
    let previous = if state.try_exists()? {
        Some(fs::read(&state)?)
    } else {
        None
    };
    let mut local: Value = match &previous {
        Some(bytes) => serde_json::from_slice(bytes)?,
        None => json!({}),
    };
    ensure!(
        local.is_object() && (local["profile"].is_null() || local["profile"].is_object()),
        "Invalid Chromium Local State."
    );
    let profile = &mut local["profile"];
    profile["add_person_enabled"] = json!(false);
    profile["browser_guest_enabled"] = json!(false);
    profile["show_picker_on_startup"] = json!(false);
    profile["last_used"] = json!("Default");
    save_json(&state, &local, previous.as_deref())?;

    if target.try_exists()? {
        let before = fs::read(target)?;
        let mut prefs: Value = serde_json::from_slice(&before)?;
        let old = old_install(user_data);
        let is_local = |v: &Value| {
            v.as_str().is_some_and(|path| {
                let path = Path::new(path);
                path == root.join("Downloads")
                    || old.as_ref().is_some_and(|p| path == p.join("Downloads"))
            })
        };
        let mut modified = false;
        if is_local(&prefs["download"]["default_directory"]) {
            if let Some(download) = prefs["download"].as_object_mut() {
                download.remove("default_directory");
                download.remove("directory_upgrade");
                download.insert("prompt_for_download".into(), json!(false));
                modified = true;
            }
        }
        if is_local(&prefs["savefile"]["default_directory"]) {
            if let Some(save) = prefs["savefile"].as_object_mut() {
                save.remove("default_directory");
                modified = true;
            }
        }
        if modified {
            save_json(target, &prefs, Some(&before))?;
        }
    }
    fs::write(marker, b"1")?;
    Ok(())
}

// Chromium 87 drops ordinary Flash exceptions on exit. Its per-profile
// plugin allow list accepts scheme patterns. Leave local files on Ask first.
// The settings below are confined to the portable profile.
fn apply_options(prefs: &mut Value, sites: &[String]) -> Result<bool> {
    fn put(root: &mut Value, path: &[&str], value: Value) -> Result<bool> {
        let mut cursor = root;
        for key in path {
            ensure!(
                cursor.is_null() || cursor.is_object(),
                "Invalid Chromium preferences."
            );
            cursor = &mut cursor[*key];
        }
        if *cursor == value {
            return Ok(false);
        }
        *cursor = value;
        Ok(true)
    }
    let mut changed = put(
        prefs,
        &["profile", "managed_plugins_allowed_for_urls"],
        json!(sites),
    )?;
    changed |= put(
        prefs,
        &["plugins", "run_all_flash_in_allow_mode"],
        json!(!sites.is_empty()),
    )?;
    // Chromium uses this for both print commands and scripted printing.
    // Apply it to existing portable profiles as well as new profiles.
    changed |= put(prefs, &["printing", "enabled"], json!(false))?;
    // The built-in engine list in Chromium 87 is revision 123. Revision
    // 124 makes Chromium reconcile its existing providers on upgrade.
    let engines: Value = serde_json::from_str(include_str!("../assets/google.json"))?;
    changed |= put(prefs, &["search_provider_overrides"], engines)?;
    changed |= put(prefs, &["search_provider_overrides_version"], json!(124))?;
    // Clear an old selection so Chromium uses the single fallback provider.
    // Keep any other keys and do not touch the system browser or its policies.
    for (section, key) in [
        ("default_search_provider", "synced_guid"),
        ("default_search_provider_data", "template_url_data"),
    ] {
        if let Some(object) = prefs.get_mut(section).and_then(Value::as_object_mut) {
            changed |= object.remove(key).is_some();
        }
    }
    Ok(changed)
}

fn seed_profile(root: &Path, sites: &[String]) -> Result<()> {
    let data = root.join("Data");
    let profile = data.join("User Data/Default");
    for folder in [&profile, &data.join("Cache")] {
        fs::create_dir_all(folder)?;
    }
    let target = profile.join("Preferences");
    initialize_single_user(root, &data.join("User Data"), &target)?;
    // Reapply only the legacy browser restrictions. Preserve the user's
    // bookmarks, site data, stored credentials and all unrelated preferences.
    if target.try_exists()? {
        let before = fs::read(&target)?;
        let mut prefs: Value = serde_json::from_slice(&before)?;
        ensure!(prefs.is_object(), "Invalid browser preferences.");
        let mut changed = false;
        for (section, key) in [
            ("bookmark_bar", "show_apps_shortcut"),
            ("profile", "password_manager_enabled"),
            ("", "credentials_enable_service"),
            ("", "credentials_enable_autosignin"),
        ] {
            let object = if section.is_empty() {
                &mut prefs
            } else {
                &mut prefs[section]
            };
            ensure!(
                object.is_null() || object.is_object(),
                "Invalid browser preferences."
            );
            if object[key] != false {
                object[key] = json!(false);
                changed = true;
            }
        }
        changed |= apply_options(&mut prefs, sites)?;
        if changed {
            save_json(&target, &prefs, Some(&before))?;
        }
        return Ok(());
    }
    // 5 is DETECT_IMPORTANT_CONTENT, Chromium 87's "Ask first" for Flash.
    // This fresh profile has no legacy extension toolbar to migrate. Chromium
    // otherwise turns its initial visible actions into pins.
    let mut prefs = json!({
        "browser":{"show_home_button":true,"check_default_browser":false},
        "bookmark_bar":{"show_on_all_tabs":false,"show_apps_shortcut":false},
        "extensions":{"pinned_extension_migration":true,"pinned_extensions":[]},
        "homepage_is_newtabpage":true,
        "signin":{"allowed_on_next_startup":false,"allowed":false},
        "search":{"suggest_enabled":false},
        "url_keyed_anonymized_data_collection":{"enabled":false},
        "autofill":{"credit_card_enabled":false,"profile_enabled":false},
        "payments":{"can_make_payment_enabled":false},
        "credentials_enable_service":false,
        "credentials_enable_autosignin":false,
        "profile":{"password_manager_enabled":false,"default_content_setting_values":{"plugins":5}},
        // Chromium consults the Windows Downloads known folder, including redirection.
        "download":{"prompt_for_download":false}
    });
    apply_options(&mut prefs, sites)?;
    save_json(&target, &prefs, None)
}
fn switch(name: &str, path: &Path) -> OsString {
    let mut arg = OsString::from(name);
    arg.push(path);
    arg
}
pub fn launch_plan(root: &Path, config: &Config, inputs: &[OsString]) -> Result<Command> {
    let mut chrome = Command::new(root.join("Browser/chrome.exe"));
    chrome
        .current_dir(root)
        .arg(switch("--user-data-dir=", &root.join("Data/User Data")))
        .arg(switch("--disk-cache-dir=", &root.join("Data/Cache")))
        .args([
            "--profile-directory=Default",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-mode",
        ]);
    let sites = config.automatic_sites()?;
    let features = if sites.iter().any(|s| s.ends_with("://*")) {
        "FlashDeprecationWarning,DisallowWildcardsInPluginContentSettings"
    } else {
        "FlashDeprecationWarning"
    };
    // Use the bundled New Tab WebUI without registering a URL override.
    if config.home {
        chrome.arg("--enable-features=NtpWebUI");
        chrome.arg(format!("--disable-features={features}"));
    } else {
        chrome.arg(format!("--disable-features={features},NtpWebUI"));
    }
    let plugins = crate::extensions::scan(root)?;
    if !plugins.is_empty() {
        chrome.arg(format!("--load-extension={}", plugins.join(",")));
    }
    if config.flash {
        chrome
            .arg(switch(
                "--ppapi-flash-path=",
                &root.join("Plugins/64bit.dll"),
            ))
            .arg(format!("--ppapi-flash-version={FLASH}"))
            .arg("--allow-outdated-plugins");
    } else {
        // An explicit empty path suppresses Chromium's system plug-in fallback.
        chrome.args(["--disable-bundled-ppapi-flash", "--ppapi-flash-path="]);
    }
    let mut pages = Vec::new();
    for arg in inputs {
        let s = arg.to_str().context("Invalid input path")?;
        let page = match s {
            "--incognito" => {
                chrome.arg(s);
                continue;
            }
            "--extensions" => "chrome://extensions/".into(),
            "--flash-settings" => "chrome://settings/content/flash".into(),
            "--test-flash" if config.flash => player(root, None)?,
            "--test-flash" => bail!("Flash is disabled in portable.json."),
            _ if s.starts_with('-') => bail!("Unknown Flash Browser option: {s}"),
            _ if s.starts_with("https://") || s.starts_with("http://") => {
                let url = Url::parse(s)?;
                ensure!(
                    url.has_host() && url.username().is_empty() && url.password().is_none(),
                    "Enter a URL without a username or password."
                );
                url.to_string()
            }
            _ => {
                ensure!(config.flash, "Flash is disabled in portable.json.");
                player(root, Some(Path::new(s)))?
            }
        };
        pages.push(page);
    }
    seed_profile(root, &sites).context("Choose a writable location for Flash Browser.")?;
    chrome.args(pages);
    Ok(chrome)
}

fn file_url(path: &Path) -> Result<String> {
    Url::from_file_path(path)
        .map(String::from)
        .map_err(|_| anyhow::anyhow!("Invalid file path"))
}
fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
// Standalone SWFs are embedded in a local HTML document so Chromium doesn't
// treat a direct SWF navigation as a download. There is no listening HTTP port.
fn player(root: &Path, source: Option<&Path>) -> Result<String> {
    let dir = root.join("Data/Player");
    fs::create_dir_all(&dir)?;
    let (path, name, tip) = if let Some(src) = source {
        ensure!(
            src.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("swf"))
                && src.is_file(),
            "Drop a local .swf file on FlashBrowser.exe or enter an HTTP(S) URL."
        );
        let mut header = [0; 8];
        fs::File::open(src)?.read_exact(&mut header)?;
        ensure!(
            matches!(&header[..3], b"FWS" | b"CWS" | b"ZWS"),
            "The selected file has no SWF header."
        );
        let path = std::path::absolute(src)?;
        let title = src
            .file_name()
            .context("No SWF name")?
            .to_string_lossy()
            .to_string();
        (
            path,
            title,
            "Allow Flash only for trusted files. Press F11 for full screen.",
        )
    } else {
        let path = dir.join("check.swf");
        fs::write(&path, include_bytes!("../assets/check.swf"))?;
        (
            path,
            "Flash playback test".into(),
            "A large white check mark on a green background means Flash rendered the movie.",
        )
    };
    let url = file_url(&path)?;
    let key = format!("{:x}", Sha256::digest(url.as_bytes()));
    let page = dir.join(format!("{}.html", &key[..24]));
    let html_page = include_str!("../assets/player.html")
        .replace("{{TIP}}", tip)
        .replace("{{URL}}", &html(&url))
        .replace("{{TITLE}}", &html(&name));
    let mut temp = NamedTempFile::new_in(&dir)?;
    temp.write_all(html_page.as_bytes())?;
    temp.persist(&page)?;
    file_url(&page)
}
