use anyhow::Result;
use flash_browser::extensions::scan;
use serde_json::Value;
use std::{fs, path::Path};
use tempfile::tempdir;

const RSA: &[u8] = include_bytes!("samples/rsa.crx");
const UPGRADE: &[u8] = include_bytes!("samples/upgrade.crx");
fn read_manifest(p: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(
        Path::new(p).join("manifest.json"),
    )?)?)
}

#[test]
fn add_replace_remove() -> Result<()> {
    let tmp = tempdir()?;
    let root = tmp.path();
    let dir = root.join("Extensions");
    assert!(scan(root)?.is_empty());
    fs::create_dir(dir.join("A folder"))?;
    fs::write(
        dir.join("A folder/manifest.json"),
        br#"{"name":"A","version":"1","manifest_version":2}"#,
    )?;
    fs::write(dir.join("B.CRX"), RSA)?;
    fs::write(dir.join("legacy.crx"), include_bytes!("samples/legacy.crx"))?;
    fs::write(dir.join("curve.crx"), include_bytes!("samples/ec.crx"))?;
    let paths = scan(root)?;
    assert_eq!(paths.len(), 4);
    assert_eq!(scan(root)?, paths);
    fs::remove_file(dir.join("curve.crx"))?;
    fs::remove_file(dir.join("legacy.crx"))?;
    fs::rename(dir.join("A folder"), root.join("moved"))?;
    let old = scan(root)?;
    assert_eq!(old.len(), 1);
    let m = read_manifest(&old[0])?;
    assert_eq!(m["version"], "1.0");
    assert!(m["key"].is_string());
    assert!(!Path::new(&old[0]).join("_metadata").exists());
    fs::write(dir.join("Update.crx"), UPGRADE)?;
    let new = scan(root)?;
    assert_eq!(new.len(), 1);
    let n = read_manifest(&new[0])?;
    assert_eq!(n["version"], "2.0");
    assert_eq!(n["key"], m["key"]);
    fs::remove_file(dir.join("Update.crx"))?;
    fs::write(dir.join("B.CRX"), UPGRADE)?;
    assert_eq!(scan(root)?, new);
    fs::remove_file(dir.join("B.CRX"))?;
    assert!(scan(root)?.is_empty());
    Ok(())
}
#[test]
fn reject_bad_files_without_blocking_good_ones() -> Result<()> {
    let tmp = tempdir()?;
    let root = tmp.path();
    let dir = root.join("Extensions");
    fs::create_dir(&dir)?;
    let mut corrupt = RSA.to_vec();
    *corrupt.last_mut().unwrap() ^= 1;
    fs::write(dir.join("tampered.crx"), corrupt)?;
    fs::write(dir.join("not-a-crx.crx"), b"zip")?;
    fs::write(
        dir.join("traversal.crx"),
        include_bytes!("samples/escape.crx"),
    )?;
    fs::write(dir.join("mv3.crx"), include_bytes!("samples/mv3.crx"))?;
    fs::write(dir.join("OK.crx"), RSA)?;
    let paths = scan(root)?;
    assert_eq!(paths.len(), 1);
    let log = fs::read_to_string(root.join("Data/Extensions.log"))?;
    assert!(
        log.contains("signature verification failed")
            && log.contains("Unsafe archive")
            && log.contains("Manifest V2")
    );
    assert!(!root.join("Data/Crx/outside").exists());
    fs::write(Path::new(&paths[0]).join("js/start.js"), b"changed")?;
    assert!(scan(root)?.is_empty());
    Ok(())
}
