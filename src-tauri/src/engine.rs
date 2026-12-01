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

use serde_json::{json, Map, Value};

use crate::api_client::WayfernVersionInfo;

pub const ENGINE_NAME: &str = "fingerprint-chromium";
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

/// CPU core counts real machines of each OS report, most common first.
fn core_choices(os: &str) -> &'static [u32] {
  match os {
    "macos" => &[8, 10, 12, 8, 10, 14],
    _ => &[8, 12, 16, 4, 6, 20],
  }
}

/// A new device for `os` on engine `version`.
pub fn generate_device(os: &str, version: &str) -> Value {
  let seed: u32 = rand::random::<u32>().max(1);
  let cores = core_choices(os);
  let major = version.split('.').next().unwrap_or("148");
  json!({
    "engine": ENGINE_NAME,
    "seed": seed,
    "operatingSystem": os,
    "platform": navigator_platform(os),
    "brand": "Chrome",
    "userAgent": user_agent(os, major),
    "hardwareConcurrency": cores[(seed as usize) % cores.len()],
  })
}

fn str_field<'a>(device: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
  device
    .get(key)
    .and_then(Value::as_str)
    .map(str::trim)
    .filter(|s| !s.is_empty())
}

/// The engine switches that present `device`.
pub fn launch_switches(device: &Map<String, Value>, config_os: Option<&str>) -> Vec<String> {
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
  if let Some(cores) = device.get("hardwareConcurrency").and_then(Value::as_u64) {
    args.push(format!("--fingerprint-hardware-concurrency={cores}"));
  }
  if let Some(timezone) = str_field(device, "timezone") {
    args.push(format!("--timezone={timezone}"));
  }
  if let Some(language) = str_field(device, "language") {
    args.push(format!("--lang={language}"));
    let accept = device
      .get("languages")
      .and_then(Value::as_array)
      .map(|list| {
        list
          .iter()
          .filter_map(Value::as_str)
          .collect::<Vec<_>>()
          .join(",")
      })
      .filter(|s| !s.is_empty())
      .unwrap_or_else(|| language.to_string());
    args.push(format!("--accept-lang={accept}"));
  }
  args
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
  fn a_device_without_a_seed_adds_no_switches() {
    let device = json!({ "platform": "MacIntel" });
    assert!(launch_switches(device.as_object().unwrap(), None).is_empty());
  }
}
