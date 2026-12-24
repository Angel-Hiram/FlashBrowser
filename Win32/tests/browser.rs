use anyhow::Result;
use flash_browser::browser::{launch_plan, Config};
use serde_json::Value;
use std::{ffi::OsString, fs, path::Path};
use url::Url;
fn config() -> Config {
    serde_json::from_str(include_str!("../portable.json")).unwrap()
}
fn args(root: &Path, cfg: &Config, inputs: &[OsString]) -> Result<Vec<String>> {
    Ok(launch_plan(root, cfg, inputs)?
        .get_args()
        .map(|s| s.to_string_lossy().into_owned())
        .collect())
}
#[test]
fn portable_profile_and_user_overrides() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("Flash Browser é");
    fs::create_dir_all(&dir)?;
    let launch = args(
        &dir,
        &config(),
        &["--flash-settings".into(), "--incognito".into()],
    )?;
    assert!(launch.contains(&format!(
        "--user-data-dir={}",
        dir.join("Data/User Data").display()
    )));
    assert!(launch.contains(&format!(
        "--ppapi-flash-path={}",
        dir.join("Plugins/32bit.dll").display()
    )));
    for flag in [
        "--ppapi-flash-version=32.0.0.371",
        "--disable-features=FlashDeprecationWarning,DisallowWildcardsInPluginContentSettings",
        "--incognito",
        "chrome://settings/content/flash",
        "--allow-outdated-plugins",
    ] {
        assert!(launch.iter().any(|v| v == flag));
    }
    for flag in [
        "--disable-gpu",
        "--no-sandbox",
        "--ignore-certificate-errors",
        "--disable-web-security",
        "--disable-site-isolation-trials",
        "--remote-debugging-port",
    ] {
        assert!(!launch.iter().any(|v| v.starts_with(flag)));
    }
    let prefs = dir.join("Data/User Data/Default/Preferences");
    let first: Value = serde_json::from_slice(&fs::read(&prefs)?)?;
    assert_eq!(
        first["profile"]["default_content_setting_values"]["plugins"],
        5
    );
    for path in [
        "/signin/allowed_on_next_startup",
        "/signin/allowed",
        "/search/suggest_enabled",
        "/url_keyed_anonymized_data_collection/enabled",
        "/autofill/credit_card_enabled",
        "/payments/can_make_payment_enabled",
        "/credentials_enable_service",
        "/credentials_enable_autosignin",
        "/autofill/profile_enabled",
    ] {
        assert_eq!(first.pointer(path), Some(&Value::Bool(false)), "{path}");
    }
    assert_eq!(first["bookmark_bar"]["show_apps_shortcut"], false);
    assert_eq!(first["bookmark_bar"]["show_on_all_tabs"], false);
    assert_eq!(first["extensions"]["pinned_extension_migration"], true);
    assert_eq!(
        first["extensions"]["pinned_extensions"],
        serde_json::json!([])
    );
    let mut changed = first.clone();
    changed["custom"] = serde_json::json!(123);
    changed["bookmark_bar"]["show_on_all_tabs"] = serde_json::json!(true);
    changed["extensions"]["pinned_extensions"] = serde_json::json!(["other"]);
    let changed = serde_json::to_string_pretty(&changed)?;
    fs::write(&prefs, &changed)?;
    let moved = temp.path().join("Another Location");
    fs::rename(&dir, &moved)?;
    let launch = args(&moved, &config(), &[])?;
    assert!(!launch.join(" ").contains("Browser é"));
    assert_eq!(
        fs::read_to_string(moved.join("Data/User Data/Default/Preferences"))?,
        changed
    );
    Ok(())
}
#[test]
fn flags_and_extension_validation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut cfg = config();
    for input in [
        "--disable-gpu",
        "--no-sandbox",
        "--load-extension=a",
        "--software",
        "--passwords",
        "javascript:alert(1)",
        "https://name:pw@example.org",
        "data:text/html,hello",
    ] {
        assert!(args(root, &cfg, &[input.into()]).is_err());
    }
    for bad in ["..", "../X", "X,Y", "X/Z", "X\\Z", "C:foo"] {
        cfg.extensions = vec![bad.into()];
        assert!(!args(root, &cfg, &[])?
            .join(" ")
            .contains("--load-extension"));
    }
    let ext = root.join("Extensions/Example");
    fs::create_dir_all(&ext)?;
    cfg.extensions = vec!["Example".into()];
    for bad in [
        r#"{"manifest_version":3}"#,
        r#"{"manifest_version":2,"minimum_chrome_version":"88"}"#,
    ] {
        fs::write(ext.join("manifest.json"), bad)?;
        assert!(!args(root, &cfg, &[])?
            .join(" ")
            .contains("--load-extension"));
    }
    fs::write(
        ext.join("manifest.json"),
        r#"{"name":"Sample","manifest_version":2,"version":"1"}"#,
    )?;
    cfg.flash = false;
    let launch = args(root, &cfg, &["https://example.org/a b".into()])?;
    assert!(!launch
        .iter()
        .any(|s| s.contains("32bit.dll") || s.contains("allow-outdated")));
    assert!(launch.contains(&format!("--load-extension={}", ext.display())));
    assert!(launch.contains(&"https://example.org/a%20b".to_string()));
    assert!(args(root, &cfg, &["--test-flash".into()]).is_err());
    Ok(())
}
#[test]
fn local_player_escapes_filenames_and_filters_bad_files() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let site = root.join("cats & dogs #1.SWF");
    fs::write(&site, b"no flash")?;
    assert!(args(root, &config(), &[site.clone().into_os_string()]).is_err());
    fs::write(&site, include_bytes!("../assets/check.swf"))?;
    let cmd = args(
        root,
        &config(),
        &[site.into_os_string(), "--test-flash".into()],
    )?;
    let page = Url::parse(&cmd[cmd.len() - 2])?.to_file_path().unwrap();
    let body = fs::read_to_string(page)?;
    assert!(body.contains("cats &amp; dogs #1.SWF"));
    assert!(body.contains("dogs%20%231.SWF"));
    assert!(body.contains("allowScriptAccess=\"never\""));
    let movie = fs::read(root.join("Data/Player/check.swf"))?;
    assert_eq!(&movie[..3], b"FWS");
    assert_eq!(
        u32::from_le_bytes(movie[4..8].try_into()?) as usize,
        movie.len()
    );
    Ok(())
}

