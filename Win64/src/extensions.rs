//! Local, restart-time discovery. Never fetch updates or execute an installer.
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

const MIB: u64 = 1024 * 1024;
const LIMIT: u64 = 256 * MIB;
type Version = [u32; 4];
struct Extension {
    path: PathBuf,
    key: Option<String>,
    version: Version,
    source: String,
}

fn version(s: &str) -> Result<Version> {
    let mut v = [0; 4];
    for (i, n) in s.split('.').enumerate() {
        ensure!(
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()),
            "Invalid version"
        );
        *v.get_mut(i).context("Invalid version")? = n.parse::<u16>()? as u32;
    }
    Ok(v)
}
fn manifest(bytes: &[u8]) -> Result<(Value, Version)> {
    ensure!(bytes.len() <= 4 * MIB as usize, "Oversized manifest");
    let m: Value = serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
        .context("Invalid manifest.json")?;
    ensure!(
        m["manifest_version"] == 2,
        "Requires a Manifest V2 extension"
    );
    if let Some(min) = m.get("minimum_chrome_version") {
        ensure!(
            version(min.as_str().context("Invalid minimum version")?)? <= [87, 0, 4280, 141],
            "Requires Chromium {min}"
        );
    }
    ensure!(
        m["name"].as_str().is_some_and(|s| !s.trim().is_empty()),
        "Missing name"
    );
    let v = version(m["version"].as_str().context("Missing version")?)?;
    ensure!(v != [0; 4], "Invalid extension version");
    Ok((m, v))
}
fn ordinary(path: &Path) -> Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    ensure!(
        !meta.is_symlink() && (meta.is_dir() || meta.is_file()),
        "Links and special files are unsupported"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "Reparse points are unsupported"
        );
    }
    Ok(meta)
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    ensure!(ordinary(path)?.is_file(), "Expected a file");
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "File too large");
    Ok(bytes)
}
// Reject links inside unpacked extensions and unexpected files in an existing
// extraction. A cached directory must still match the signed package exactly.
fn inventory(
    root: &Path,
    dir: &Path,
    files: &mut HashSet<PathBuf>,
    left: &mut usize,
) -> Result<()> {
    ensure!(ordinary(dir)?.is_dir(), "Not a directory");
    ensure!(
        dir.strip_prefix(root)?.components().count() <= 48,
        "Too many subdirectories"
    );
    for entry in fs::read_dir(dir)? {
        *left = left.checked_sub(1).context("Too many files")?;
        let p = entry?.path();
        if ordinary(&p)?.is_dir() {
            inventory(root, &p, files, left)?;
        } else {
            files.insert(p.strip_prefix(root)?.to_owned());
        }
    }
    Ok(())
}
fn tree(dir: &Path) -> Result<HashSet<PathBuf>> {
    let mut files = HashSet::new();
    let mut remaining = 30000;
    inventory(dir, dir, &mut files, &mut remaining)?;
    Ok(files)
}
fn safe_component(s: &str) -> bool {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let numbered_device = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n));
    !s.is_empty()
        && !s.ends_with([' ', '.'])
        && !s
            .chars()
            .any(|c| c.is_control() || "\\:<>\"|?*".contains(c))
        && !matches!(
            stem.as_str(),
            "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !numbered_device
}
fn package(root: &Path, source: &Path) -> Result<(PathBuf, String, Version)> {
    let raw = read(source, 96 * MIB)?;
    let (key, payload) = crate::crx::unpack(&raw)?;
    let public = STANDARD.encode(&key);
    let mut zip = ZipArchive::new(Cursor::new(payload))?;
    ensure!(
        zip.len() <= 20000 && !zip.has_overlapping_files()?,
        "Invalid or oversized archive"
    );
    let cache = root.join("Data/Crx");
    fs::create_dir_all(&cache)?;
    ordinary(&root.join("Data"))?;
    ordinary(&cache)?;
    let dest = cache.join(&format!("{:x}", Sha256::digest(&raw))[..32]);
    let staging = if dest.try_exists()? {
        None
    } else {
        Some(tempfile::tempdir_in(&cache)?)
    };
    let mut existing = if staging.is_none() {
        tree(&dest)?
    } else {
        HashSet::new()
    };
    let mut remaining = LIMIT;
    let mut found = None;
    let mut seen = HashSet::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name().strip_suffix('/').unwrap_or(entry.name());
        ensure!(
            name.split('/').count() <= 48
                && name.split('/').all(safe_component)
                && !entry.is_symlink()
                && !entry.encrypted(),
            "Unsafe archive path or type"
        );
        ensure!(seen.insert(name.to_lowercase()), "Duplicate archive path");
        if entry.is_dir()
            || name
                .split('/')
                .next()
                .unwrap()
                .eq_ignore_ascii_case("_metadata")
        {
            continue;
        }
        let rel = PathBuf::from(name);
        let size = entry.size();
        ensure!(
            size <= 96 * MIB && size <= remaining,
            "Extension exceeds size limit"
        );
        remaining -= size;
        let mut bytes = Vec::new();
        (&mut entry).take(size + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 == size, "Wrong file size");
        if rel == Path::new("manifest.json") {
            let (mut m, v) = manifest(&bytes)?;
            // Chromium derives the unpacked ID from this public key, not the
            // filename or portable drive letter. Ignore any conflicting key.
            m["key"] = Value::String(public.clone());
            bytes = serde_json::to_vec(&m)?;
            found = Some(v);
        }
        if let Some(dir) = &staging {
            let p = dir.path().join(&rel);
            fs::create_dir_all(p.parent().context("Invalid path")?)?;
            fs::File::create_new(p)?.write_all(&bytes)?;
        } else {
            ensure!(
                existing.remove(&rel) && read(&dest.join(&rel), bytes.len() as u64)? == bytes,
                "Changed extraction. Close the browser and clear Data/Crx"
            );
        }
    }
    let v = found.context("Missing manifest.json at package root")?;
    ensure!(
        existing.is_empty(),
        "Unexpected cached files. Close the browser and clear Data/Crx"
    );
    if let Some(dir) = staging {
        fs::rename(dir.path(), &dest).context("Cannot save extracted extension")?;
    }
    Ok((dest, public, v))
}
fn candidate(root: &Path, p: &Path, source: String) -> Result<Extension> {
    if ordinary(p)?.is_dir() {
        tree(p)?;
        let (m, v) = manifest(&read(&p.join("manifest.json"), 4 * MIB)?)?;
        let key = m
            .get("key")
            .map(|k| -> Result<String> {
                let clean: String = k
                    .as_str()
                    .context("Invalid key")?
                    .split_whitespace()
                    .collect();
                let bytes = STANDARD.decode(clean)?;
                ensure!(!bytes.is_empty(), "Empty extension key");
                Ok(STANDARD.encode(bytes))
            })
            .transpose()?;
        Ok(Extension {
            path: p.into(),
            key,
            version: v,
            source,
        })
    } else {
        let (path, key, version) = package(root, p)?;
        Ok(Extension {
            path,
            key: Some(key),
            version,
            source,
        })
    }
}

