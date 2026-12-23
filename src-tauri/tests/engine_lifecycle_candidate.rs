use donutbrowser_lib::engine_lifecycle::{
  compatibility_problems, install_engine, load_verified_manifest, preflight_candidate,
  set_active_engine, verify_artifact, verify_bundle_signature, EngineFile, EngineManifest,
  EngineSymlink, HostFacts, InstallOptions,
};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serial_test::serial;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn hex(bytes: &[u8]) -> String {
  bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_file(path: &Path) -> String {
  let bytes = fs::read(path).unwrap();
  hex(&Sha256::digest(&bytes))
}

fn keypair() -> (Ed25519KeyPair, String) {
  let rng = ring::rand::SystemRandom::new();
  let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
  let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
  let public = hex(pair.public_key().as_ref());
  (pair, public)
}

fn host() -> HostFacts {
  HostFacts {
    arch: "arm64".into(),
    os_major: 26,
    os_minor: 5,
    app_version: "1.0.2".into(),
    sidecar_version: "1.0.2".into(),
  }
}

fn write_executable(path: &Path, body: &str) {
  fs::create_dir_all(path.parent().unwrap()).unwrap();
  fs::write(path, body).unwrap();
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
  }
}

/// Build a minimal, ad-hoc signed app bundle plus a component dylib and a
/// signed manifest. The signing key is generated per test and pinned through
/// `TABHOUSE_ENGINE_PUBLIC_KEY`, so the real verifier runs end to end.
fn build_package_with_key(root: &Path, version: &str, pair: &Ed25519KeyPair) -> EngineManifest {
  let app = root.join("Chromium.app");
  write_executable(
    &app.join("Contents/MacOS/Chromium"),
    &format!("#!/bin/sh\necho {version}\n"),
  );
  fs::write(
    app.join("Contents/Info.plist"),
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>Chromium</string><key>CFBundleIdentifier</key><string>com.tabhouse.fake-engine</string><key>CFBundleName</key><string>Chromium</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n",
  )
  .unwrap();
  let status = Command::new("codesign")
    .args(["--force", "--sign", "-", app.to_str().unwrap()])
    .status()
    .unwrap();
  assert!(status.success(), "ad-hoc codesign failed");

  let dylib = root.join("libEGL.dylib");
  fs::write(&dylib, b"component-dylib-bytes").unwrap();

  let mut files = Vec::new();
  fn collect(root: &Path, prefix: &str, out: &mut Vec<EngineFile>) {
    for entry in fs::read_dir(root.join(prefix)).unwrap().flatten() {
      let name = entry.file_name().to_string_lossy().to_string();
      let rel = if prefix.is_empty() {
        name
      } else {
        format!("{prefix}/{name}")
      };
      let meta = fs::symlink_metadata(entry.path()).unwrap();
      if meta.is_dir() {
        collect(root, &rel, out);
      } else if meta.is_file() {
        out.push(EngineFile {
          path: rel,
          sha256: sha256_file(&entry.path()),
          bytes: meta.len(),
        });
      }
    }
  }
  collect(root, "Chromium.app", &mut files);
  files.push(EngineFile {
    path: "libEGL.dylib".to_string(),
    sha256: sha256_file(&dylib),
    bytes: fs::metadata(&dylib).unwrap().len(),
  });
  files.sort_by(|a, b| a.path.cmp(&b.path));
  let manifest = EngineManifest {
    schema: 1,
    version: version.to_string(),
    architecture: "arm64".to_string(),
    min_os: "13.0".to_string(),
    chromium_revision: "feb46ee808abee961e9321277b70b55697d3f8ad".to_string(),
    v8_revision: "f2f87d7723b08e31fde6cca9148937ce907309cf".to_string(),
    patch_sha256: "afe2df75eccee3e57304e47657e1bd77c352ef20f61fd2a1550b61b9c4b4ee4e".to_string(),
    patch_files: 705,
    toolchain_sha256: "11".repeat(32),
    licenses: vec!["licenses/Chromium-LICENSE=abc".to_string()],
    app_min_version: "1.0.0".to_string(),
    app_max_version: "1.99.0".to_string(),
    sidecar_min_version: "1.0.0".to_string(),
    data_format_version: 2,
    executable: "Chromium.app/Contents/MacOS/Chromium".to_string(),
    executable_sha256: sha256_file(&root.join("Chromium.app/Contents/MacOS/Chromium")),
    files,
    symlinks: Vec::<EngineSymlink>::new(),
    recorded_at: "2026-12-21T18:37:41+08:00".to_string(),
  };
  let raw = serde_json::to_vec_pretty(&manifest).unwrap();
  let signature = hex(pair.sign(&raw).as_ref());
  fs::write(root.join("engine-manifest.json"), &raw).unwrap();
  fs::write(root.join("engine-manifest.sig"), format!("{signature}\n")).unwrap();
  manifest
}