#[test]
fn home_loads_by_default_and_can_be_turned_off() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut cfg = config();
    assert!(cfg.home);
    let launch = args(root, &cfg, &[])?;
    assert!(launch.contains(&"--enable-features=NtpWebUI".to_owned()));
    assert!(!launch.iter().any(|arg| arg.starts_with("--load-extension")));
    cfg.home = false;
    let launch = args(root, &cfg, &[])?;
    assert!(launch
        .iter()
        .any(|arg| arg.starts_with("--disable-features=") && arg.ends_with(",NtpWebUI")));
    assert!(!launch.iter().any(|arg| arg.starts_with("--load-extension")));
    Ok(())
}

#[test]
fn single_user_and_system_downloads() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let launch = args(root, &config(), &[])?;
    assert!(launch.contains(&"--profile-directory=Default".to_string()));
    assert!(!root.join("Downloads").exists());
    let data = root.join("Data/User Data");
    let state: Value = serde_json::from_slice(&fs::read(data.join("Local State"))?)?;
    for flag in [
        "add_person_enabled",
        "browser_guest_enabled",
        "show_picker_on_startup",
    ] {
        assert_eq!(state["profile"][flag], false);
    }
    let first: Value = serde_json::from_slice(&fs::read(data.join("Default/Preferences"))?)?;
    assert!(first.pointer("/download/default_directory").is_none());
    assert_eq!(first["download"]["prompt_for_download"], false);
    Ok(())
}