pub fn scan(root: &Path) -> Result<Vec<String>> {
    let data = root.join("Data");
    fs::create_dir_all(&data)?;
    ordinary(&data)?;
    let inbox = root.join("Extensions");
    if !inbox.try_exists()? {
        fs::create_dir(&inbox)?;
    }
    let mut notes = vec![];
    let mut picked = BTreeMap::<String, Extension>::new();
    let mut candidates = Vec::new();
    if ordinary(&inbox).is_ok_and(|m| m.is_dir()) {
        for entry in fs::read_dir(&inbox)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("crx"))
                || path.is_dir()
            {
                candidates.push(path);
            }
        }
    } else {
        notes.push("Skipped Extensions directory (link or invalid path)".into());
    }
    candidates.sort();
    for p in candidates {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        match candidate(root, &p, name.clone()) {
            Err(e) => notes.push(format!("Skipped {name}: {e:#}")),
            Ok(ext) => {
                let id = ext
                    .key
                    .as_ref()
                    .map(|key| format!("key:{key}"))
                    .unwrap_or_else(|| format!("folder:{name}"));
                if let Some(old) = picked.get(&id) {
                    if old.version >= ext.version {
                        notes.push(format!("Skipped {name}: duplicate or older version"));
                        continue;
                    }
                    notes.push(format!("Skipped {}: newer version present", old.source));
                }
                picked.insert(id, ext);
            }
        }
    }
    let mut paths = Vec::new();
    let mut budget = 24000usize;
    for ext in picked.into_values() {
        let name = ext.source;
        let Some(dir) = ext.path.to_str().filter(|s| !s.contains(',')) else {
            notes.push(format!("Skipped {name}: invalid path or comma in path"));
            continue;
        };
        let Some(left) = budget.checked_sub(dir.encode_utf16().count() + 1) else {
            notes.push(format!("Skipped {name}: too many extension paths"));
            continue;
        };
        budget = left;
        paths.push(dir.to_owned());
        notes.push(format!("Selected {name}"));
    }
    notes.insert(
        0,
        format!("{} extension(s) selected for Chromium 87", paths.len()),
    );
    let mut report = tempfile::NamedTempFile::new_in(&data)?;
    report.write_all(notes.join("\r\n").as_bytes())?;
    report.persist(data.join("Extensions.log"))?;
    Ok(paths)
}
