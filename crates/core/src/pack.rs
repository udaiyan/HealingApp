//! `.healpack` export and import.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;

use crate::crypto::{sha256_bytes, sha256_file, sign_b64, verify_b64};
use crate::{CoreError, Result};

pub const FORMAT_VERSION: u32 = 1;
const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestHealer {
    pub id: String,
    pub name: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format_version: u32,
    pub healer: ManifestHealer,
    pub pack_version: i64,
    pub created_at: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone)]
pub struct Imported {
    pub manifest: Manifest,
    pub dir: PathBuf,
}

/// A path is safe when it is relative, uses forward slashes, has no `..`
/// or `.` segment, and no empty segment. `notes..txt` is a single segment
/// and stays valid; only standalone `.` and `..` segments are rejected.
pub fn is_safe_relative(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return false;
    }
    if path.contains('\0') {
        return false;
    }
    let p = Path::new(path);
    if !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return false;
    }
    !path
        .split('/')
        .any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

fn collect_files(root: &Path, current: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            collect_files(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|_| CoreError::Pack("file outside pack root".into()))?
                .to_string_lossy()
                .replace('\\', "/");
            if !is_safe_relative(&rel) {
                return Err(CoreError::Pack(format!("unsafe file name: {rel}")));
            }
            out.push((rel, path));
        }
    }
    Ok(())
}

/// Builds a signed pack from a working directory containing `content.db` and `media/`.
pub fn export_pack(
    out: &Path,
    work_dir: &Path,
    signing_key: &SigningKey,
    healer_id: &str,
    healer_name: &str,
    public_key_b64: &str,
    pack_version: i64,
) -> Result<Manifest> {
    let mut files = Vec::new();
    collect_files(work_dir, work_dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut entries = Vec::new();
    for (rel, abs) in &files {
        let size = std::fs::metadata(abs)?.len();
        if size > MAX_FILE_BYTES {
            return Err(CoreError::Pack(format!("file too large: {rel}")));
        }
        entries.push(ManifestFile {
            path: rel.clone(),
            size,
            sha256: sha256_file(abs)?,
        });
    }

    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        healer: ManifestHealer {
            id: healer_id.to_string(),
            name: healer_name.to_string(),
            public_key: public_key_b64.to_string(),
        },
        pack_version,
        created_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        files: entries,
    };

    let manifest_bytes = serde_json::to_vec(&manifest)?;
    let signature = sign_b64(signing_key, &manifest_bytes);

    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(out)?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    zw.start_file("manifest.json", opts)?;
    zw.write_all(&manifest_bytes)?;
    zw.start_file("signature", opts)?;
    zw.write_all(signature.as_bytes())?;
    for (rel, abs) in &files {
        zw.start_file(rel, opts)?;
        zw.write_all(&std::fs::read(abs)?)?;
    }
    zw.finish()?;
    Ok(manifest)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrustStore {
    /// healer id -> base64 public key
    pub keys: HashMap<String, String>,
}

impl TrustStore {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

pub fn import_pack(pack_path: &Path, dest: &Path, trust: &mut TrustStore) -> Result<Imported> {
    let file = std::fs::File::open(pack_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    // First pass: validate entry names, reject links and duplicates.
    let mut names = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let mode = entry.unix_mode().unwrap_or(0);
        if mode & 0o170000 == 0o120000 {
            return Err(CoreError::Pack(format!(
                "links are not allowed: {}",
                entry.name()
            )));
        }
        names.push(entry.name().to_string());
    }
    let mut seen = HashSet::new();
    for n in &names {
        if !seen.insert(n.clone()) {
            return Err(CoreError::Pack(format!("duplicate entry: {n}")));
        }
        if n != "manifest.json" && n != "signature" && !is_safe_relative(n) {
            return Err(CoreError::Pack(format!("unsafe path in pack: {n}")));
        }
    }

    // Read and verify the manifest.
    let mut manifest_bytes = Vec::new();
    archive
        .by_name("manifest.json")
        .map_err(|_| CoreError::Pack("missing manifest.json".into()))?
        .read_to_end(&mut manifest_bytes)?;

    let mut signature = String::new();
    archive
        .by_name("signature")
        .map_err(|_| CoreError::Pack("missing signature".into()))?
        .read_to_string(&mut signature)?;

    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
    if manifest.format_version != FORMAT_VERSION {
        return Err(CoreError::Pack(format!(
            "unsupported format version {}",
            manifest.format_version
        )));
    }

    verify_b64(
        &manifest.healer.public_key,
        &manifest_bytes,
        signature.trim(),
    )?;

    // If the healer is already known, the key must match.
    if let Some(known) = trust.keys.get(&manifest.healer.id) {
        if known != &manifest.healer.public_key {
            return Err(CoreError::Pack(
                "this healer's public key changed; import rejected".into(),
            ));
        }
    }

    // Every non-metadata entry must be listed.
    let listed: HashSet<&str> = manifest.files.iter().map(|f| f.path.as_str()).collect();
    for n in &names {
        if n != "manifest.json" && n != "signature" && !listed.contains(n.as_str()) {
            return Err(CoreError::Pack(format!("unlisted file in pack: {n}")));
        }
    }

    // Extract into a temp folder next to the destination.
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".import-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp)?;

    let mut total: u64 = 0;
    let result = (|| -> Result<()> {
        for f in &manifest.files {
            if !is_safe_relative(&f.path) {
                return Err(CoreError::Pack(format!(
                    "unsafe path in manifest: {}",
                    f.path
                )));
            }
            let mut zf = archive
                .by_name(&f.path)
                .map_err(|_| CoreError::Pack(format!("missing file: {}", f.path)))?;
            if zf.size() > MAX_FILE_BYTES {
                return Err(CoreError::Pack(format!("file too large: {}", f.path)));
            }
            let mut bytes = Vec::new();
            zf.read_to_end(&mut bytes)?;
            total += bytes.len() as u64;
            if total > MAX_TOTAL_BYTES {
                return Err(CoreError::Pack("pack is too large".into()));
            }
            if bytes.len() as u64 != f.size {
                return Err(CoreError::Pack(format!("size mismatch: {}", f.path)));
            }
            if sha256_bytes(&bytes) != f.sha256 {
                return Err(CoreError::Pack(format!("hash mismatch: {}", f.path)));
            }
            let target = tmp.join(&f.path);
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&target, &bytes)?;
        }
        Ok(())
    })();

    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }

    if dest.exists() {
        std::fs::remove_dir_all(dest)?;
    }
    std::fs::rename(&tmp, dest)?;

    // Only trust the key once the import has fully succeeded.
    trust
        .keys
        .entry(manifest.healer.id.clone())
        .or_insert_with(|| manifest.healer.public_key.clone());

    Ok(Imported {
        manifest,
        dir: dest.to_path_buf(),
    })
}