#[test]
fn upgrade_preserves_data_and_moves_only_the_old_download_default() -> Result<()> {
    for moved in [true, false] {
        for custom in [true, false] {
            let tmp = tempfile::tempdir()?;
            let root = tmp.path().join("New App");
            let old = if moved {
                tmp.path().join("Old é")
            } else {
                root.clone()
            };
            let data = root.join("Data/User Data");
            let old_downloads = old.join("Downloads");
            let dest = if custom {
                tmp.path().join("Personal/Downloads")
            } else {
                old_downloads.clone()
            };
            let prefs = data.join("Default/Preferences");
            fs::create_dir_all(prefs.parent().unwrap())?;
            fs::create_dir_all(&old_downloads)?;
            fs::write(old_downloads.join("sample.txt"), "saved")?;
            fs::write(
                data.join("Last Browser"),
                old.join("Browser/chrome.exe")
                    .to_str()
                    .unwrap()
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            )?;
            fs::write(
                data.join("Local State"),
                r#"{"profile":{"add_person_enabled":true,"info_cache":{"Profile 2":{"name":"Existing"}}},"other":42}"#,
            )?;
            fs::write(
                &prefs,
                serde_json::to_vec(&serde_json::json!({
                  "download":{"default_directory":dest,"prompt_for_download":true,"keep":1},
                  "savefile":{"default_directory":dest},"theme":"dark"
                }))?,
            )?;
            args(&root, &config(), &[])?;
            let local: Value = serde_json::from_slice(&fs::read(data.join("Local State"))?)?;
            assert_eq!(local["other"], 42);
            assert_eq!(
                local["profile"]["info_cache"]["Profile 2"]["name"],
                "Existing"
            );
            assert_eq!(local["profile"]["add_person_enabled"], false);
            let result: Value = serde_json::from_slice(&fs::read(&prefs)?)?;
            assert_eq!(result["theme"], "dark");
            assert_eq!(result["download"]["keep"], 1);
            for section in ["download", "savefile"] {
                let folder = &result[section]["default_directory"];
                if custom {
                    assert_eq!(folder, &serde_json::json!(dest));
                } else {
                    assert!(folder.is_null());
                }
            }
            assert_eq!(result["download"]["prompt_for_download"], custom);
            assert_eq!(
                fs::read_to_string(old_downloads.join("sample.txt"))?,
                "saved"
            );
        }
    }
    Ok(())
}

#[test]
fn migrate_apps_shortcut() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let profile = dir.join("Data/User Data/Default");
    fs::create_dir_all(&profile)?;
    fs::write(profile.join("FlashBrowserSingleUser"), "1")?;
    let path = profile.join("Preferences");
    fs::write(
        &path,
        r#"{"credentials_enable_service":true,"credentials_enable_autosignin":true,"profile":{"password_manager_enabled":true},"bookmark_bar":{"show_apps_shortcut":true,"show_on_all_tabs":true},"other":42}"#,
    )?;
    args(dir, &config(), &[])?;
    let prefs: Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert_eq!(prefs["bookmark_bar"]["show_apps_shortcut"], false);
    assert_eq!(prefs["bookmark_bar"]["show_on_all_tabs"], true);
    assert_eq!(prefs["credentials_enable_service"], false);
    assert_eq!(prefs["credentials_enable_autosignin"], false);
    assert_eq!(prefs["profile"]["password_manager_enabled"], false);
    assert_eq!(prefs["other"], 42);
    Ok(())
}

