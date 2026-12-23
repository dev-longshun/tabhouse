//! fingerprint-chromium (github.com/adryfish/fingerprint-chromium) as the
//! browser engine, in place of Wayfern.
//!
//! The engine takes its whole device from launch switches: a 32-bit seed
//! (`--fingerprint`) drives canvas, WebGL, audio, fonts, client rects and CPU
//! cores, and the platform, brand, timezone and languages are named
//! explicitly. A profile stores those values in `WayfernConfig::fingerprint`
//! as a flat JSON object, so every launch of a profile shows the same device.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::api_client::WayfernVersionInfo;

pub const ENGINE_NAME: &str = "fingerprint-chromium";

/// Profile-level fingerprint spoofing tier.
///
/// - `Pure`: High-risk native mode. Passes no GPU, memory, screen, or font
///   spoofing switches and reports the host machine's real CPU core count on
///   same-platform launches. Ideal for Claude, ChatGPT, and other strict
///   single-account environments.
/// - `MultiAccount`: Same-platform multi-account masking mode. Binds a real
///   official Apple Silicon Mac SKU (CPU cores, unified memory/deviceMemory,
///   ANGLE Metal GPU & WebGPU limits), realistic Retina screen/workspace, and
///   an Apple MobileAsset optional font subset, while keeping Canvas noise off
///   by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpoofingMode {
  Pure,
  #[default]
  MultiAccount,
}

impl SpoofingMode {
  pub fn parse(raw: &str) -> Option<Self> {
    match raw.trim().to_ascii_lowercase().as_str() {
      "pure" | "native" => Some(Self::Pure),
      "multi_account" | "multi-account" | "multiaccount" | "masked" => Some(Self::MultiAccount),
      _ => None,
    }
  }

  pub const fn as_str(self) -> &'static str {
    match self {
      Self::Pure => "pure",
      Self::MultiAccount => "multi_account",
    }
  }
}

/// Real logical CPU core count of this host machine (falls back to 8 if unavailable).
pub fn host_cpu_cores() -> u32 {
  std::thread::available_parallelism()
    .map(|n| n.get().min(u32::MAX as usize) as u32)
    .unwrap_or(8)
}

/// The spoofing mode recorded inside a fingerprint device JSON, if any.
///
/// `None` means a legacy profile created before spoofing modes existed; its
/// stored fields keep their original switch behavior without silent mutation.
pub fn device_spoofing_mode(device: &Map<String, Value>) -> Option<SpoofingMode> {
  str_field(device, "spoofingMode").and_then(SpoofingMode::parse)
}

/// Infers the effective spoofing mode for display/API reporting when reading a
/// stored device that may predate the explicit `spoofingMode` field.
pub fn effective_device_spoofing_mode(device: &Map<String, Value>) -> SpoofingMode {
  if let Some(mode) = device_spoofing_mode(device) {
    return mode;
  }
  let has_mac_spoof_fields = device.contains_key("hardwareSku")
    || device.contains_key("gpuProfile")
    || device.contains_key("screenWidth")
    || device.contains_key("optionalFontMask");
  if has_mac_spoof_fields {
    SpoofingMode::MultiAccount
  } else {
    SpoofingMode::Pure
  }
}
const RELEASES_URL: &str =
  "https://api.github.com/repos/adryfish/fingerprint-chromium/releases?per_page=30";

/// SHA-256 digests GitHub reports for each release asset, by download URL.
static DIGESTS: LazyLock<Mutex<HashMap<String, String>>> =
  LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn remember_digests(info: &WayfernVersionInfo) {
  let mut digests = DIGESTS.lock().unwrap_or_else(|p| p.into_inner());
  for (url, digest) in &info.digests {
    digests.insert(url.clone(), digest.clone());
  }
}

/// The digest of `download_url` from the release listing, if it was listed.
pub fn known_digest(download_url: &str) -> Option<String> {
  DIGESTS
    .lock()
    .unwrap_or_else(|p| p.into_inner())
    .get(download_url)
    .cloned()
}

/// The downloads slot an engine release asset serves, from its file name.
fn slot_of_asset(name: &str) -> Option<&'static str> {
  if name.ends_with("_macos.dmg") {
    // The project publishes Apple Silicon builds only.
    Some("macos-arm64")
  } else if name.ends_with("_windows_x64.zip") {
    Some("windows-x64")
  } else if name.ends_with("_linux.tar.xz") && name.contains("x86_64") {
    Some("linux-x64")
  } else {
    None
  }
}

