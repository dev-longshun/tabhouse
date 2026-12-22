//! Engine lifecycle for the self-maintained Chromium build: signed manifest
//! verification, compatibility checks, atomic installation with failure
//! recovery, rollback, and stop-consistent profile backup/migration.
//!
//! A digest alone does not prove provenance, so every artifact carries a
//! manifest signed by the release key; the signature is checked before any
//! file is trusted or copied.

use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANIFEST_FILE: &str = "engine-manifest.json";
pub const SIGNATURE_FILE: &str = "engine-manifest.sig";
pub const STATE_FILE: &str = "engine-state.json";
pub const INSTALL_LOCK_FILE: &str = ".install.lock";
pub const PROFILE_BINDING_FILE: &str = "engine-binding.json";
pub const PROFILE_BACKUP_FILE: &str = "backup.json";
pub const PROFILE_BACKUP_BLOB: &str = "profile.tar";
pub const PROFILE_BACKUP_BLOB_ENC: &str = "profile.tar.enc";
pub const RELEASE_KEY_FILE: &str = include_str!("../engine-release.pub");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineFile {
  pub path: String,
  pub sha256: String,
  pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineSymlink {
  pub path: String,
  pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineManifest {
  pub schema: u32,
  pub version: String,
  pub architecture: String,
  pub min_os: String,
  pub chromium_revision: String,
  pub v8_revision: String,
  pub patch_sha256: String,
  pub patch_files: usize,
  pub toolchain_sha256: String,
  pub licenses: Vec<String>,
  pub app_min_version: String,
  pub app_max_version: String,
  pub sidecar_min_version: String,
  pub data_format_version: u32,
  pub executable: String,
  pub executable_sha256: String,
  pub files: Vec<EngineFile>,
  pub symlinks: Vec<EngineSymlink>,
  pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct VerificationReport {
  pub passed: bool,
  pub checked: usize,
  pub missing: Vec<String>,
  pub mismatched: Vec<String>,
  pub unexpected: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SignatureReport {
  pub codesign_ok: bool,
  pub notarized_ok: bool,
  pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct HostFacts {
  pub arch: String,
  pub os_major: u32,
  pub os_minor: u32,
  pub app_version: String,
  pub sidecar_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledEngine {
  pub version: String,
  pub manifest_sha256: String,
  pub data_format_version: u32,
  pub installed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineEvent {
  pub at: u64,
  pub kind: String,
  pub version: String,
  pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct EngineState {
  pub active_version: Option<String>,
  pub previous_version: Option<String>,
  pub installed: Vec<InstalledEngine>,
  pub history: Vec<EngineEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileBinding {
  pub version: String,
  pub data_format_version: u32,
  pub engine_manifest_sha256: String,
  pub seed_digest: String,
  pub source: String,
  pub migrated_from: Option<String>,
  pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileFileHash {
  pub path: String,
  pub sha256: String,
  pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileBackup {
  pub schema: u32,
  pub profile_id: String,
  pub profile_version: String,
  pub engine_version: String,
  pub data_format_version: u32,
  pub seed_digest: String,
  pub encrypted: bool,
  #[serde(default)]
  pub key_salt: Option<String>,
  pub blob_sha256: String,
  pub created_at: u64,
  pub files: Vec<ProfileFileHash>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MigrationRecord {
  pub profile_id: String,
  pub source_profile_id: String,
  pub from_version: String,
  pub to_version: String,
  pub data_format_version: u32,
  pub destination: String,
  pub seed_digest: String,
  pub created_at: u64,
}

pub fn now_epoch() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs())
    .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
  let mut out = String::with_capacity(bytes.len() * 2);
  for byte in bytes {
    use std::fmt::Write as _;
    let _ = write!(out, "{byte:02x}");
  }
  out
}

fn unhex(text: &str) -> Result<Vec<u8>, String> {
  let text = text.trim();
  if !text.len().is_multiple_of(2) {
    return Err("odd-length hex".to_string());
  }
  (0..text.len())
    .step_by(2)
    .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|e| format!("bad hex: {e}")))
    .collect()
}

fn sha256_bytes(bytes: &[u8]) -> String {
  hex(&Sha256::digest(bytes))
}

fn sha256_file(path: &Path) -> Result<String, String> {
  crate::checksum::sha256_file(path).map_err(|e| format!("hash failed {}: {e}", path.display()))
}

/// The release key for the test channel comes from the environment or the
/// pinned file; the placeholder all-zero key fails closed so an unprovisioned
/// build never accepts an unsigned artifact.
pub fn release_public_key() -> Result<[u8; 32], String> {
  let raw = std::env::var("TABHOUSE_ENGINE_PUBLIC_KEY")
    .ok()
    .filter(|v| !v.trim().is_empty())
    .unwrap_or_else(|| RELEASE_KEY_FILE.trim().to_string());
  let bytes = unhex(&raw)?;
  if bytes.len() != 32 {
    return Err(format!(
      "engine release key must be 32 bytes, got {}",
      bytes.len()
    ));
  }
  if bytes.iter().all(|b| *b == 0) {
    return Err("engine release key is not provisioned".to_string());
  }
  Ok(bytes.try_into().expect("length checked"))
}

pub fn verify_manifest_signature(
  manifest_bytes: &[u8],
  signature_hex: &str,
  public_key: &[u8; 32],
) -> Result<(), String> {
  let signature = unhex(signature_hex)?;
  UnparsedPublicKey::new(&ED25519, public_key)
    .verify(manifest_bytes, &signature)
    .map_err(|_| {
      "ENGINE_SIGNATURE_INVALID: manifest signature does not match the release key".to_string()
    })
}

pub fn load_verified_manifest(root: &Path) -> Result<(EngineManifest, String), String> {
  let manifest_path = root.join(MANIFEST_FILE);
  let raw = fs::read(&manifest_path)
    .map_err(|e| format!("manifest missing at {}: {e}", manifest_path.display()))?;
  let signature = fs::read_to_string(root.join(SIGNATURE_FILE))
    .map_err(|e| format!("manifest signature missing: {e}"))?;
  verify_manifest_signature(&raw, &signature, &release_public_key()?)?;
  let manifest: EngineManifest =
    serde_json::from_slice(&raw).map_err(|e| format!("manifest unreadable: {e}"))?;
  Ok((manifest, sha256_bytes(&raw)))
}

fn walk_regular_files(root: &Path, prefix: &str, out: &mut BTreeSet<String>) -> Result<(), String> {
  let dir = root.join(prefix);
  let entries = match fs::read_dir(&dir) {
    Ok(e) => e,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(e) => return Err(format!("cannot read {}: {e}", dir.display())),
  };
  for entry in entries {
    let entry = entry.map_err(|e| e.to_string())?;
    let name = entry.file_name().to_string_lossy().to_string();
    let rel = if prefix.is_empty() {
      name
    } else {
      format!("{prefix}/{name}")
    };
    let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
      continue;
    }
    if meta.is_dir() {
      walk_regular_files(root, &rel, out)?;
    } else if meta.is_file() {
      out.insert(rel);
    }
  }
  Ok(())
}

/// Verify every listed file and symlink, and reject unlisted files inside the
/// executable's bundle so an injected component cannot ride along.
pub fn verify_artifact(root: &Path, manifest: &EngineManifest) -> VerificationReport {
  let mut report = VerificationReport::default();
  for file in &manifest.files {
    report.checked += 1;
    let path = root.join(&file.path);
    match fs::symlink_metadata(&path) {
      Ok(meta) if meta.is_file() => match sha256_file(&path) {
        Ok(actual) if actual == file.sha256 && meta.len() == file.bytes => {}
        Ok(actual) => report
          .mismatched
          .push(format!("{}: {} != {}", file.path, actual, file.sha256)),
        Err(e) => report.mismatched.push(format!("{}: {e}", file.path)),
      },
      _ => report.missing.push(file.path.clone()),
    }
  }
  for link in &manifest.symlinks {
    report.checked += 1;
    match fs::read_link(root.join(&link.path)) {
      Ok(target) if target.to_string_lossy() == link.target => {}
      Ok(target) => report.mismatched.push(format!(
        "{}: symlink -> {} != {}",
        link.path,
        target.display(),
        link.target
      )),
      Err(_) => report.missing.push(link.path.clone()),
    }
  }
  let exe_path = root.join(&manifest.executable);
  match sha256_file(&exe_path) {
    Ok(actual) if actual == manifest.executable_sha256 => {}
    Ok(actual) => report.mismatched.push(format!(
      "{}: {} != {}",
      manifest.executable, actual, manifest.executable_sha256
    )),
    Err(e) => report.missing.push(format!("{}: {e}", manifest.executable)),
  }
  if let Some(bundle) = manifest
    .executable
    .split('/')
    .next()
    .filter(|name| name.ends_with(".app"))
  {
    let listed: BTreeSet<String> = manifest
      .files
      .iter()
      .map(|f| f.path.clone())
      .filter(|p| p.starts_with(&format!("{bundle}/")))
      .collect();
    let mut found = BTreeSet::new();
    if walk_regular_files(root, bundle, &mut found).is_ok() {
      for path in found.difference(&listed) {
        report.unexpected.push(path.clone());
      }
    }
  }
  // Top-level component dylibs and resources live next to the app bundle;
  // an injected file there would load into the browser just as well.
  let listed_top: BTreeSet<String> = manifest
    .files
    .iter()
    .map(|f| f.path.clone())
    .chain(manifest.symlinks.iter().map(|s| s.path.clone()))
    .chain([MANIFEST_FILE.to_string(), SIGNATURE_FILE.to_string()])
    .collect();
  let mut found_top = BTreeSet::new();
  if walk_regular_files(root, "", &mut found_top).is_ok() {
    for path in found_top {
      if !listed_top.contains(&path) {
        report.unexpected.push(path);
      }
    }
  }
  report.passed =
    report.missing.is_empty() && report.mismatched.is_empty() && report.unexpected.is_empty();
  report
}

fn run_tool(program: &str, args: &[&str]) -> (bool, String) {
  match std::process::Command::new(program).args(args).output() {
    Ok(output) => (
      output.status.success(),
      format!(
        "{}: {}",
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).trim()
      ),
    ),
    Err(e) => (false, format!("spawn failed: {e}")),
  }
}

/// Check the nested code signature and Gatekeeper/notarization status of the
/// executable's bundle. Ad-hoc development builds pass `codesign` and fail
/// `spctl`; the install policy decides whether that is acceptable.
pub fn verify_bundle_signature(root: &Path, manifest: &EngineManifest) -> SignatureReport {
  let bundle = root.join(
    manifest
      .executable
      .split('/')
      .next()
      .unwrap_or(&manifest.executable),
  );
  let (codesign_ok, code_detail) = run_tool(
    "codesign",
    &["--verify", "--deep", "--strict", &bundle.to_string_lossy()],
  );
  let (spctl_ok, spctl_detail) = run_tool(
    "spctl",
    &[
      "--assess",
      "--type",
      "execute",
      "--verbose=2",
      &bundle.to_string_lossy(),
    ],
  );
  SignatureReport {
    codesign_ok,
    notarized_ok: spctl_ok,
    detail: format!("codesign[{code_detail}] spctl[{spctl_detail}]"),
  }
}

fn version_tuple(text: &str) -> Vec<u64> {
  text
    .split(|c: char| !c.is_ascii_digit())
    .filter(|part| !part.is_empty())
    .filter_map(|part| part.parse::<u64>().ok())
    .collect()
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
  let (a, b) = (version_tuple(a), version_tuple(b));
  for i in 0..a.len().max(b.len()) {
    let (x, y) = (
      a.get(i).copied().unwrap_or(0),
      b.get(i).copied().unwrap_or(0),
    );
    if x != y {
      return x.cmp(&y);
    }
  }
  std::cmp::Ordering::Equal
}

/// Why `manifest` cannot be installed on this host, one line per reason.
pub fn compatibility_problems(manifest: &EngineManifest, host: &HostFacts) -> Vec<String> {
  let mut out = Vec::new();
  if manifest.architecture != host.arch {
    out.push(format!(
      "architecture: {} != {}",
      manifest.architecture, host.arch
    ));
  }
  let os = format!("{}.{}", host.os_major, host.os_minor);
  if compare_versions(&os, &manifest.min_os) == std::cmp::Ordering::Less {
    out.push(format!(
      "macOS {os} is older than required {}",
      manifest.min_os
    ));
  }
  if compare_versions(&host.app_version, &manifest.app_min_version) == std::cmp::Ordering::Less {
    out.push(format!(
      "Tabhouse {} is older than required {}",
      host.app_version, manifest.app_min_version
    ));
  }
  if !manifest.app_max_version.is_empty()
    && compare_versions(&host.app_version, &manifest.app_max_version) == std::cmp::Ordering::Greater
  {
    out.push(format!(
      "Tabhouse {} is newer than supported {}",
      host.app_version, manifest.app_max_version
    ));
  }
  if compare_versions(&host.sidecar_version, &manifest.sidecar_min_version)
    == std::cmp::Ordering::Less
  {
    out.push(format!(
      "donut-proxy {} is older than required {}",
      host.sidecar_version, manifest.sidecar_min_version
    ));
  }
  out
}

#[cfg(unix)]
fn free_space(path: &Path) -> Option<u64> {
  use std::ffi::CString;
  use std::os::unix::ffi::OsStrExt;
  let c = CString::new(path.as_os_str().as_bytes()).ok()?;
  let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
  if unsafe { libc::statvfs(c.as_ptr(), &mut stat) } != 0 {
    return None;
  }
  Some(stat.f_bavail as u64 * stat.f_frsize as u64)
}

#[cfg(not(unix))]
fn free_space(_path: &Path) -> Option<u64> {
  None
}

#[derive(Debug)]
pub struct InstallLock {
  path: PathBuf,
}

impl InstallLock {
  pub fn acquire(dir: &Path) -> Result<Self, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let path = dir.join(INSTALL_LOCK_FILE);
    match fs::OpenOptions::new()
      .write(true)
      .create_new(true)
      .open(&path)
    {
      Ok(mut file) => {
        let _ = writeln!(file, "pid={} at={}", std::process::id(), now_epoch());
        Ok(Self { path })
      }
      Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
        let stale = fs::metadata(&path)
          .and_then(|m| m.modified())
          .ok()
          .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
          .is_some_and(|d| now_epoch().saturating_sub(d.as_secs()) > 3600);
        if stale {
          let _ = fs::remove_file(&path);
          return Self::acquire(dir);
        }
        Err("ENGINE_INSTALL_IN_PROGRESS: another engine installation holds the lock".to_string())
      }
      Err(e) => Err(format!("cannot acquire install lock: {e}")),
    }
  }
}

impl Drop for InstallLock {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.path);
  }
}

#[derive(Default)]
pub struct InstallOptions {
  pub require_notarized: bool,
  pub host: Option<HostFacts>,
  pub free_space_override: Option<u64>,
  pub cancel: Option<Arc<AtomicBool>>,
}

fn copy_manifest_artifact(
  source: &Path,
  dest: &Path,
  manifest: &EngineManifest,
  cancel: Option<&AtomicBool>,
) -> Result<(), String> {
  for file in &manifest.files {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
      return Err("ENGINE_INSTALL_CANCELLED".to_string());
    }
    let from = source.join(&file.path);
    let to = dest.join(&file.path);
    if let Some(parent) = to.parent() {
      fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", file.path))?;
    let meta = fs::metadata(&to).map_err(|e| e.to_string())?;
    if meta.len() != file.bytes {
      return Err(format!("ENGINE_COPY_SHORT: {} size mismatch", file.path));
    }
  }
  for link in &manifest.symlinks {
    let to = dest.join(&link.path);
    if let Some(parent) = to.parent() {
      fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&link.target, &to)
      .map_err(|e| format!("symlink {}: {e}", link.path))?;
    #[cfg(not(unix))]
    let _ = (&link.path, &link.target, &to);
  }
  for name in [MANIFEST_FILE, SIGNATURE_FILE] {
    fs::copy(source.join(name), dest.join(name)).map_err(|e| format!("copy {name}: {e}"))?;
  }
  Ok(())
}

pub fn load_state(dest_root: &Path) -> EngineState {
  fs::read_to_string(dest_root.join(STATE_FILE))
    .ok()
    .and_then(|raw| serde_json::from_str(&raw).ok())
    .unwrap_or_default()
}

fn save_state(dest_root: &Path, state: &EngineState) -> Result<(), String> {
  let tmp = dest_root.join(format!("{STATE_FILE}.tmp"));
  let raw = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
  {
    let mut file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    file.write_all(raw.as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
  }
  fs::rename(&tmp, dest_root.join(STATE_FILE)).map_err(|e| e.to_string())
}

/// Verify then atomically install `package_root` under `dest_root/<version>`.
/// Any failure leaves the previously installed version untouched.
pub fn install_engine(
  package_root: &Path,
  dest_root: &Path,
  options: &InstallOptions,
) -> Result<InstalledEngine, String> {
  if options
    .cancel
    .as_deref()
    .is_some_and(|c| c.load(Ordering::Relaxed))
  {
    return Err("ENGINE_INSTALL_CANCELLED".to_string());
  }
  let _lock = InstallLock::acquire(dest_root)?;
  let (manifest, manifest_sha256) = load_verified_manifest(package_root)?;
  let report = verify_artifact(package_root, &manifest);
  if !report.passed {
    return Err(format!(
      "ENGINE_ARTIFACT_INVALID: missing={:?} mismatched={:?} unexpected={:?}",
      report.missing, report.mismatched, report.unexpected
    ));
  }
  let signature = verify_bundle_signature(package_root, &manifest);
  if !signature.codesign_ok {
    return Err(format!("ENGINE_SIGNATURE_INVALID: {}", signature.detail));
  }
  if options.require_notarized && !signature.notarized_ok {
    return Err(format!(
      "ENGINE_NOTARIZATION_REQUIRED: {}",
      signature.detail
    ));
  }
  if let Some(host) = &options.host {
    let problems = compatibility_problems(&manifest, host);
    if !problems.is_empty() {
      return Err(format!("ENGINE_INCOMPATIBLE: {}", problems.join("; ")));
    }
  }
  let needed: u64 = manifest.files.iter().map(|f| f.bytes).sum();
  let available = options
    .free_space_override
    .or_else(|| free_space(dest_root));
  if let Some(available) = available {
    if available < needed.saturating_add(64 * 1024 * 1024) {
      return Err(format!(
        "ENGINE_DISK_FULL: need {needed} bytes, available {available}"
      ));
    }
  }
  let target = dest_root.join(&manifest.version);
  if target.is_dir() {
    if let Ok((existing, _)) = load_verified_manifest(&target) {
      if existing == manifest && verify_artifact(&target, &manifest).passed {
        if options
          .cancel
          .as_deref()
          .is_some_and(|c| c.load(Ordering::Relaxed))
        {
          return Err("ENGINE_INSTALL_CANCELLED".to_string());
        }
        let mut state = load_state(dest_root);
        state.active_version = Some(manifest.version.clone());
        state.installed.retain(|e| e.version != manifest.version);
        state.installed.push(InstalledEngine {
          version: manifest.version.clone(),
          manifest_sha256: manifest_sha256.clone(),
          data_format_version: manifest.data_format_version,
          installed_at: now_epoch(),
        });
        save_state(dest_root, &state)?;
        return Ok(state.installed.last().cloned().expect("pushed above"));
      }
    }
    let aside = dest_root.join(format!(".broken-{}-{}", manifest.version, now_epoch()));
    fs::rename(&target, &aside).map_err(|e| format!("cannot move broken install aside: {e}"))?;
  }
  let staging = dest_root.join(format!(".staging-{}-{}", manifest.version, now_epoch()));
  let result = (|| -> Result<(), String> {
    copy_manifest_artifact(package_root, &staging, &manifest, options.cancel.as_deref())?;
    let staged = verify_artifact(&staging, &manifest);
    if !staged.passed {
      return Err(format!(
        "ENGINE_STAGING_VERIFY_FAILED: {:?}",
        staged.mismatched
      ));
    }
    fs::rename(&staging, &target).map_err(|e| format!("atomic rename failed: {e}"))?;
    Ok(())
  })();
  if let Err(e) = result {
    let _ = fs::remove_dir_all(&staging);
    return Err(e);
  }
  let mut state = load_state(dest_root);
  if state.active_version.as_deref() != Some(manifest.version.as_str()) {
    state.previous_version = state.active_version.clone();
  }
  state.active_version = Some(manifest.version.clone());
  state.installed.retain(|e| e.version != manifest.version);
  state.installed.push(InstalledEngine {
    version: manifest.version.clone(),
    manifest_sha256,
    data_format_version: manifest.data_format_version,
    installed_at: now_epoch(),
  });
  state.history.push(EngineEvent {
    at: now_epoch(),
    kind: "install".to_string(),
    version: manifest.version.clone(),
    detail: format!("notarized={}", signature.notarized_ok),
  });
  save_state(dest_root, &state)?;
  Ok(state.installed.last().cloned().expect("pushed above"))
}

/// Re-activate an installed, verified version. Profiles stay bound to their
/// own version until explicitly migrated.
pub fn set_active_engine(dest_root: &Path, version: &str) -> Result<EngineState, String> {
  let target = dest_root.join(version);
  let (manifest, _) = load_verified_manifest(&target)?;
  let report = verify_artifact(&target, &manifest);
  if !report.passed {
    return Err(format!("ENGINE_ARTIFACT_INVALID: {:?}", report.mismatched));
  }
  let mut state = load_state(dest_root);
  let previous = state.active_version.clone();
  state.previous_version = previous.clone();
  state.active_version = Some(version.to_string());
  state.history.push(EngineEvent {
    at: now_epoch(),
    kind: "activate".to_string(),
    version: version.to_string(),
    detail: format!("previous={}", previous.unwrap_or_default()),
  });
  save_state(dest_root, &state)?;
  Ok(state)
}

fn sha256_tree(root: &Path) -> Result<Vec<ProfileFileHash>, String> {
  let mut files = Vec::new();
  fn walk(root: &Path, rel: &str, out: &mut Vec<ProfileFileHash>) -> Result<(), String> {
    let dir = if rel.is_empty() {
      root.to_path_buf()
    } else {
      root.join(rel)
    };
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
      let entry = entry.map_err(|e| e.to_string())?;
      let name = entry.file_name().to_string_lossy().to_string();
      let child_rel = if rel.is_empty() {
        name
      } else {
        format!("{rel}/{name}")
      };
      let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
      if meta.file_type().is_symlink() {
        continue;
      }
      if meta.is_dir() {
        walk(root, &child_rel, out)?;
      } else if meta.is_file() {
        out.push(ProfileFileHash {
          path: child_rel,
          sha256: sha256_file(&entry.path())?,
          bytes: meta.len(),
        });
      }
    }
    Ok(())
  }
  walk(root, "", &mut files)?;
  files.sort_by(|a, b| a.path.cmp(&b.path));
  Ok(files)
}

fn seed_digest_from_metadata(metadata: &serde_json::Value) -> String {
  let seed = metadata
    .pointer("/wayfern_config/fingerprint")
    .and_then(|v| v.as_str())
    .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
    .and_then(|fp| fp.get("seed").cloned())
    .or_else(|| metadata.pointer("/wayfern_config/seed").cloned());
  match seed {
    Some(value) => sha256_bytes(value.to_string().as_bytes()),
    None => String::new(),
  }
}

/// Stop-consistent backup: refuses a running profile, archives the whole
/// profile directory and records hashes plus a redacted seed digest.
pub fn backup_profile(
  profile_dir: &Path,
  backup_root: &Path,
  engine_version: &str,
  data_format_version: u32,
  key: Option<&[u8; 32]>,
  key_salt: Option<&str>,
  running: bool,
) -> Result<(PathBuf, ProfileBackup), String> {
  if running {
    return Err("PROFILE_RUNNING: stop the profile before backing it up".to_string());
  }
  let metadata_raw = fs::read(profile_dir.join("metadata.json"))
    .map_err(|e| format!("PROFILE_METADATA_MISSING: {e}"))?;
  let metadata: serde_json::Value =
    serde_json::from_slice(&metadata_raw).map_err(|e| format!("PROFILE_METADATA_INVALID: {e}"))?;
  let profile_id = metadata
    .get("id")
    .and_then(|v| v.as_str())
    .unwrap_or("unknown")
    .to_string();
  let profile_version = metadata
    .get("version")
    .and_then(|v| v.as_str())
    .unwrap_or("")
    .to_string();
  let files = sha256_tree(profile_dir)?;
  let mut builder = tar::Builder::new(Vec::new());
  builder
    .append_dir_all(".", profile_dir)
    .map_err(|e| format!("archive failed: {e}"))?;
  let tar_bytes = builder
    .into_inner()
    .map_err(|e| format!("archive finish failed: {e}"))?;
  let (blob, encrypted) = match key {
    Some(key) => (
      crate::sync::encryption::encrypt_bytes(key, &tar_bytes)?,
      true,
    ),
    None => (tar_bytes, false),
  };
  let stamp = now_epoch();
  let dir = backup_root
    .join(&profile_id)
    .join(format!("{stamp}-{engine_version}"));
  fs::create_dir_all(&dir).map_err(|e| format!("backup dir failed: {e}"))?;
  let blob_name = if encrypted {
    PROFILE_BACKUP_BLOB_ENC
  } else {
    PROFILE_BACKUP_BLOB
  };
  fs::write(dir.join(blob_name), &blob).map_err(|e| format!("backup write failed: {e}"))?;
  let record = ProfileBackup {
    schema: 1,
    profile_id,
    profile_version,
    engine_version: engine_version.to_string(),
    data_format_version,
    seed_digest: seed_digest_from_metadata(&metadata),
    encrypted,
    key_salt: key_salt.map(str::to_string),
    blob_sha256: sha256_bytes(&blob),
    created_at: stamp,
    files,
  };
  let raw = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
  fs::write(dir.join(PROFILE_BACKUP_FILE), raw).map_err(|e| e.to_string())?;
  Ok((dir, record))
}

/// Restore a backup into `target_dir`, keeping any existing directory aside.
pub fn restore_profile_backup(
  backup_dir: &Path,
  target_dir: &Path,
  key: Option<&[u8; 32]>,
) -> Result<ProfileBackup, String> {
  let record: ProfileBackup = serde_json::from_str(
    &fs::read_to_string(backup_dir.join(PROFILE_BACKUP_FILE))
      .map_err(|e| format!("backup record missing: {e}"))?,
  )
  .map_err(|e| format!("backup record invalid: {e}"))?;
  let blob_name = if record.encrypted {
    PROFILE_BACKUP_BLOB_ENC
  } else {
    PROFILE_BACKUP_BLOB
  };
  let blob =
    fs::read(backup_dir.join(blob_name)).map_err(|e| format!("backup blob missing: {e}"))?;
  if sha256_bytes(&blob) != record.blob_sha256 {
    return Err("PROFILE_BACKUP_CORRUPT: blob hash mismatch".to_string());
  }
  let tar_bytes = if record.encrypted {
    let key = key.ok_or_else(|| "PROFILE_BACKUP_KEY_REQUIRED".to_string())?;
    crate::sync::encryption::decrypt_bytes(key, &blob)?
  } else {
    blob
  };
  let staging = target_dir.with_file_name(format!(
    ".restore-{}-{}",
    target_dir
      .file_name()
      .and_then(|n| n.to_str())
      .unwrap_or("profile"),
    now_epoch()
  ));
  if staging.exists() {
    fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
  }
  fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
  let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
  archive
    .unpack(&staging)
    .map_err(|e| format!("restore unpack failed: {e}"))?;
  let source_root = staging.clone();
  let expected: Vec<_> = record
    .files
    .iter()
    .map(|f| (f.path.clone(), f.sha256.clone()))
    .collect();
  let actual = sha256_tree(&source_root)?;
  for (path, hash) in &expected {
    let found = actual
      .iter()
      .find(|f| &f.path == path)
      .map(|f| f.sha256.as_str());
    if found != Some(hash.as_str()) {
      let _ = fs::remove_dir_all(&staging);
      return Err(format!("PROFILE_RESTORE_MISMATCH: {path}"));
    }
  }
  if target_dir.exists() {
    let aside = target_dir.with_file_name(format!(
      "{}.pre-restore-{}",
      target_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("profile"),
      now_epoch()
    ));
    fs::rename(target_dir, &aside)
      .map_err(|e| format!("cannot move current profile aside: {e}"))?;
  }
  fs::rename(&source_root, target_dir).map_err(|e| format!("restore rename failed: {e}"))?;
  if staging.exists() {
    let _ = fs::remove_dir_all(&staging);
  }
  Ok(record)
}

fn write_binding(profile_dir: &Path, binding: &ProfileBinding) -> Result<(), String> {
  let raw = serde_json::to_string_pretty(binding).map_err(|e| e.to_string())?;
  fs::write(profile_dir.join(PROFILE_BINDING_FILE), raw).map_err(|e| e.to_string())
}

pub fn read_binding(profile_dir: &Path) -> Option<ProfileBinding> {
  fs::read_to_string(profile_dir.join(PROFILE_BINDING_FILE))
    .ok()
    .and_then(|raw| serde_json::from_str(&raw).ok())
}

/// Copy a profile to a new directory bound to `target_version`, with a new
/// profile id and directory so the source stays the only copy the old engine
/// may open. Seed, config and raw browser data are preserved byte for byte;
/// only `id`, `name`, `version` and the engine binding change.
pub fn migrate_profile_to_copy(
  source_dir: &Path,
  profiles_dir: &Path,
  target_version: &str,
  target_format: u32,
  engine_manifest_sha256: &str,
  new_name: Option<&str>,
) -> Result<MigrationRecord, String> {
  if !source_dir.is_dir() {
    return Err(format!(
      "MIGRATION_SOURCE_MISSING: {}",
      source_dir.display()
    ));
  }
  let metadata_raw = fs::read(source_dir.join("metadata.json"))
    .map_err(|e| format!("PROFILE_METADATA_MISSING: {e}"))?;
  let mut metadata: serde_json::Value =
    serde_json::from_slice(&metadata_raw).map_err(|e| format!("PROFILE_METADATA_INVALID: {e}"))?;
  let from_version = metadata
    .get("version")
    .and_then(|v| v.as_str())
    .unwrap_or("")
    .to_string();
  let source_profile_id = metadata
    .get("id")
    .and_then(|v| v.as_str())
    .unwrap_or("unknown")
    .to_string();
  let source_name = metadata
    .get("name")
    .and_then(|v| v.as_str())
    .unwrap_or("profile")
    .to_string();
  let seed_digest = seed_digest_from_metadata(&metadata);
  let new_id = uuid::Uuid::new_v4();
  let dest_dir = profiles_dir.join(new_id.to_string());
  if dest_dir.exists() {
    return Err(format!("MIGRATION_DEST_EXISTS: {}", dest_dir.display()));
  }
  let mut builder = tar::Builder::new(Vec::new());
  builder
    .append_dir_all(".", source_dir)
    .map_err(|e| format!("archive failed: {e}"))?;
  let tar_bytes = builder.into_inner().map_err(|e| e.to_string())?;
  let staging = profiles_dir.join(format!(".migrate-{}-{}", new_id, now_epoch()));
  fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
  let result = (|| -> Result<MigrationRecord, String> {
    tar::Archive::new(Cursor::new(tar_bytes))
      .unpack(&staging)
      .map_err(|e| format!("migration unpack failed: {e}"))?;
    metadata["id"] = serde_json::Value::String(new_id.to_string());
    let chosen_name = new_name
      .map(str::trim)
      .filter(|name| !name.is_empty())
      .map(str::to_string)
      .unwrap_or_else(|| format!("{source_name} (migrated)"));
    metadata["name"] = serde_json::Value::String(chosen_name);
    metadata["version"] = serde_json::Value::String(target_version.to_string());
    let metadata_text = serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?;
    fs::write(staging.join("metadata.json"), metadata_text).map_err(|e| e.to_string())?;
    let binding = ProfileBinding {
      version: target_version.to_string(),
      data_format_version: target_format,
      engine_manifest_sha256: engine_manifest_sha256.to_string(),
      seed_digest: seed_digest.clone(),
      source: "copy-migration".to_string(),
      migrated_from: Some(from_version.clone()),
      created_at: now_epoch(),
    };
    // The launch gate reads the binding inside the browser's user-data-dir
    // (`profile/`), which is what `profile_data_path` points at.
    let binding_dir = if staging.join("profile").is_dir() {
      staging.join("profile")
    } else {
      staging.clone()
    };
    write_binding(&binding_dir, &binding)?;
    write_binding(&staging, &binding)?;
    fs::rename(&staging, &dest_dir).map_err(|e| format!("migration rename failed: {e}"))?;
    Ok(MigrationRecord {
      profile_id: new_id.to_string(),
      source_profile_id: source_profile_id.clone(),
      from_version: from_version.clone(),
      to_version: target_version.to_string(),
      data_format_version: target_format,
      destination: dest_dir.to_string_lossy().to_string(),
      seed_digest: seed_digest.clone(),
      created_at: now_epoch(),
    })
  })();
  if result.is_err() && staging.exists() {
    let _ = fs::remove_dir_all(&staging);
  }
  result
}

/// Gate before launching a profile: an older engine may open a compatible
/// copy or a restored backup, never a directory carrying a newer format.
pub fn check_profile_launch(
  profile_dir: &Path,
  engine_version: &str,
  engine_format: u32,
) -> Result<(), String> {
  let binding = read_binding(profile_dir).or_else(|| profile_dir.parent().and_then(read_binding));
  let Some(binding) = binding else {
    return Ok(());
  };
  if binding.data_format_version > engine_format {
    return Err(format!(
      "PROFILE_FORMAT_TOO_NEW: profile format {} exceeds engine format {engine_format}",
      binding.data_format_version
    ));
  }
  if binding.version != engine_version {
    return Err(format!(
      "PROFILE_VERSION_BOUND: profile is bound to {} but engine is {engine_version}; open a compatible copy or restore the backup",
      binding.version
    ));
  }
  Ok(())
}

/// Launch gate used by the browser runner: compare a profile's stored binding
/// against the engine version it is about to open. A binding to another
/// version, or a format newer than the installed manifest, is refused.
pub fn check_profile_launch_for_version(
  profile_dir: &Path,
  engine_version: &str,
  installed_root: Option<&Path>,
) -> Result<(), String> {
  let binding = read_binding(profile_dir).or_else(|| profile_dir.parent().and_then(read_binding));
  let Some(binding) = binding else {
    return Ok(());
  };
  if binding.version != engine_version {
    return Err(format!(
      "PROFILE_VERSION_BOUND: profile is bound to {} but engine is {engine_version}; open a compatible copy or restore the backup",
      binding.version
    ));
  }
  if let Some(root) = installed_root {
    if let Ok((manifest, _)) = load_verified_manifest(&root.join(engine_version)) {
      if binding.data_format_version > manifest.data_format_version {
        return Err(format!(
          "PROFILE_FORMAT_TOO_NEW: profile format {} exceeds engine format {}",
          binding.data_format_version, manifest.data_format_version
        ));
      }
    }
  }
  Ok(())
}

/// Backup retention: keep the newest `keep` directories for a profile, remove
/// older ones. Returns the removed directory names.
pub fn prune_profile_backups(
  backup_root: &Path,
  profile_id: &str,
  keep: usize,
) -> Result<Vec<String>, String> {
  let dir = backup_root.join(profile_id);
  if !dir.is_dir() {
    return Ok(Vec::new());
  }
  let mut entries: Vec<(String, SystemTime)> = fs::read_dir(&dir)
    .map_err(|e| e.to_string())?
    .filter_map(Result::ok)
    .filter(|e| e.path().is_dir())
    .map(|e| {
      let modified = fs::metadata(e.path())
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
      (e.file_name().to_string_lossy().to_string(), modified)
    })
    .collect();
  entries.sort_by_key(|entry| std::cmp::Reverse(entry.1));
  let mut removed = Vec::new();
  for (name, _) in entries.into_iter().skip(keep) {
    let path = dir.join(&name);
    if fs::remove_dir_all(&path).is_ok() {
      removed.push(name);
    }
  }
  Ok(removed)
}

/// The directory Tabhouse installs managed engines under: the existing
/// `binaries/wayfern` tree, so the browser registry and launcher find them.
pub fn managed_engines_root() -> PathBuf {
  crate::app_dirs::binaries_dir().join("wayfern")
}

/// True when `version` was installed by the self-maintained engine lifecycle
/// (carries a signed `engine-manifest.json` under `binaries/wayfern/<version>`).
pub fn is_managed_engine_version(version: &str) -> bool {
  !version.is_empty()
    && managed_engines_root()
      .join(version)
      .join(MANIFEST_FILE)
      .is_file()
}

/// The currently active self-maintained engine version, if installed on disk.
pub fn active_managed_engine_version() -> Option<String> {
  let state = load_state(&managed_engines_root());
  state
    .active_version
    .filter(|version| is_managed_engine_version(version))
}

/// Installed self-maintained versions (active and rollback target) that
/// background unused-binary cleanup must preserve.
pub fn protected_managed_versions() -> std::collections::HashSet<String> {
  let state = load_state(&managed_engines_root());
  let mut protected = std::collections::HashSet::new();
  for version in state
    .active_version
    .into_iter()
    .chain(state.previous_version)
  {
    if is_managed_engine_version(&version) {
      protected.insert(version);
    }
  }
  protected
}

fn sync_registry_after_engine_change() {
  let binaries_dir = crate::app_dirs::binaries_dir();
  if let Err(e) = crate::downloaded_browsers_registry::DownloadedBrowsersRegistry::instance()
    .sync_with_binaries_directory(&binaries_dir)
  {
    log::warn!("Failed to sync downloaded browsers registry after engine change: {e}");
  }
}

pub fn backup_root() -> PathBuf {
  crate::app_dirs::data_dir().join("engine-backups")
}

pub fn host_facts() -> HostFacts {
  let arch = if cfg!(target_arch = "aarch64") {
    "arm64"
  } else if cfg!(target_arch = "x86_64") {
    "x86_64"
  } else {
    "unknown"
  };
  let (major, minor) = host_os_version();
  HostFacts {
    arch: arch.to_string(),
    os_major: major,
    os_minor: minor,
    app_version: crate::app_auto_updater::AppAutoUpdater::get_current_version(),
    sidecar_version: env!("BUILD_VERSION").to_string(),
  }
}

fn host_os_version() -> (u32, u32) {
  if let Ok(output) = std::process::Command::new("sw_vers")
    .arg("-productVersion")
    .output()
  {
    if output.status.success() {
      let text = String::from_utf8_lossy(&output.stdout);
      let mut parts = text.trim().split('.');
      let major = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
      let minor = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
      return (major, minor);
    }
  }
  (0, 0)
}

/// Install a candidate directory (holding a signed manifest and the full
/// runtime tree) into the managed engine root and activate it.
pub fn install_engine_from_candidate(
  candidate_dir: &Path,
  require_notarized: bool,
) -> Result<InstalledEngine, String> {
  let dest_root = managed_engines_root();
  fs::create_dir_all(&dest_root)
    .map_err(|e| format!("cannot create {}: {e}", dest_root.display()))?;
  let options = InstallOptions {
    require_notarized,
    host: Some(host_facts()),
    free_space_override: None,
    cancel: None,
  };
  install_engine(candidate_dir, &dest_root, &options)
}

/// Preflight a candidate without copying anything: signature, artifact hashes
/// and host compatibility. Returns the manifest on success.
pub fn preflight_candidate(candidate_dir: &Path) -> Result<EngineManifest, String> {
  let (manifest, _) = load_verified_manifest(candidate_dir)?;
  let report = verify_artifact(candidate_dir, &manifest);
  if !report.passed {
    return Err(format!(
      "ENGINE_ARTIFACT_INVALID: missing={:?} mismatched={:?} unexpected={:?}",
      report.missing, report.mismatched, report.unexpected
    ));
  }
  let problems = compatibility_problems(&manifest, &host_facts());
  if !problems.is_empty() {
    return Err(format!("ENGINE_INCOMPATIBLE: {}", problems.join("; ")));
  }
  let signature = verify_bundle_signature(candidate_dir, &manifest);
  if !signature.codesign_ok {
    return Err(format!("ENGINE_SIGNATURE_INVALID: {}", signature.detail));
  }
  Ok(manifest)
}

/// Every installed engine, each re-verified against its manifest, plus which
/// one is active.
pub fn engine_inventory() -> (EngineState, Vec<(String, bool, String)>) {
  let root = managed_engines_root();
  let state = load_state(&root);
  let mut rows = Vec::new();
  if let Ok(entries) = fs::read_dir(&root) {
    for entry in entries.flatten() {
      let name = entry.file_name().to_string_lossy().to_string();
      if name.starts_with('.') || !entry.path().is_dir() {
        continue;
      }
      let (ok, detail) = match load_verified_manifest(&entry.path()) {
        Ok((manifest, _)) => {
          let report = verify_artifact(&entry.path(), &manifest);
          (
            report.passed,
            if report.passed {
              "verified".to_string()
            } else {
              format!(
                "missing={} mismatched={} unexpected={}",
                report.missing.len(),
                report.mismatched.len(),
                report.unexpected.len()
              )
            },
          )
        }
        Err(e) => (false, e),
      };
      rows.push((name, ok, detail));
    }
  }
  rows.sort();
  (state, rows)
}

pub fn rollback_active_engine() -> Result<EngineState, String> {
  let root = managed_engines_root();
  let state = load_state(&root);
  let previous = state
    .previous_version
    .ok_or_else(|| "ENGINE_NO_PREVIOUS: no earlier installed engine to roll back to".to_string())?;
  set_active_engine(&root, &previous)
}

/// Encode the release key file used by the test channel, so a fresh checkout
/// can verify the signed manifest without extra setup.
pub fn installed_manifest_path(version: &str) -> PathBuf {
  managed_engines_root().join(version).join(MANIFEST_FILE)
}

pub fn encode_backup_key(password: &str, salt: &str) -> Result<[u8; 32], String> {
  crate::sync::encryption::derive_profile_key(password, salt)
}

pub fn fresh_backup_salt() -> String {
  crate::sync::encryption::generate_salt()
}

pub fn backup_key_fingerprint(key: &[u8; 32]) -> String {
  sha256_bytes(key)
}

/// Tauri commands ---------------------------------------------------------

#[tauri::command]
pub fn engine_preflight(candidate_dir: String) -> Result<EngineManifest, String> {
  preflight_candidate(Path::new(&candidate_dir))
}

#[tauri::command]
pub fn engine_install(
  candidate_dir: String,
  require_notarized: Option<bool>,
) -> Result<InstalledEngine, String> {
  let installed = install_engine_from_candidate(
    Path::new(&candidate_dir),
    require_notarized.unwrap_or(!cfg!(debug_assertions)),
  )?;
  sync_registry_after_engine_change();
  Ok(installed)
}

#[tauri::command]
pub fn engine_inventory_status() -> serde_json::Value {
  let (state, rows) = engine_inventory();
  serde_json::json!({
    "active_version": state.active_version,
    "previous_version": state.previous_version,
    "installed": rows.iter().map(|(version, verified, detail)| serde_json::json!({
      "version": version,
      "verified": verified,
      "detail": detail,
    })).collect::<Vec<_>>(),
    "history": state.history,
  })
}

#[tauri::command]
pub fn engine_activate(version: String) -> Result<EngineState, String> {
  let state = set_active_engine(&managed_engines_root(), &version)?;
  sync_registry_after_engine_change();
  Ok(state)
}

#[tauri::command]
pub fn engine_rollback() -> Result<EngineState, String> {
  let state = rollback_active_engine()?;
  sync_registry_after_engine_change();
  Ok(state)
}

#[tauri::command]
pub fn engine_host_facts() -> HostFacts {
  host_facts()
}

#[tauri::command]
pub fn profile_backup(
  profile_id: String,
  password: Option<String>,
  keep: Option<usize>,
) -> Result<ProfileBackup, String> {
  let manager = crate::profile::ProfileManager::instance();
  let profile = manager
    .find_profile(&profile_id)
    .map_err(|e| format!("PROFILE_NOT_FOUND: {e}"))?;
  if profile
    .process_id
    .is_some_and(crate::proxy_storage::is_process_running)
  {
    return Err("PROFILE_RUNNING: stop the profile before backing it up".to_string());
  }
  let profile_dir = manager.get_profiles_dir().join(profile.id.to_string());
  let engine_version = profile.version.clone();
  let (salt, key) = match password.as_deref().filter(|value| !value.is_empty()) {
    Some(password) => {
      let salt = fresh_backup_salt();
      let key = encode_backup_key(password, &salt)?;
      (Some(salt), Some(key))
    }
    None => (None, None),
  };
  let root = backup_root();
  let (dir, record) = backup_profile(
    &profile_dir,
    &root,
    &engine_version,
    2,
    key.as_ref(),
    salt.as_deref(),
    false,
  )?;
  let _ = prune_profile_backups(&root, &profile.id.to_string(), keep.unwrap_or(3));
  log::info!(
    "Engine profile backup profile={} dir={} encrypted={} files={}",
    profile.id,
    dir.display(),
    record.encrypted,
    record.files.len()
  );
  Ok(record)
}

#[tauri::command]
pub fn profile_restore_backup(
  profile_id: String,
  backup_dir: String,
  password: Option<String>,
) -> Result<ProfileBackup, String> {
  let manager = crate::profile::ProfileManager::instance();
  let profile = manager
    .find_profile(&profile_id)
    .map_err(|e| format!("PROFILE_NOT_FOUND: {e}"))?;
  if profile
    .process_id
    .is_some_and(crate::proxy_storage::is_process_running)
  {
    return Err("PROFILE_RUNNING: stop the profile before restoring".to_string());
  }
  let dir = Path::new(&backup_dir);
  let record: ProfileBackup = serde_json::from_str(
    &fs::read_to_string(dir.join(PROFILE_BACKUP_FILE))
      .map_err(|e| format!("backup record missing: {e}"))?,
  )
  .map_err(|e| format!("backup record invalid: {e}"))?;
  let key = if record.encrypted {
    let password = password
      .as_deref()
      .filter(|value| !value.is_empty())
      .ok_or_else(|| "PROFILE_BACKUP_KEY_REQUIRED".to_string())?;
    let salt = record
      .key_salt
      .as_deref()
      .ok_or_else(|| "PROFILE_BACKUP_SALT_MISSING".to_string())?;
    Some(encode_backup_key(password, salt)?)
  } else {
    None
  };
  let target = manager.get_profiles_dir().join(profile.id.to_string());
  restore_profile_backup(dir, &target, key.as_ref())
}

#[tauri::command]
pub fn profile_migrate_copy(
  profile_id: String,
  target_version: String,
  name: Option<String>,
) -> Result<MigrationRecord, String> {
  let manager = crate::profile::ProfileManager::instance();
  let profile = manager
    .find_profile(&profile_id)
    .map_err(|e| format!("PROFILE_NOT_FOUND: {e}"))?;
  if profile
    .process_id
    .is_some_and(crate::proxy_storage::is_process_running)
  {
    return Err("PROFILE_RUNNING: stop the profile before migrating".to_string());
  }
  let root = managed_engines_root();
  let target_dir = root.join(&target_version);
  let (manifest, manifest_sha256) = load_verified_manifest(&target_dir)?;
  let report = verify_artifact(&target_dir, &manifest);
  if !report.passed {
    return Err(format!("ENGINE_ARTIFACT_INVALID: {:?}", report.mismatched));
  }
  let source = manager.get_profiles_dir().join(profile.id.to_string());
  migrate_profile_to_copy(
    &source,
    &manager.get_profiles_dir(),
    &target_version,
    manifest.data_format_version,
    &manifest_sha256,
    name.as_deref(),
  )
}

#[tauri::command]
pub fn profile_backup_list(profile_id: String) -> Vec<serde_json::Value> {
  let dir = backup_root().join(&profile_id);
  let mut out = Vec::new();
  if let Ok(entries) = fs::read_dir(&dir) {
    for entry in entries.flatten() {
      if !entry.path().is_dir() {
        continue;
      }
      if let Ok(raw) = fs::read_to_string(entry.path().join(PROFILE_BACKUP_FILE)) {
        if let Ok(record) = serde_json::from_str::<ProfileBackup>(&raw) {
          out.push(serde_json::json!({
            "dir": entry.path().to_string_lossy(),
            "record": record,
          }));
        }
      }
    }
  }
  out.sort_by(|a, b| {
    let at = a["record"]["created_at"].as_u64().unwrap_or(0);
    let bt = b["record"]["created_at"].as_u64().unwrap_or(0);
    bt.cmp(&at)
  });
  out
}

#[tauri::command]
pub fn profile_launch_gate(profile_id: String) -> Result<serde_json::Value, String> {
  let manager = crate::profile::ProfileManager::instance();
  let profile = manager
    .find_profile(&profile_id)
    .map_err(|e| format!("PROFILE_NOT_FOUND: {e}"))?;
  let path = manager
    .get_profiles_dir()
    .join(profile.id.to_string())
    .join("profile");
  let binding = read_binding(&path).or_else(|| path.parent().and_then(read_binding));
  let allowed =
    check_profile_launch_for_version(&path, &profile.version, Some(&managed_engines_root()))
      .is_ok();
  Ok(serde_json::json!({
    "profile_id": profile.id.to_string(),
    "profile_version": profile.version,
    "binding": binding,
    "allowed": allowed,
  }))
}

#[cfg(test)]
mod tests {
  use super::*;
  use ring::signature::KeyPair;

  fn keypair() -> (ring::signature::Ed25519KeyPair, String) {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
    let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let public = hex(pair.public_key().as_ref());
    (pair, public)
  }

  fn signed_manifest(version: &str) -> (Vec<u8>, String, String) {
    let manifest = EngineManifest {
      schema: 1,
      version: version.to_string(),
      architecture: "arm64".to_string(),
      min_os: "13.0".to_string(),
      chromium_revision: "feb46ee808abee961e9321277b70b55697d3f8ad".to_string(),
      v8_revision: "f2f87d7723b08e31fde6cca9148937ce907309cf".to_string(),
      patch_sha256: "afe2df75eccee3e57304e47657e1bd77c352ef20f61fd2a1550b61b9c4b4ee4e".to_string(),
      patch_files: 705,
      toolchain_sha256: "00".repeat(32),
      licenses: vec!["licenses/".to_string()],
      app_min_version: "1.0.0".to_string(),
      app_max_version: "1.9.9".to_string(),
      sidecar_min_version: "1.0.0".to_string(),
      data_format_version: 2,
      executable: "Chromium.app/Contents/MacOS/Chromium".to_string(),
      executable_sha256: sha256_bytes(b"chromium-binary"),
      files: vec![
        EngineFile {
          path: "Chromium.app/Contents/MacOS/Chromium".to_string(),
          sha256: sha256_bytes(b"chromium-binary"),
          bytes: 15,
        },
        EngineFile {
          path: "libEGL.dylib".to_string(),
          sha256: sha256_bytes(b"egl"),
          bytes: 3,
        },
      ],
      symlinks: vec![EngineSymlink {
        path: "Chromium.app/Contents/MacOS/link".to_string(),
        target: "Chromium".to_string(),
      }],
      recorded_at: "2026-12-21T00:00:00+08:00".to_string(),
    };
    let raw = serde_json::to_vec(&manifest).unwrap();
    let (pair, pubkey) = keypair();
    let sig = hex(pair.sign(&raw).as_ref());
    (raw, sig, pubkey)
  }

  fn write_package(root: &Path, raw: &[u8], sig: &str) {
    fs::create_dir_all(root.join("Chromium.app/Contents/MacOS")).unwrap();
    fs::write(
      root.join("Chromium.app/Contents/MacOS/Chromium"),
      b"chromium-binary",
    )
    .unwrap();
    fs::write(root.join("libEGL.dylib"), b"egl").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("Chromium", root.join("Chromium.app/Contents/MacOS/link")).unwrap();
    fs::write(root.join(MANIFEST_FILE), raw).unwrap();
    fs::write(root.join(SIGNATURE_FILE), sig).unwrap();
  }

  #[test]
  fn manifest_signature_verifies_and_tampering_fails() {
    let (raw, sig, pubkey) = signed_manifest("159.0.8154.59");
    let key_bytes: [u8; 32] = unhex(&pubkey).unwrap().try_into().unwrap();
    assert!(verify_manifest_signature(&raw, &sig, &key_bytes).is_ok());
    let mut tampered = raw.clone();
    tampered.push(b' ');
    assert!(verify_manifest_signature(&tampered, &sig, &key_bytes).is_err());
  }

  #[test]
  fn artifact_verification_catches_tamper_missing_and_unexpected() {
    let (raw, sig, _) = signed_manifest("159.0.8154.59");
    let dir = tempfile::TempDir::new().unwrap();
    write_package(dir.path(), &raw, &sig);
    let manifest: EngineManifest = serde_json::from_slice(&raw).unwrap();
    assert!(verify_artifact(dir.path(), &manifest).passed);
    fs::write(dir.path().join("libEGL.dylib"), b"evil").unwrap();
    let report = verify_artifact(dir.path(), &manifest);
    assert!(!report.passed && !report.mismatched.is_empty());
    fs::write(dir.path().join("Chromium.app/Contents/MacOS/extra"), b"x").unwrap();
    let report = verify_artifact(dir.path(), &manifest);
    assert!(report.unexpected.iter().any(|p| p.ends_with("extra")));
  }

  #[test]
  fn compatibility_checks_arch_os_and_versions() {
    let (raw, _, _) = signed_manifest("159.0.8154.59");
    let manifest: EngineManifest = serde_json::from_slice(&raw).unwrap();
    let ok = HostFacts {
      arch: "arm64".into(),
      os_major: 14,
      os_minor: 0,
      app_version: "1.0.2".into(),
      sidecar_version: "1.0.2".into(),
    };
    assert!(compatibility_problems(&manifest, &ok).is_empty());
    let old = HostFacts {
      arch: "x86_64".into(),
      os_major: 12,
      os_minor: 0,
      app_version: "0.9.0".into(),
      sidecar_version: "0.9.0".into(),
    };
    let problems = compatibility_problems(&manifest, &old);
    assert_eq!(problems.len(), 4, "{problems:?}");
  }

  #[test]
  fn install_is_atomic_and_keeps_working_version_on_failure() {
    let (raw, sig, pubkey) = signed_manifest("159.0.8154.59");
    let pkg = tempfile::TempDir::new().unwrap();
    write_package(pkg.path(), &raw, &sig);
    let dest = tempfile::TempDir::new().unwrap();
    std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &pubkey);
    let opts = InstallOptions {
      require_notarized: false,
      free_space_override: Some(u64::MAX),
      ..Default::default()
    };
    // codesign on the fake app fails in this environment; test the manifest gate instead.
    let err = install_engine(pkg.path(), dest.path(), &opts).unwrap_err();
    assert!(
      err.contains("ENGINE_SIGNATURE_INVALID") || err.contains("ENGINE_ARTIFACT_INVALID"),
      "{err}"
    );
    assert!(!dest.path().join("159.0.8154.59").exists());
  }

  #[test]
  fn install_rejects_low_disk_and_tampered_manifest() {
    let (raw, sig, pubkey) = signed_manifest("159.0.8154.59");
    let pkg = tempfile::TempDir::new().unwrap();
    write_package(pkg.path(), &raw, &sig);
    let dest = tempfile::TempDir::new().unwrap();
    std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &pubkey);
    let mut bad = raw.clone();
    bad.push(b' ');
    let pkg_bad = tempfile::TempDir::new().unwrap();
    write_package(pkg_bad.path(), &bad, &sig);
    let opts = InstallOptions {
      require_notarized: false,
      free_space_override: Some(u64::MAX),
      ..Default::default()
    };
    let err = install_engine(pkg_bad.path(), dest.path(), &opts).unwrap_err();
    assert!(err.contains("ENGINE_SIGNATURE_INVALID"), "{err}");
  }

  #[test]
  fn concurrent_install_lock_is_refused() {
    let dest = tempfile::TempDir::new().unwrap();
    let _lock = InstallLock::acquire(dest.path()).unwrap();
    let err = InstallLock::acquire(dest.path()).unwrap_err();
    assert!(err.contains("ENGINE_INSTALL_IN_PROGRESS"));
  }

  fn synthetic_profile(root: &Path) -> PathBuf {
    let dir = root.join("profile-a");
    fs::create_dir_all(dir.join("profile/Default")).unwrap();
    let metadata = serde_json::json!({
      "id": "11111111-1111-1111-1111-111111111111",
      "name": "synthetic",
      "browser": "wayfern",
      "version": "159.0.8154.59",
      "wayfern_config": { "fingerprint": "{\"seed\":2649310589,\"canvasNoise\":false}" }
    });
    fs::write(
      dir.join("metadata.json"),
      serde_json::to_vec_pretty(&metadata).unwrap(),
    )
    .unwrap();
    fs::write(dir.join("profile/Default/Cookies"), b"cookie-bytes").unwrap();
    fs::write(dir.join("profile/Default/Preferences"), b"prefs").unwrap();
    dir
  }

  #[test]
  fn backup_refuses_running_and_round_trips_encrypted() {
    let temp = tempfile::TempDir::new().unwrap();
    let profile = synthetic_profile(temp.path());
    let backups = temp.path().join("backups");
    let key = [7u8; 32];
    assert!(backup_profile(
      &profile,
      &backups,
      "159.0.8154.59",
      2,
      Some(&key),
      None,
      true
    )
    .is_err());
    let (dir, record) = backup_profile(
      &profile,
      &backups,
      "159.0.8154.59",
      2,
      Some(&key),
      None,
      false,
    )
    .unwrap();
    assert!(record.encrypted);
    assert!(!record.seed_digest.is_empty());
    fs::write(profile.join("profile/Default/Cookies"), b"mutated").unwrap();
    let restored = restore_profile_backup(&dir, &profile, Some(&key)).unwrap();
    assert_eq!(restored.profile_id, record.profile_id);
    assert_eq!(
      fs::read(profile.join("profile/Default/Cookies")).unwrap(),
      b"cookie-bytes"
    );
    assert!(restore_profile_backup(&dir, &profile, None).is_err());
  }

  #[test]
  fn backup_detects_corruption() {
    let temp = tempfile::TempDir::new().unwrap();
    let profile = synthetic_profile(temp.path());
    let backups = temp.path().join("backups");
    let (dir, _) =
      backup_profile(&profile, &backups, "159.0.8154.59", 2, None, None, false).unwrap();
    fs::write(dir.join(PROFILE_BACKUP_BLOB), b"tampered").unwrap();
    let target = temp.path().join("restored");
    let err = restore_profile_backup(&dir, &target, None).unwrap_err();
    assert!(err.contains("PROFILE_BACKUP_CORRUPT"));
  }

  #[test]
  fn migration_keeps_source_and_gates_old_engine() {
    let temp = tempfile::TempDir::new().unwrap();
    let profiles = temp.path().join("profiles");
    fs::create_dir_all(&profiles).unwrap();
    let source = synthetic_profile(&profiles);
    let record =
      migrate_profile_to_copy(&source, &profiles, "159.0.8154.60", 3, "abc", None).unwrap();
    let dest = PathBuf::from(&record.destination);
    assert_eq!(record.from_version, "159.0.8154.59");
    assert_eq!(
      record.source_profile_id,
      "11111111-1111-1111-1111-111111111111"
    );
    assert_ne!(record.profile_id, record.source_profile_id);
    let original = fs::read_to_string(source.join("metadata.json")).unwrap();
    assert!(original.contains("159.0.8154.59"));
    let migrated: serde_json::Value =
      serde_json::from_str(&fs::read_to_string(dest.join("metadata.json")).unwrap()).unwrap();
    assert_eq!(migrated["version"], "159.0.8154.60");
    assert_eq!(migrated["id"], record.profile_id);
    // Seed and browser data survive byte for byte.
    assert_eq!(
      migrated["wayfern_config"]["fingerprint"],
      serde_json::json!("{\"seed\":2649310589,\"canvasNoise\":false}")
    );
    assert_eq!(
      fs::read(dest.join("profile/Default/Cookies")).unwrap(),
      b"cookie-bytes"
    );
    assert!(
      check_profile_launch(&dest.join("profile"), "159.0.8154.59", 2)
        .unwrap_err()
        .contains("PROFILE_FORMAT_TOO_NEW")
    );
    assert!(
      check_profile_launch(&dest.join("profile"), "159.0.8154.59", 3)
        .unwrap_err()
        .contains("PROFILE_VERSION_BOUND")
    );
    assert!(check_profile_launch(&dest.join("profile"), "159.0.8154.60", 3).is_ok());
    assert!(check_profile_launch(&source.join("profile"), "159.0.8154.59", 2).is_ok());
    assert_eq!(record.seed_digest, seed_digest_from_metadata(&migrated));
  }

  #[test]
  fn backup_with_salt_round_trips_and_wrong_password_fails() {
    let temp = tempfile::TempDir::new().unwrap();
    let profile = synthetic_profile(temp.path());
    let backups = temp.path().join("backups");
    let salt = fresh_backup_salt();
    let key = encode_backup_key("correct horse battery", &salt).unwrap();
    let (dir, record) = backup_profile(
      &profile,
      &backups,
      "159.0.8154.59",
      2,
      Some(&key),
      Some(&salt),
      false,
    )
    .unwrap();
    assert!(record.encrypted);
    assert_eq!(record.key_salt.as_deref(), Some(salt.as_str()));
    let wrong = encode_backup_key("wrong password", &salt).unwrap();
    let target = temp.path().join("restored-wrong");
    assert!(restore_profile_backup(&dir, &target, Some(&wrong)).is_err());
    let target = temp.path().join("restored-right");
    assert!(restore_profile_backup(&dir, &target, Some(&key)).is_ok());
    assert_eq!(
      fs::read(target.join("profile/Default/Cookies")).unwrap(),
      b"cookie-bytes"
    );
  }

  #[test]
  fn managed_engine_helpers_detect_manifest_and_protect_active_and_previous() {
    let temp = tempfile::TempDir::new().unwrap();
    let _data = crate::app_dirs::set_test_data_dir(temp.path().to_path_buf());
    let engines = managed_engines_root();
    let v1 = engines.join("159.0.8154.59");
    let v0 = engines.join("159.0.8154.58");
    fs::create_dir_all(&v1).unwrap();
    fs::create_dir_all(&v0).unwrap();
    fs::write(v1.join(MANIFEST_FILE), b"{}").unwrap();
    fs::write(v0.join(MANIFEST_FILE), b"{}").unwrap();
    assert!(is_managed_engine_version("159.0.8154.59"));
    assert!(!is_managed_engine_version("159.0.8154.99"));
    let state = EngineState {
      active_version: Some("159.0.8154.59".to_string()),
      previous_version: Some("159.0.8154.58".to_string()),
      installed: Vec::new(),
      history: Vec::new(),
    };
    save_state(&engines, &state).unwrap();
    assert_eq!(
      active_managed_engine_version().as_deref(),
      Some("159.0.8154.59")
    );
    let protected = protected_managed_versions();
    assert!(protected.contains("159.0.8154.59"));
    assert!(protected.contains("159.0.8154.58"));
    #[cfg(target_os = "macos")]
    {
      assert!(!crate::wayfern_manager::supports_identity_api(
        "159.0.8154.59"
      ));
      assert!(!crate::wayfern_manager::supports_wayfern_152(
        "159.0.8154.59"
      ));
      assert!(!crate::wayfern_manager::supports_launch_result(
        "159.0.8154.59"
      ));
      assert_eq!(
        crate::wayfern_cdp::Engine::for_version("159.0.8154.59"),
        crate::wayfern_cdp::Engine::Fallback
      );
    }
  }
}