#[test]
fn flash_sites_and_home_preferences() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let target = root.join("Data/User Data/Default/Preferences");
    let read = || -> Result<Value> { Ok(serde_json::from_slice(&fs::read(&target)?)?) };
    let mut cfg = config();
    cfg.home = false;
    args(root, &cfg, &[])?;
    let mut first = read()?;
    assert!(first["extensions"]["settings"].is_null());
    assert_eq!(
        first["profile"]["managed_plugins_allowed_for_urls"],
        serde_json::json!(["http://*", "https://*"])
    );
    assert_eq!(first["plugins"]["run_all_flash_in_allow_mode"], true);
    first["extensions"]["settings"]["other"]["ack_ntp_bubble"] = serde_json::json!(false);
    fs::write(&target, serde_json::to_vec(&first)?)?;
    cfg.home = true;
    cfg.flash_sites = vec!["https://www.macrojuegos.com".into()];
    let launch = args(root, &cfg, &[])?;
    assert!(!launch.join(" ").contains("DisallowWildcards"));
    let one = read()?;
    assert_eq!(
        one["profile"]["managed_plugins_allowed_for_urls"],
        serde_json::json!(["https://www.macrojuegos.com:443"])
    );
    assert!(one["extensions"]["settings"]["inihjjjdcjnccgaoejhejgelidfcicjj"].is_null());
    assert_eq!(
        one["extensions"]["settings"]["other"]["ack_ntp_bubble"],
        false
    );
    cfg.flash_sites.clear();
    args(root, &cfg, &[])?;
    assert_eq!(
        read()?["profile"]["managed_plugins_allowed_for_urls"],
        serde_json::json!([])
    );
    for invalid in [
        "*",
        "file:///",
        "https://*.test",
        "https://test/p",
        "https://u@test/",
    ] {
        cfg.flash_sites = vec![invalid.into()];
        assert!(args(root, &cfg, &[]).is_err());
    }
    cfg = config();
    cfg.flash = false;
    args(root, &cfg, &[])?;
    assert_eq!(read()?["plugins"]["run_all_flash_in_allow_mode"], false);
    assert_eq!(
        read()?["profile"]["managed_plugins_allowed_for_urls"],
        serde_json::json!([])
    );
    Ok(())
}

#[test]
fn google_is_the_only_bundled_provider() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let target = tmp.path().join("Data/User Data/Default/Preferences");
    let read = || -> Result<Value> { Ok(serde_json::from_slice(&fs::read(&target)?)?) };
    args(tmp.path(), &config(), &[])?;
    let mut prefs = read()?;
    let providers = prefs["search_provider_overrides"].clone();
    assert_eq!(providers.as_array().unwrap().len(), 1);
    assert_eq!(providers[0]["name"], "Google");
    assert_eq!(providers[0]["id"], 1);
    assert!(providers[0]["search_url"]
        .as_str()
        .unwrap()
        .starts_with("{google:baseURL}search?q={searchTerms}"));
    prefs["default_search_provider"] = serde_json::json!({"synced_guid":"other", "keep":42});
    prefs["default_search_provider_data"] =
        serde_json::json!({"template_url_data":{"prepopulate_id":3}});
    prefs["search_provider_overrides"] = serde_json::json!([]);
    prefs["search_provider_overrides_version"] = serde_json::json!(123);
    fs::write(&target, serde_json::to_vec(&prefs)?)?;
    for _ in 0..2 {
        args(tmp.path(), &config(), &[])?;
        let after = read()?;
        assert_eq!(after["search_provider_overrides"], providers);
        assert_eq!(after["search_provider_overrides_version"], 124);
        assert_eq!(after["default_search_provider"]["keep"], 42);
        assert!(after["default_search_provider"]["synced_guid"].is_null());
        assert!(after["default_search_provider_data"]["template_url_data"].is_null());
    }
    Ok(())
}

#[test]
fn printing_stays_disabled_across_upgrades() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let prefs = root.join("Data/User Data/Default/Preferences");
    args(root, &config(), &[])?;
    let mut data: Value = serde_json::from_slice(&fs::read(&prefs)?)?;
    assert_eq!(data["printing"]["enabled"], false);
    for previous in [serde_json::json!({}), serde_json::json!({"enabled":true})] {
        data["printing"] = previous;
        data["printing"]["other"] = serde_json::json!(42);
        fs::write(&prefs, serde_json::to_vec(&data)?)?;
        args(root, &config(), &["--incognito".into()])?;
        data = serde_json::from_slice(&fs::read(&prefs)?)?;
        assert_eq!(data["printing"]["enabled"], false);
        assert_eq!(data["printing"]["other"], 42);
    }
    Ok(())
}