/// Builds the manifest for this host from the GitHub release listing: the
/// newest release that ships an asset for `slot`.
pub fn manifest_from_releases(releases: &Value, slot: &str) -> Option<WayfernVersionInfo> {
  let mut best: Option<(String, String, Option<String>)> = None;
  for release in releases.as_array()? {
    if release.get("draft").and_then(Value::as_bool) == Some(true) {
      continue;
    }
    let Some(tag) = release.get("tag_name").and_then(Value::as_str) else {
      continue;
    };
    let Some(assets) = release.get("assets").and_then(Value::as_array) else {
      continue;
    };
    for asset in assets {
      let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
      if slot_of_asset(name) != Some(slot) {
        continue;
      }
      let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) else {
        continue;
      };
      let digest = asset
        .get("digest")
        .and_then(Value::as_str)
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_string);
      let newer = best
        .as_ref()
        .is_none_or(|(version, _, _)| crate::api_client::is_version_newer(tag, version));
      if newer {
        best = Some((tag.to_string(), url.to_string(), digest));
      }
    }
  }
  let (version, url, digest) = best?;
  let mut downloads = HashMap::new();
  downloads.insert(slot.to_string(), Some(url.clone()));
  let mut digests = HashMap::new();
  if let Some(digest) = digest {
    digests.insert(url, digest);
  }
  Some(WayfernVersionInfo {
    version,
    downloads,
    revision: None,
    digests,
  })
}

pub async fn fetch_manifest(
  client: &reqwest::Client,
  slot: &str,
) -> Result<WayfernVersionInfo, Box<dyn std::error::Error + Send + Sync>> {
  let response = client
    .get(RELEASES_URL)
    .header("User-Agent", "tabhouse-browser")
    .header("Accept", "application/vnd.github+json")
    .send()
    .await?;
  if !response.status().is_success() {
    return Err(format!("GitHub releases returned status {}", response.status()).into());
  }
  let releases: Value = response.json().await?;
  let info = manifest_from_releases(&releases, slot)
    .ok_or_else(|| format!("No {ENGINE_NAME} release ships a build for {slot}"))?;
  remember_digests(&info);
  Ok(info)
}

fn navigator_platform(os: &str) -> &'static str {
  match os {
    "windows" => "Win32",
    "linux" => "Linux x86_64",
    _ => "MacIntel",
  }
}

fn user_agent(os: &str, major: &str) -> String {
  let system = match os {
    "windows" => "Windows NT 10.0; Win64; x64",
    "linux" => "X11; Linux x86_64",
    _ => "Macintosh; Intel Mac OS X 10_15_7",
  };
  format!(
    "Mozilla/5.0 ({system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36"
  )
}

/// CPU core counts real Windows/Linux machines report, paired with coherent memory.
fn non_mac_hardware_choices() -> &'static [(u32, u32)] {
  &[(8, 16), (12, 16), (16, 32), (4, 8), (6, 16), (20, 32)]
}

/// A new device for `os` on engine `version` using the default multi-account
/// spoofing mode.
#[cfg(test)]
pub fn generate_device(os: &str, version: &str) -> Value {
  let seed: u32 = rand::random::<u32>().max(1);
  generate_device_with_seed(os, version, seed)
}

#[cfg(test)]
pub fn generate_device_with_seed(os: &str, version: &str, seed: u32) -> Value {
  generate_device_with_options(os, version, seed, SpoofingMode::MultiAccount, None, false)
    .expect("auto-selected SKU is always valid")
}

/// Generates a new device for `os` on engine `version` with explicit spoofing
/// mode, optional macOS SKU pin, and canvas noise preference.
pub fn generate_device_with_options(
  os: &str,
  version: &str,
  seed: u32,
  mode: SpoofingMode,
  sku_id: Option<&str>,
  canvas_noise: bool,
) -> Result<Value, String> {
  let seed = seed.max(1);
  let major = version.split('.').next().unwrap_or("148");
  let mut obj = Map::new();
  obj.insert("engine".into(), json!(ENGINE_NAME));
  obj.insert("seed".into(), json!(seed));
  obj.insert("operatingSystem".into(), json!(os));
  obj.insert("platform".into(), json!(navigator_platform(os)));
  obj.insert("brand".into(), json!("Chrome"));
  obj.insert("userAgent".into(), json!(user_agent(os, major)));
  obj.insert("spoofingMode".into(), json!(mode.as_str()));
  obj.insert("canvasNoise".into(), json!(canvas_noise));

  match mode {
    SpoofingMode::Pure => {
      // Pure high-risk mode: never attach spoofed GPU, memory, screen, or font
      // fields so the browser presents this machine's authentic hardware.
      if let Some(id) = sku_id.map(str::trim).filter(|s| !s.is_empty()) {
        // Still validate an explicitly provided SKU id so invalid inputs fail fast.
        if crate::mac_sku::find_mac_sku(id).is_none() {
          return Err(crate::backend_error("INVALID_MAC_SKU"));
        }
      }
    }
    SpoofingMode::MultiAccount => {
      if os.eq_ignore_ascii_case("macos") {
        let sku = match sku_id.map(str::trim).filter(|s| !s.is_empty()) {
          Some(id) => crate::mac_sku::find_mac_sku(id)
            .ok_or_else(|| crate::backend_error("INVALID_MAC_SKU"))?,
          None => crate::mac_sku::select_mac_sku_for_seed(seed),
        };
        crate::mac_sku::apply_sku_to_device(&mut obj, sku, seed);
      } else {
        let choices = non_mac_hardware_choices();
        let (cores, memory) = choices[(seed as usize) % choices.len()];
        obj.insert("hardwareConcurrency".into(), json!(cores));
        obj.insert("deviceMemory".into(), json!(memory));
      }
    }
  }

  Ok(Value::Object(obj))
}