fn build_package(root: &Path, version: &str) -> (EngineManifest, String) {
  let (pair, public_key) = keypair();
  let manifest = build_package_with_key(root, version, &pair);
  (manifest, public_key)
}

fn install_options(free: u64, host: Option<HostFacts>) -> InstallOptions {
  InstallOptions {
    require_notarized: false,
    host,
    free_space_override: Some(free),
    cancel: None,
  }
}

fn staging_leftovers(dest: &Path) -> Vec<String> {
  fs::read_dir(dest)
    .unwrap()
    .flatten()
    .map(|e| e.file_name().to_string_lossy().to_string())
    .filter(|name| name.starts_with(".staging-"))
    .collect()
}

#[test]
#[serial]
fn install_upgrade_activate_rollback_and_inventory() {
  let pkg1 = tempfile::TempDir::new().unwrap();
  let pkg2 = tempfile::TempDir::new().unwrap();
  let (pair, public_key) = keypair();
  build_package_with_key(pkg1.path(), "159.0.8154.59", &pair);
  std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &public_key);
  build_package_with_key(pkg2.path(), "159.0.8154.60", &pair);

  let dest = tempfile::TempDir::new().unwrap();
  assert!(preflight_candidate(pkg1.path()).is_ok());

  let first = install_engine(
    pkg1.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap();
  assert_eq!(first.version, "159.0.8154.59");
  assert_eq!(
    fs::read_to_string(dest.path().join("159.0.8154.59/libEGL.dylib")).unwrap(),
    "component-dylib-bytes"
  );

  let second = install_engine(
    pkg2.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap();
  assert_eq!(second.version, "159.0.8154.60");
  let state = donutbrowser_lib::engine_lifecycle::load_state(dest.path());
  assert_eq!(state.active_version.as_deref(), Some("159.0.8154.60"));
  assert_eq!(state.previous_version.as_deref(), Some("159.0.8154.59"));
  assert_eq!(state.installed.len(), 2);
  assert!(staging_leftovers(dest.path()).is_empty());

  let activated = set_active_engine(dest.path(), "159.0.8154.59").unwrap();
  assert_eq!(activated.active_version.as_deref(), Some("159.0.8154.59"));
  assert_eq!(activated.previous_version.as_deref(), Some("159.0.8154.60"));

  let rolled = rollback_active_engine_at(dest.path());
  assert_eq!(rolled.active_version.as_deref(), Some("159.0.8154.60"));
  assert_eq!(rolled.previous_version.as_deref(), Some("159.0.8154.59"));

  // Corrupting an installed file must be visible in the inventory and must
  // refuse activation, while the other version stays usable.
  fs::write(dest.path().join("159.0.8154.59/libEGL.dylib"), b"tampered").unwrap();
  let (_, rows) = engine_inventory_at(dest.path());
  let broken = rows.iter().find(|(v, _, _)| v == "159.0.8154.59").unwrap();
  assert!(!broken.1, "corrupted version must not verify: {broken:?}");
  assert!(set_active_engine(dest.path(), "159.0.8154.59").is_err());
  let good = rows.iter().find(|(v, _, _)| v == "159.0.8154.60").unwrap();
  assert!(good.1);
}

fn rollback_active_engine_at(root: &Path) -> donutbrowser_lib::engine_lifecycle::EngineState {
  let state = donutbrowser_lib::engine_lifecycle::load_state(root);
  set_active_engine(root, state.previous_version.as_deref().unwrap()).unwrap()
}

fn engine_inventory_at(
  root: &Path,
) -> (
  donutbrowser_lib::engine_lifecycle::EngineState,
  Vec<(String, bool, String)>,
) {
  let state = donutbrowser_lib::engine_lifecycle::load_state(root);
  let mut rows = Vec::new();
  for entry in fs::read_dir(root).unwrap().flatten() {
    let name = entry.file_name().to_string_lossy().to_string();
    if name.starts_with('.') || !entry.path().is_dir() {
      continue;
    }
    let ok = load_verified_manifest(&entry.path())
      .map(|(m, _)| verify_artifact(&entry.path(), &m).passed)
      .unwrap_or(false);
    rows.push((name, ok, String::new()));
  }
  (state, rows)
}

#[test]
#[serial]
fn failed_installs_leave_working_version_and_no_staging() {
  let pkg = tempfile::TempDir::new().unwrap();
  let (_, public_key) = build_package(pkg.path(), "159.0.8154.59");
  std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &public_key);
  let dest = tempfile::TempDir::new().unwrap();
  install_engine(
    pkg.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap();

  // Low disk: refused before any copy.
  let err = install_engine(
    pkg.path(),
    dest.path(),
    &install_options(1024, Some(host())),
  )
  .unwrap_err();
  assert!(err.contains("ENGINE_DISK_FULL"), "{err}");
  assert!(staging_leftovers(dest.path()).is_empty());

  // Cancel mid-copy: partial staging removed, installed version untouched.
  let cancel = Arc::new(AtomicBool::new(true));
  let mut options = install_options(u64::MAX, Some(host()));
  options.cancel = Some(cancel);
  let err = install_engine(pkg.path(), dest.path(), &options).unwrap_err();
  assert!(err.contains("ENGINE_INSTALL_CANCELLED"), "{err}");
  assert!(staging_leftovers(dest.path()).is_empty());
  let installed = dest.path().join("159.0.8154.59");
  assert!(verify_artifact(&installed, &load_verified_manifest(&installed).unwrap().0).passed);

  // Incompatible host: refused, nothing staged.
  let mut wrong = host();
  wrong.arch = "x86_64".into();
  let err = install_engine(
    pkg.path(),
    dest.path(),
    &install_options(u64::MAX, Some(wrong)),
  )
  .unwrap_err();
  assert!(err.contains("ENGINE_INCOMPATIBLE"), "{err}");

  // Unexpected top-level file (injected dylib) must be rejected.
  let bad = tempfile::TempDir::new().unwrap();
  let (_, public_key) = build_package(bad.path(), "159.0.8154.61");
  std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &public_key);
  fs::write(bad.path().join("libinjected.dylib"), b"evil").unwrap();
  let err = install_engine(
    bad.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap_err();
  assert!(
    err.contains("ENGINE_ARTIFACT_INVALID") && err.contains("libinjected.dylib"),
    "{err}"
  );
  assert!(!dest.path().join("159.0.8154.61").exists());

  // Tampered manifest: signature gate fails first.
  let tampered = tempfile::TempDir::new().unwrap();
  let (_, public_key) = build_package(tampered.path(), "159.0.8154.62");
  std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &public_key);
  let mut raw = fs::read(tampered.path().join("engine-manifest.json")).unwrap();
  raw.push(b' ');
  fs::write(tampered.path().join("engine-manifest.json"), raw).unwrap();
  let err = install_engine(
    tampered.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap_err();
  assert!(err.contains("ENGINE_SIGNATURE_INVALID"), "{err}");
}

#[test]
#[serial]
fn broken_install_is_moved_aside_and_reinstalled() {
  let pkg = tempfile::TempDir::new().unwrap();
  let (_, public_key) = build_package(pkg.path(), "159.0.8154.59");
  std::env::set_var("TABHOUSE_ENGINE_PUBLIC_KEY", &public_key);
  let dest = tempfile::TempDir::new().unwrap();
  install_engine(
    pkg.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap();
  fs::write(dest.path().join("159.0.8154.59/libEGL.dylib"), b"corrupted").unwrap();
  let again = install_engine(
    pkg.path(),
    dest.path(),
    &install_options(u64::MAX, Some(host())),
  )
  .unwrap();
  assert_eq!(again.version, "159.0.8154.59");
  let installed = dest.path().join("159.0.8154.59");
  assert!(verify_artifact(&installed, &load_verified_manifest(&installed).unwrap().0).passed);
  let aside: Vec<_> = fs::read_dir(dest.path())
    .unwrap()
    .flatten()
    .map(|e| e.file_name().to_string_lossy().to_string())
    .filter(|name| name.starts_with(".broken-159.0.8154.59-"))
    .collect();
  assert_eq!(
    aside.len(),
    1,
    "broken install should be kept aside for diagnosis"
  );
}

#[test]
#[serial]
fn signature_and_compatibility_report_on_real_candidate() {
  // The synthetic tests pin their own key in the environment; the real
  // candidate must verify against the key committed in the repository.
  std::env::remove_var("TABHOUSE_ENGINE_PUBLIC_KEY");
  let Ok(candidate) = std::env::var("TABHOUSE_STAGE235_CANDIDATE") else {
    eprintln!("TABHOUSE_STAGE235_CANDIDATE unset; real-candidate check skipped");
    return;
  };
  let root = PathBuf::from(candidate);
  let (manifest, manifest_sha) = load_verified_manifest(&root).expect("signed manifest");
  let report = verify_artifact(&root, &manifest);
  assert!(report.passed, "artifact invalid: {report:?}");
  let signature = verify_bundle_signature(&root, &manifest);
  assert!(
    signature.codesign_ok,
    "codesign failed: {}",
    signature.detail
  );
  let problems = compatibility_problems(&manifest, &host());
  assert!(problems.is_empty(), "incompatible: {problems:?}");
  assert_eq!(manifest.version, "159.0.8154.59");
  assert!(
    signature.notarized_ok,
    "notarization/spctl failed: {}",
    signature.detail
  );
  assert_eq!(
    manifest.executable_sha256,
    "bb4c992d6aa594294befb329ae283d42a7c0272580bfcb0a850e15111b3fd95e"
  );
  eprintln!(
    "real_candidate_ok version={} manifest_sha256={} files={} symlinks={} notarized={}",
    manifest.version,
    manifest_sha,
    manifest.files.len(),
    manifest.symlinks.len(),
    signature.notarized_ok
  );
}

#[test]
#[serial]
fn real_candidate_installs_into_managed_root_and_rolls_back() {
  std::env::remove_var("TABHOUSE_ENGINE_PUBLIC_KEY");
  let Ok(candidate) = std::env::var("TABHOUSE_STAGE235_CANDIDATE") else {
    eprintln!("TABHOUSE_STAGE235_CANDIDATE unset; real install check skipped");
    return;
  };
  let root = PathBuf::from(candidate);
  let (manifest, _) = load_verified_manifest(&root).unwrap();
  let dest = tempfile::TempDir::new().unwrap();
  let mut strict_opts = install_options(u64::MAX, Some(host()));
  strict_opts.require_notarized = true;
  let installed = install_engine(&root, dest.path(), &strict_opts).unwrap();
  assert_eq!(installed.version, manifest.version);
  assert_eq!(
    installed.manifest_sha256,
    "e4368af29111f0e57b1d1fa4d47febb7e3dfadc65ebb2c075c13a2a1e542878c"
  );
  let target = dest.path().join(&manifest.version);
  let (stored, _) = load_verified_manifest(&target).unwrap();
  assert!(verify_artifact(&target, &stored).passed);
  let stored_sig = verify_bundle_signature(&target, &stored);
  assert!(stored_sig.codesign_ok);
  assert!(stored_sig.notarized_ok);
  // Re-installing the same version is idempotent.
  let again = install_engine(&root, dest.path(), &strict_opts).unwrap();
  assert_eq!(again.version, manifest.version);
  let state = donutbrowser_lib::engine_lifecycle::load_state(dest.path());
  assert_eq!(
    state.active_version.as_deref(),
    Some(manifest.version.as_str())
  );
  assert_eq!(state.installed.len(), 1);
}