/// Applies explicit spoofing mode, optional SKU selection (or `"random"` to
/// re-roll), and optional `canvas_noise` override onto an existing device JSON
/// while preserving route-derived location fields (`timezone`, `language`,
/// `languages`, coordinates) and existing `seed` (unless re-rolling).
pub fn apply_spoofing_settings_to_device(
  device: &mut Map<String, Value>,
  os: &str,
  version: &str,
  mode: Option<SpoofingMode>,
  sku_id: Option<&str>,
  exclude_sku_id: Option<&str>,
  canvas_noise: Option<bool>,
) -> Result<(), String> {
  let existing_seed = device
    .get("seed")
    .and_then(|v| {
      v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    })
    .map(|v| (v as u32).max(1))
    .unwrap_or_else(|| rand::random::<u32>().max(1));

  if !device.contains_key("engine") {
    device.insert("engine".into(), json!(ENGINE_NAME));
  }
  if !device.contains_key("seed") {
    device.insert("seed".into(), json!(existing_seed));
  }
  if !device.contains_key("operatingSystem") {
    device.insert("operatingSystem".into(), json!(os));
  }
  if !device.contains_key("platform") {
    device.insert("platform".into(), json!(navigator_platform(os)));
  }
  if !device.contains_key("brand") {
    device.insert("brand".into(), json!("Chrome"));
  }
  if !device.contains_key("userAgent") {
    let major = version.split('.').next().unwrap_or("148");
    device.insert("userAgent".into(), json!(user_agent(os, major)));
  }

  let effective_mode = mode.unwrap_or_else(|| effective_device_spoofing_mode(device));
  if mode.is_some() || sku_id.is_some() {
    device.insert("spoofingMode".into(), json!(effective_mode.as_str()));
  }

  if let Some(noise) = canvas_noise {
    device.insert("canvasNoise".into(), json!(noise));
  } else if !device.contains_key("canvasNoise") {
    device.insert("canvasNoise".into(), json!(false));
  }

  match effective_mode {
    SpoofingMode::Pure => {
      if let Some(id) = sku_id
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("random"))
      {
        if crate::mac_sku::find_mac_sku(id).is_none() {
          return Err(crate::backend_error("INVALID_MAC_SKU"));
        }
      }
      crate::mac_sku::clear_sku_from_device(device);
    }
    SpoofingMode::MultiAccount => {
      if os.eq_ignore_ascii_case("macos") {
        let requested = sku_id.map(str::trim).filter(|s| !s.is_empty());
        let is_reroll = requested.is_some_and(|s| s.eq_ignore_ascii_case("random"));
        if is_reroll {
          let new_seed = rand::random::<u32>().max(1);
          let current_sku = exclude_sku_id
            .or_else(|| str_field(device, "hardwareSku"))
            .map(str::to_string);
          let sku = crate::mac_sku::select_mac_sku_excluding(new_seed, current_sku.as_deref());
          device.insert("seed".into(), json!(new_seed));
          crate::mac_sku::apply_sku_to_device(device, sku, new_seed);
        } else if let Some(id) = requested {
          let sku = crate::mac_sku::find_mac_sku(id)
            .ok_or_else(|| crate::backend_error("INVALID_MAC_SKU"))?;
          crate::mac_sku::apply_sku_to_device(device, sku, existing_seed);
        } else if str_field(device, "hardwareSku").is_none() {
          let sku = crate::mac_sku::select_mac_sku_for_seed(existing_seed);
          crate::mac_sku::apply_sku_to_device(device, sku, existing_seed);
        }
      } else if !device.contains_key("hardwareConcurrency") {
        let choices = non_mac_hardware_choices();
        let (cores, memory) = choices[(existing_seed as usize) % choices.len()];
        device.insert("hardwareConcurrency".into(), json!(cores));
        device.insert("deviceMemory".into(), json!(memory));
      }
    }
  }

  Ok(())
}

/// Whether the engine adds its seeded noise to canvas readback.
///
/// Cloudflare Turnstile recognises that noise: with it on, the non-interactive
/// challenge fails with 600010 on any seed, and with only it off the same
/// device and exit pass. Without it, canvas shows what this Mac really draws,
/// which every Mac of the same chip and system draws alike. New devices store
/// `false`; a device stored before the setting existed keeps the noise it was
/// created with, so its canvas does not change under a signed-in account.
pub fn canvas_noise(device: &Map<String, Value>) -> bool {
  device.get("canvasNoise").and_then(Value::as_bool) != Some(false)
}

fn str_field<'a>(device: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
  device
    .get(key)
    .and_then(Value::as_str)
    .map(str::trim)
    .filter(|s| !s.is_empty())
}

/// The engine switches that present `device`, respecting an optional
/// profile-level `spoofing_mode` override from `WayfernConfig`.
#[cfg(test)]
pub fn launch_switches(device: &Map<String, Value>, config_os: Option<&str>) -> Vec<String> {
  launch_switches_with_mode(device, config_os, None)
}

/// The engine switches that present `device` with an optional `WayfernConfig`
/// spoofing mode override.
///
/// - When the effective mode is `Some(SpoofingMode::Pure)`: never emits GPU,
///   device memory, screen/workspace, or optional font subset switches, and on
///   same-platform launches passes the host's authentic CPU core count so
///   Chromium's `--fingerprint` fallback never randomizes `hardwareConcurrency`.
/// - When `None` (legacy profiles predating spoofing modes) or
///   `Some(SpoofingMode::MultiAccount)`: emits only the hardware/screen/font
///   switches actually persisted in `device`, keeping legacy profiles untouched.
pub fn launch_switches_with_mode(
  device: &Map<String, Value>,
  config_os: Option<&str>,
  config_mode: Option<SpoofingMode>,
) -> Vec<String> {
  let mut args = Vec::new();
  let seed = device.get("seed").and_then(|v| {
    v.as_u64()
      .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
  });
  let Some(seed) = seed else {
    return args;
  };
  args.push(format!("--fingerprint={}", seed as u32));

  let os = config_os
    .or_else(|| str_field(device, "operatingSystem"))
    .unwrap_or("macos");
  args.push(format!("--fingerprint-platform={os}"));
  if let Some(version) = str_field(device, "platformVersion") {
    args.push(format!("--fingerprint-platform-version={version}"));
  }
  args.push(format!(
    "--fingerprint-brand={}",
    str_field(device, "brand").unwrap_or("Chrome")
  ));
  if let Some(version) = str_field(device, "brandVersion") {
    args.push(format!("--fingerprint-brand-version={version}"));
  }

  let explicit_mode = config_mode.or_else(|| device_spoofing_mode(device));
  if explicit_mode == Some(SpoofingMode::Pure) {
    // High-risk pure mode: pin CPU concurrency to the real host core count on
    // same-platform launches so Chromium does not derive a synthetic core count
    // from `--fingerprint`, and omit GPU/memory/screen/font spoofing switches.
    if os.eq_ignore_ascii_case(&crate::profile::types::get_host_os()) {
      args.push(format!(
        "--fingerprint-hardware-concurrency={}",
        host_cpu_cores()
      ));
    } else if let Some(cores) = device.get("hardwareConcurrency").and_then(Value::as_u64) {
      args.push(format!("--fingerprint-hardware-concurrency={cores}"));
    }
  } else {
    if let Some(cores) = device.get("hardwareConcurrency").and_then(Value::as_u64) {
      args.push(format!("--fingerprint-hardware-concurrency={cores}"));
    }
    if let Some(memory) = device
      .get("deviceMemory")
      .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
      .filter(|&m| m > 0)
    {
      let bucket = crate::mac_sku::approximate_device_memory_gb(memory.min(u32::MAX as u64) as u32);
      args.push(format!("--fingerprint-device-memory={bucket}"));
    }
    if let Some(gpu_profile) = str_field(device, "gpuProfile") {
      if crate::mac_sku::is_known_gpu_slug(gpu_profile) {
        args.push(format!(
          "--fingerprint-gpu={}",
          gpu_profile.to_ascii_lowercase()
        ));
      }
    }
    if let (Some(w), Some(h)) = (
      device
        .get("screenWidth")
        .and_then(Value::as_u64)
        .filter(|&v| (320..=16384).contains(&v)),
      device
        .get("screenHeight")
        .and_then(Value::as_u64)
        .filter(|&v| (240..=16384).contains(&v)),
    ) {
      args.push(format!("--fingerprint-screen-width={w}"));
      args.push(format!("--fingerprint-screen-height={h}"));
      if let Some(avail_top) = device
        .get("screenAvailTop")
        .and_then(Value::as_u64)
        .filter(|&v| v < h)
      {
        args.push(format!("--fingerprint-screen-avail-top={avail_top}"));
      }
      if let Some(avail_height) = device
        .get("screenAvailHeight")
        .and_then(Value::as_u64)
        .filter(|&v| v >= 100 && v < h)
      {
        args.push(format!("--fingerprint-screen-avail-height={avail_height}"));
      }
    }
    if let Some(font_mask) = device
      .get("optionalFontMask")
      .and_then(Value::as_u64)
      .filter(|&m| m <= 0x3F)
    {
      args.push(format!("--fingerprint-font-subset={font_mask}"));
    }
  }
  if !canvas_noise(device) {
    args.push("--disable-spoofing=canvas".to_string());
  }
  if let Some(timezone) = str_field(device, "timezone") {
    args.push(format!("--timezone={timezone}"));
  }
  if let Some(language) = str_field(device, "language") {
    args.push(format!("--lang={language}"));
    let languages = device_languages(device, language);
    args.push(format!("--accept-lang={}", languages.join(",")));
    if cfg!(target_os = "macos") {
      args.extend(cocoa_language_switches(&languages));
    }
  }
  args
}

/// The device's language list, falling back to its single language.
pub fn device_languages(device: &Map<String, Value>, language: &str) -> Vec<String> {
  let list: Vec<String> = device
    .get("languages")
    .and_then(Value::as_array)
    .map(|list| {
      list
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
    })
    .unwrap_or_default();
  if list.is_empty() {
    vec![language.to_string()]
  } else {
    list
  }
}

/// On macOS the browser ignores `--lang`: its UI locale comes from the Cocoa
/// `AppleLanguages` preference, and it hands that locale to every renderer as
/// `--lang`, which is where `Intl`'s default locale comes from. Without this a
/// profile set to en-US on a Chinese Mac reports `Intl` in zh-CN.
///
/// `-AppleLanguages <plist>` sets the preference in the process's own argument
/// domain, so it touches neither the system setting nor any other browser.
/// The value is also a positional argument to Chromium, which opens positional
/// arguments as tabs; the trailing `"|"` entry makes it an invalid URL (`|` is
/// a forbidden host character), so Chromium drops it instead of opening
/// `http://(en-us)/`. Cocoa skips the entry as an unknown language.
pub fn cocoa_language_switches(languages: &[String]) -> Vec<String> {
  let tags: Vec<&str> = languages
    .iter()
    .map(String::as_str)
    .filter(|tag| {
      !tag.is_empty()
        && tag
          .chars()
          .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
    .collect();
  if tags.is_empty() {
    return Vec::new();
  }
  vec![
    "-AppleLanguages".to_string(),
    format!("({},\"|\")", tags.join(",")),
  ]
}

/// Read-only page expression the launcher evaluates after a launch to read
/// the locale the browser actually presents.
pub const LOCALE_PROBE: &str = "(() => { const d = Intl.DateTimeFormat().resolvedOptions(); \
  return { language: navigator.language, languages: Array.from(navigator.languages), \
  intlLocale: d.locale, numberLocale: Intl.NumberFormat().resolvedOptions().locale, \
  timeZone: d.timeZone }; })()";

fn primary_subtag(tag: &str) -> String {
  tag
    .split(['-', '_'])
    .next()
    .unwrap_or_default()
    .to_ascii_lowercase()
}

/// What the page reports against what the device declares, one line per
/// value that disagrees (`name: actual (expected X)`). Empty means every
/// declared value took effect.
///
/// `Intl` can only take one of the browser's own UI locales, so a device on
/// `ja-JP` gets `ja`: the same language counts as applied.
pub fn locale_mismatches(device: &Map<String, Value>, observed: &Value) -> Vec<String> {
  let mut out = Vec::new();
  let read = |key: &str| observed.get(key).and_then(Value::as_str).unwrap_or("");
  if let Some(timezone) = str_field(device, "timezone") {
    let actual = read("timeZone");
    if !actual.eq_ignore_ascii_case(timezone) {
      out.push(format!("timeZone: {actual} (expected {timezone})"));
    }
  }
  if let Some(language) = str_field(device, "language") {
    let actual = read("language");
    if actual != language {
      out.push(format!(
        "navigator.language: {actual} (expected {language})"
      ));
    }
    let expected = device_languages(device, language);
    let actual: Vec<&str> = observed
      .get("languages")
      .and_then(Value::as_array)
      .map(|list| list.iter().filter_map(Value::as_str).collect())
      .unwrap_or_default();
    if actual != expected {
      out.push(format!(
        "navigator.languages: {} (expected {})",
        actual.join(","),
        expected.join(",")
      ));
    }
    for (key, name) in [
      ("intlLocale", "Intl.DateTimeFormat"),
      ("numberLocale", "Intl.NumberFormat"),
    ] {
      let actual = read(key);
      if primary_subtag(actual) != primary_subtag(language) {
        out.push(format!("{name}: {actual} (expected {language})"));
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_newest_release_with_a_host_build_wins() {
    let releases = json!([
      { "tag_name": "150.0.7871.186", "assets": [
        { "name": "ungoogled-chromium_150.0.7871.186-1.1_windows_x64.zip",
          "browser_download_url": "https://x/150.zip", "digest": "sha256:aa" } ] },
      { "tag_name": "148.0.7778.215", "assets": [
        { "name": "ungoogled-chromium_148.0.7778.215-1.1_macos.dmg",
          "browser_download_url": "https://x/148.dmg", "digest": "sha256:bb" },
        { "name": "ungoogled-chromium_148.0.7778.215-1.1_windows_x64.zip",
          "browser_download_url": "https://x/148.zip", "digest": "sha256:cc" } ] }
    ]);
    let mac = manifest_from_releases(&releases, "macos-arm64").unwrap();
    assert_eq!(mac.version, "148.0.7778.215");
    assert_eq!(mac.digests.get("https://x/148.dmg").unwrap(), "bb");
    let win = manifest_from_releases(&releases, "windows-x64").unwrap();
    assert_eq!(win.version, "150.0.7871.186");
    assert!(manifest_from_releases(&releases, "linux-arm64").is_none());
  }

  #[test]
  fn a_device_launches_with_its_seed_and_location() {
    let mut device = generate_device("macos", "148.0.7778.215");
    let obj = device.as_object_mut().unwrap();
    obj.insert("timezone".into(), json!("Asia/Tokyo"));
    obj.insert("language".into(), json!("ja-JP"));
    obj.insert("languages".into(), json!(["ja-JP", "ja"]));
    let seed = obj["seed"].as_u64().unwrap();
    let args = launch_switches(obj, None);
    assert!(args.contains(&format!("--fingerprint={seed}")));
    assert!(args.contains(&"--fingerprint-platform=macos".to_string()));
    assert!(args.contains(&"--timezone=Asia/Tokyo".to_string()));
    assert!(args.contains(&"--accept-lang=ja-JP,ja".to_string()));
    assert!(obj["userAgent"].as_str().unwrap().contains("Chrome/148."));
  }

  #[test]
  fn on_macos_the_cocoa_locale_follows_the_device_languages() {
    let mut device = generate_device("macos", "148.0.7778.215");
    let obj = device.as_object_mut().unwrap();
    obj.insert("language".into(), json!("en-US"));
    obj.insert("languages".into(), json!(["en-US", "en"]));
    let args = launch_switches(obj, None);
    let at = args.iter().position(|a| a == "-AppleLanguages");
    if cfg!(target_os = "macos") {
      let at = at.expect("macOS launches name the Cocoa languages");
      assert_eq!(args[at + 1], "(en-US,en,\"|\")");
    } else {
      assert!(at.is_none());
    }
  }

  #[test]
  fn cocoa_languages_skip_tags_that_could_break_the_plist() {
    let langs = vec!["ja".to_string(), "x\"y".to_string(), "zh_CN".to_string()];
    assert_eq!(
      cocoa_language_switches(&langs),
      vec![
        "-AppleLanguages".to_string(),
        "(ja,zh_CN,\"|\")".to_string()
      ]
    );
    assert!(cocoa_language_switches(&["(".to_string()]).is_empty());
  }

  #[test]
  fn a_device_without_languages_uses_its_language() {
    let device = json!({ "language": "de-DE" });
    assert_eq!(
      device_languages(device.as_object().unwrap(), "de-DE"),
      vec!["de-DE"]
    );
  }

  fn us_device() -> Map<String, Value> {
    json!({
      "seed": 1, "timezone": "America/Los_Angeles",
      "language": "en-US", "languages": ["en-US", "en"]
    })
    .as_object()
    .cloned()
    .unwrap()
  }

  #[test]
  fn a_page_on_the_declared_locale_has_no_mismatch() {
    let observed = json!({
      "language": "en-US", "languages": ["en-US", "en"],
      "intlLocale": "en-US", "numberLocale": "en-US",
      "timeZone": "America/Los_Angeles"
    });
    assert!(locale_mismatches(&us_device(), &observed).is_empty());
  }

  #[test]
  fn an_intl_locale_left_on_the_host_language_is_reported() {
    let observed = json!({
      "language": "en-US", "languages": ["en-US", "en"],
      "intlLocale": "zh-CN", "numberLocale": "zh-CN",
      "timeZone": "America/Los_Angeles"
    });
    assert_eq!(
      locale_mismatches(&us_device(), &observed),
      vec![
        "Intl.DateTimeFormat: zh-CN (expected en-US)",
        "Intl.NumberFormat: zh-CN (expected en-US)"
      ]
    );
  }

  #[test]
  fn intl_on_the_same_language_without_the_region_counts_as_applied() {
    let device = json!({ "language": "ja-JP", "languages": ["ja-JP", "ja"] });
    let observed = json!({
      "language": "ja-JP", "languages": ["ja-JP", "ja"],
      "intlLocale": "ja", "numberLocale": "ja"
    });
    assert!(locale_mismatches(device.as_object().unwrap(), &observed).is_empty());
  }

  #[test]
  fn a_wrong_timezone_and_language_list_are_reported() {
    let observed = json!({
      "language": "en-US", "languages": ["zh-CN"],
      "intlLocale": "en-US", "numberLocale": "en-US",
      "timeZone": "Asia/Shanghai"
    });
    let found = locale_mismatches(&us_device(), &observed);
    assert_eq!(found.len(), 2);
    assert!(found[0].starts_with("timeZone: Asia/Shanghai"));
    assert!(found[1].starts_with("navigator.languages: zh-CN"));
  }

  #[test]
  fn a_new_device_draws_canvas_without_noise() {
    let device = generate_device("macos", "148.0.7778.215");
    let obj = device.as_object().unwrap();
    assert!(!canvas_noise(obj));
    assert!(launch_switches(obj, None).contains(&"--disable-spoofing=canvas".to_string()));
  }

  #[test]
  fn a_device_stored_before_the_setting_keeps_its_canvas_noise() {
    let device = json!({ "seed": 7 });
    let obj = device.as_object().unwrap();
    assert!(canvas_noise(obj));
    assert!(!launch_switches(obj, None)
      .iter()
      .any(|a| a.starts_with("--disable-spoofing")));
    let on = json!({ "seed": 7, "canvasNoise": true });
    assert!(canvas_noise(on.as_object().unwrap()));
  }

  #[test]
  fn a_device_without_a_seed_adds_no_switches() {
    let device = json!({ "platform": "MacIntel" });
    assert!(launch_switches(device.as_object().unwrap(), None).is_empty());
  }

  #[test]
  fn a_new_macos_device_binds_an_official_mac_sku_and_emits_linked_switches() {
    for seed in [1u32, 42, 230335, 999999, 2649310589] {
      let device = generate_device_with_seed("macos", "159.0.8154.59", seed);
      let obj = device.as_object().unwrap();
      let sku_id = obj["hardwareSku"].as_str().expect("hardwareSku persisted");
      let sku = crate::mac_sku::find_mac_sku(sku_id).expect("SKU exists in catalog");
      assert_eq!(
        obj["hardwareConcurrency"].as_u64(),
        Some(sku.hardware_concurrency as u64)
      );
      assert_eq!(
        obj["unifiedMemoryGb"].as_u64(),
        Some(sku.unified_memory_gb as u64)
      );
      assert_eq!(obj["deviceMemory"].as_u64(), Some(sku.device_memory as u64));
      assert_eq!(obj["gpuProfile"].as_str(), Some(sku.gpu_slug));
      assert_eq!(obj["webglVendor"].as_str(), Some("Google Inc. (Apple)"));
      assert_eq!(
        obj["webglRenderer"].as_str(),
        Some(sku.webgl_renderer().as_str())
      );
      assert_eq!(
        obj["webglMaxSamples"].as_u64(),
        Some(sku.webgl_max_samples as u64)
      );
      assert_eq!(obj["screenWidth"].as_u64(), Some(sku.screen_width as u64));
      assert_eq!(obj["screenHeight"].as_u64(), Some(sku.screen_height as u64));
      let (exp_top, exp_ah) = crate::mac_sku::mac_screen_workspace_for_seed(sku, seed);
      assert_eq!(obj["screenAvailTop"].as_u64(), Some(exp_top as u64));
      assert_eq!(obj["screenAvailHeight"].as_u64(), Some(exp_ah as u64));
      assert_eq!(
        obj["optionalFontMask"].as_u64(),
        Some(crate::mac_sku::select_optional_font_mask_for_seed(seed) as u64)
      );
      assert_eq!(
        obj["devicePixelRatio"].as_u64(),
        Some(sku.device_pixel_ratio as u64)
      );

      let args = launch_switches(obj, None);
      assert!(args.contains(&format!(
        "--fingerprint-hardware-concurrency={}",
        sku.hardware_concurrency
      )));
      assert!(args.contains(&format!(
        "--fingerprint-device-memory={}",
        sku.device_memory
      )));
      assert!(args.contains(&format!("--fingerprint-gpu={}", sku.gpu_slug)));
      assert!(args.contains(&format!("--fingerprint-screen-width={}", sku.screen_width)));
      assert!(args.contains(&format!(
        "--fingerprint-screen-height={}",
        sku.screen_height
      )));
      assert!(args.contains(&format!("--fingerprint-screen-avail-top={exp_top}")));
      assert!(args.contains(&format!("--fingerprint-screen-avail-height={exp_ah}")));
      assert!(args.contains(&format!(
        "--fingerprint-font-subset={}",
        crate::mac_sku::select_optional_font_mask_for_seed(seed)
      )));
      assert!(args.contains(&"--disable-spoofing=canvas".to_string()));
    }
  }

  #[test]
  fn a_legacy_device_without_sku_fields_does_not_emit_memory_or_gpu_switches() {
    let legacy = json!({
      "engine": ENGINE_NAME,
      "seed": 123456,
      "operatingSystem": "macos",
      "hardwareConcurrency": 10,
      "canvasNoise": false
    });
    let args = launch_switches(legacy.as_object().unwrap(), None);
    assert!(args.contains(&"--fingerprint=123456".to_string()));
    assert!(args.contains(&"--fingerprint-hardware-concurrency=10".to_string()));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-device-memory=")));
    assert!(!args.iter().any(|a| a.starts_with("--fingerprint-gpu=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-screen-width=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-font-subset=")));
  }

  #[test]
  fn device_memory_switch_quantizes_non_power_of_two_values() {
    let device = json!({
      "seed": 42,
      "operatingSystem": "macos",
      "deviceMemory": 24,
      "gpuProfile": "apple-m4-pro",
      "canvasNoise": false
    });
    let args = launch_switches(device.as_object().unwrap(), None);
    assert!(args.contains(&"--fingerprint-device-memory=16".to_string()));
    assert!(args.contains(&"--fingerprint-gpu=apple-m4-pro".to_string()));
  }

  #[test]
  fn pure_mode_omits_hardware_screen_and_font_spoofing_switches() {
    let device = generate_device_with_options(
      "macos",
      "159.0.8154.59",
      777,
      SpoofingMode::Pure,
      None,
      false,
    )
    .unwrap();
    let obj = device.as_object().unwrap();
    assert_eq!(obj["spoofingMode"].as_str(), Some("pure"));
    assert_eq!(obj["canvasNoise"].as_bool(), Some(false));
    assert!(obj.get("hardwareSku").is_none());
    assert!(obj.get("gpuProfile").is_none());
    assert!(obj.get("deviceMemory").is_none());
    assert!(obj.get("screenWidth").is_none());
    assert!(obj.get("optionalFontMask").is_none());

    let args = launch_switches(obj, None);
    assert!(args.contains(&"--fingerprint=777".to_string()));
    assert!(args.contains(&"--disable-spoofing=canvas".to_string()));
    assert!(!args.iter().any(|a| a.starts_with("--fingerprint-gpu=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-device-memory=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-screen-width=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-font-subset=")));
    if cfg!(target_os = "macos") {
      assert!(args.contains(&format!(
        "--fingerprint-hardware-concurrency={}",
        host_cpu_cores()
      )));
    }
  }

  #[test]
  fn pure_mode_override_suppresses_leftover_sku_fields_and_respects_canvas_noise() {
    let mut device = generate_device_with_options(
      "macos",
      "159.0.8154.59",
      42,
      SpoofingMode::MultiAccount,
      Some("mbp14-m4pro-14c-24g"),
      true,
    )
    .unwrap();
    let obj = device.as_object_mut().unwrap();
    let args = launch_switches_with_mode(obj, Some("macos"), Some(SpoofingMode::Pure));
    assert!(!args.iter().any(|a| a.starts_with("--fingerprint-gpu=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-device-memory=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-screen-width=")));
    assert!(!args
      .iter()
      .any(|a| a.starts_with("--fingerprint-font-subset=")));
    assert!(
      !args.iter().any(|a| a.starts_with("--disable-spoofing")),
      "explicit canvasNoise=true must remain effective even in pure mode"
    );
  }

  #[test]
  fn apply_spoofing_settings_preserves_location_and_switches_modes_cleanly() {
    let mut device = generate_device_with_options(
      "macos",
      "159.0.8154.59",
      12345,
      SpoofingMode::MultiAccount,
      Some("mba13-m1-8c-8g"),
      false,
    )
    .unwrap();
    let obj = device.as_object_mut().unwrap();
    obj.insert("timezone".into(), json!("America/Los_Angeles"));
    obj.insert("language".into(), json!("en-US"));
    obj.insert("languages".into(), json!(["en-US", "en"]));

    // Switch to Pure mode: location & seed survive, SKU fields are cleared.
    apply_spoofing_settings_to_device(
      obj,
      "macos",
      "159.0.8154.59",
      Some(SpoofingMode::Pure),
      None,
      None,
      None,
    )
    .unwrap();
    assert_eq!(obj["spoofingMode"].as_str(), Some("pure"));
    assert_eq!(obj["seed"].as_u64(), Some(12345));
    assert_eq!(obj["timezone"].as_str(), Some("America/Los_Angeles"));
    assert!(obj.get("hardwareSku").is_none());

    // Switch back to MultiAccount with a specific SKU: location survives, SKU is bound.
    apply_spoofing_settings_to_device(
      obj,
      "macos",
      "159.0.8154.59",
      Some(SpoofingMode::MultiAccount),
      Some("mbp16-m5max-18c-64g"),
      None,
      Some(true),
    )
    .unwrap();
    assert_eq!(obj["spoofingMode"].as_str(), Some("multi_account"));
    assert_eq!(obj["hardwareSku"].as_str(), Some("mbp16-m5max-18c-64g"));
    assert_eq!(obj["hardwareConcurrency"].as_u64(), Some(18));
    assert_eq!(obj["deviceMemory"].as_u64(), Some(32));
    assert_eq!(obj["gpuProfile"].as_str(), Some("apple-m5-max"));
    assert_eq!(obj["canvasNoise"].as_bool(), Some(true));
    assert_eq!(obj["timezone"].as_str(), Some("America/Los_Angeles"));

    // Re-roll picks a different official SKU.
    apply_spoofing_settings_to_device(
      obj,
      "macos",
      "159.0.8154.59",
      Some(SpoofingMode::MultiAccount),
      Some("random"),
      Some("mbp16-m5max-18c-64g"),
      Some(false),
    )
    .unwrap();
    assert_ne!(obj["hardwareSku"].as_str(), Some("mbp16-m5max-18c-64g"));
    assert!(crate::mac_sku::find_mac_sku(obj["hardwareSku"].as_str().unwrap()).is_some());
    assert_eq!(obj["canvasNoise"].as_bool(), Some(false));
    assert_eq!(obj["timezone"].as_str(), Some("America/Los_Angeles"));

    // Invalid SKU id is rejected with INVALID_MAC_SKU.
    let err = apply_spoofing_settings_to_device(
      obj,
      "macos",
      "159.0.8154.59",
      Some(SpoofingMode::MultiAccount),
      Some("not-a-real-mac"),
      None,
      None,
    )
    .unwrap_err();
    assert!(err.contains("INVALID_MAC_SKU"), "{err}");
  }
}
