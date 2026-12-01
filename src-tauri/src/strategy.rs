//! Strategies: the person's own notes on how a kind of project should be set
//! up and checked ("overseas AI accounts: US residential IP, WebRTC must not
//! show the real address, check on ping0.cc and browserleaks").
//!
//! A strategy is a Markdown file the person writes together with an agent.
//! Tabhouse never interprets it: an agent reads it, proposes the settings it
//! implies, and checks the result on the sites it names. Tabhouse only keeps
//! the files, a history of every saved version, and which profile follows
//! which strategy.
//!
//! Layout under the data directory:
//!
//! ```text
//! strategies/<id>.md               current text
//! strategies/history/<id>/<ms>.md  every earlier version, newest kept
//! strategies/assignments.json      { "<profile id>": "<strategy id>" }
//! ```

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Earlier versions kept per strategy. A version is a few kilobytes, and an
/// agent that rewrites a strategy badly should never push the good one out.
const HISTORY_KEEP: usize = 100;

/// A strategy longer than this is not a note any more.
pub const MAX_CONTENT_BYTES: usize = 256 * 1024;

pub const CHANGED_EVENT: &str = "strategies-changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Strategy {
  pub id: String,
  pub title: String,
  pub content: String,
  /// Milliseconds since the epoch. A save names the version it edited, so a
  /// save over someone else's newer edit is refused instead of losing it.
  pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StrategySummary {
  pub id: String,
  pub title: String,
  pub updated_at: u64,
  pub profile_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StrategyVersion {
  /// The moment this version was replaced, which is also its name.
  pub saved_at: u64,
  pub title: String,
}

fn root() -> PathBuf {
  crate::app_dirs::data_dir().join("strategies")
}

fn current_path(id: &str) -> PathBuf {
  root().join(format!("{id}.md"))
}

fn history_dir(id: &str) -> PathBuf {
  root().join("history").join(id)
}

fn assignments_path() -> PathBuf {
  root().join("assignments.json")
}

fn now_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0)
}

/// Ids are UUIDs this module made. Anything else never reaches a path.
fn check_id(id: &str) -> Result<(), String> {
  uuid::Uuid::parse_str(id)
    .map(|_| ())
    .map_err(|_| crate::backend_error("STRATEGY_NOT_FOUND"))
}

/// The first `# ` heading, or the first non-empty line, as the title.
pub fn title_of(content: &str) -> String {
  let lines = content.lines().map(str::trim).filter(|l| !l.is_empty());
  let mut first = None;
  for line in lines {
    if let Some(heading) = line.strip_prefix("# ") {
      return heading.trim().to_string();
    }
    first.get_or_insert(line);
  }
  first
    .map(|line| line.trim_start_matches('#').trim().to_string())
    .filter(|line| !line.is_empty())
    .unwrap_or_default()
}

fn modified_ms(path: &Path) -> u64 {
  std::fs::metadata(path)
    .and_then(|m| m.modified())
    .ok()
    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
  let failed = |e: std::io::Error| crate::backend_error_with_detail("STRATEGY_SAVE_FAILED", e);
  let parent = path
    .parent()
    .ok_or_else(|| crate::backend_error("STRATEGY_SAVE_FAILED"))?;
  std::fs::create_dir_all(parent).map_err(failed)?;
  let tmp = parent.join(format!(
    ".{}.tmp",
    path
      .file_name()
      .and_then(|n| n.to_str())
      .unwrap_or("strategy")
  ));
  std::fs::write(&tmp, bytes).map_err(failed)?;
  std::fs::rename(&tmp, path).map_err(failed)
}

fn check_content(content: &str) -> Result<(), String> {
  if content.trim().is_empty() {
    return Err(crate::backend_error("STRATEGY_EMPTY"));
  }
  if content.len() > MAX_CONTENT_BYTES {
    return Err(crate::backend_error("STRATEGY_TOO_LONG"));
  }
  Ok(())
}

fn notify() {
  let _ = crate::events::emit_empty(CHANGED_EVENT);
}

fn read_assignments() -> BTreeMap<String, String> {
  std::fs::read(assignments_path())
    .ok()
    .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    .unwrap_or_default()
}

fn write_assignments(map: &BTreeMap<String, String>) -> Result<(), String> {
  let bytes = serde_json::to_vec_pretty(map)
    .map_err(|e| crate::backend_error_with_detail("STRATEGY_SAVE_FAILED", e))?;
  write_atomic(&assignments_path(), &bytes)
}

pub fn get(id: &str) -> Result<Strategy, String> {
  check_id(id)?;
  let path = current_path(id);
  let content =
    std::fs::read_to_string(&path).map_err(|_| crate::backend_error("STRATEGY_NOT_FOUND"))?;
  Ok(Strategy {
    id: id.to_string(),
    title: title_of(&content),
    updated_at: modified_ms(&path),
    content,
  })
}

pub fn list() -> Vec<StrategySummary> {
  let assignments = read_assignments();
  let Ok(entries) = std::fs::read_dir(root()) else {
    return Vec::new();
  };
  let mut out: Vec<StrategySummary> = entries
    .flatten()
    .filter_map(|entry| {
      let name = entry.file_name().to_str()?.to_string();
      let id = name.strip_suffix(".md")?;
      let strategy = get(id).ok()?;
      let profile_ids = assignments
        .iter()
        .filter(|(_, s)| *s == id)
        .map(|(p, _)| p.clone())
        .collect();
      Some(StrategySummary {
        id: strategy.id,
        title: strategy.title,
        updated_at: strategy.updated_at,
        profile_ids,
      })
    })
    .collect();
  out.sort_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
  out
}

pub fn create(content: &str) -> Result<Strategy, String> {
  check_content(content)?;
  let id = uuid::Uuid::new_v4().to_string();
  write_atomic(&current_path(&id), content.as_bytes())?;
  log::info!("Strategy created id={id}");
  notify();
  get(&id)
}

/// Keep the text that is about to be replaced.
fn snapshot(id: &str) -> Result<(), String> {
  let Ok(previous) = std::fs::read(current_path(id)) else {
    return Ok(());
  };
  let dir = history_dir(id);
  let mut stamp = now_ms();
  while dir.join(format!("{stamp}.md")).exists() {
    stamp += 1;
  }
  write_atomic(&dir.join(format!("{stamp}.md")), &previous)?;
  let mut versions = history_stamps(id);
  versions.sort_unstable();
  while versions.len() > HISTORY_KEEP {
    let oldest = versions.remove(0);
    let _ = std::fs::remove_file(dir.join(format!("{oldest}.md")));
  }
  Ok(())
}

fn history_stamps(id: &str) -> Vec<u64> {
  std::fs::read_dir(history_dir(id))
    .map(|entries| {
      entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".md")?.parse().ok())
        .collect()
    })
    .unwrap_or_default()
}

/// Replace a strategy's text. `base` is the `updated_at` the editor started
/// from; when the file changed since, the save is refused with
/// STRATEGY_CHANGED so neither the person's edit nor the agent's is lost.
pub fn update(id: &str, content: &str, base: Option<u64>) -> Result<Strategy, String> {
  check_content(content)?;
  let current = get(id)?;
  if let Some(base) = base {
    if base != current.updated_at {
      return Err(crate::backend_error("STRATEGY_CHANGED"));
    }
  }
  if current.content == content {
    return Ok(current);
  }
  snapshot(id)?;
  write_atomic(&current_path(id), content.as_bytes())?;
  log::info!("Strategy saved id={id}");
  notify();
  get(id)
}

/// Move a strategy into its own history and forget its profiles. Its history
/// stays on disk, so nothing the person wrote is destroyed.
pub fn delete(id: &str) -> Result<(), String> {
  get(id)?;
  snapshot(id)?;
  std::fs::remove_file(current_path(id))
    .map_err(|e| crate::backend_error_with_detail("STRATEGY_SAVE_FAILED", e))?;
  let mut assignments = read_assignments();
  assignments.retain(|_, s| s != id);
  write_assignments(&assignments)?;
  log::info!("Strategy deleted id={id}");
  notify();
  Ok(())
}

pub fn history(id: &str) -> Result<Vec<StrategyVersion>, String> {
  check_id(id)?;
  let mut stamps = history_stamps(id);
  stamps.sort_unstable_by(|a, b| b.cmp(a));
  Ok(
    stamps
      .into_iter()
      .map(|saved_at| StrategyVersion {
        saved_at,
        title: version(id, saved_at)
          .map(|c| title_of(&c))
          .unwrap_or_default(),
      })
      .collect(),
  )
}

pub fn version(id: &str, saved_at: u64) -> Result<String, String> {
  check_id(id)?;
  std::fs::read_to_string(history_dir(id).join(format!("{saved_at}.md")))
    .map_err(|_| crate::backend_error("STRATEGY_VERSION_NOT_FOUND"))
}

/// Bring an earlier version back. The text it replaces goes into history
/// first, so a restore can itself be undone.
pub fn restore(id: &str, saved_at: u64) -> Result<Strategy, String> {
  let content = version(id, saved_at)?;
  update(id, &content, None)
}

/// The strategy a profile follows, if any.
pub fn of_profile(profile_id: &str) -> Option<String> {
  read_assignments().get(profile_id).cloned()
}

/// Make `profile_id` follow `strategy_id`, or nothing.
pub fn assign(profile_id: &str, strategy_id: Option<&str>) -> Result<(), String> {
  uuid::Uuid::parse_str(profile_id).map_err(|_| crate::backend_error("PROFILE_NOT_FOUND"))?;
  let mut assignments = read_assignments();
  match strategy_id {
    Some(id) => {
      get(id)?;
      assignments.insert(profile_id.to_string(), id.to_string());
    }
    None => {
      assignments.remove(profile_id);
    }
  }
  write_assignments(&assignments)?;
  log::info!(
    "Strategy assignment profile={profile_id} strategy={}",
    strategy_id.unwrap_or("none")
  );
  notify();
  Ok(())
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub async fn list_strategies() -> Result<Vec<StrategySummary>, String> {
  Ok(list())
}

#[tauri::command]
pub async fn get_strategy(id: String) -> Result<Strategy, String> {
  get(&id)
}

#[tauri::command]
pub async fn create_strategy(content: String) -> Result<Strategy, String> {
  create(&content)
}

#[tauri::command]
pub async fn update_strategy(
  id: String,
  content: String,
  base_updated_at: Option<u64>,
) -> Result<Strategy, String> {
  update(&id, &content, base_updated_at)
}

#[tauri::command]
pub async fn delete_strategy(id: String) -> Result<(), String> {
  delete(&id)
}

#[tauri::command]
pub async fn list_strategy_history(id: String) -> Result<Vec<StrategyVersion>, String> {
  history(&id)
}

#[tauri::command]
pub async fn get_strategy_version(id: String, saved_at: u64) -> Result<String, String> {
  version(&id, saved_at)
}

#[tauri::command]
pub async fn restore_strategy_version(id: String, saved_at: u64) -> Result<Strategy, String> {
  restore(&id, saved_at)
}

#[tauri::command]
pub async fn set_profile_strategy(
  profile_id: String,
  strategy_id: Option<String>,
) -> Result<(), String> {
  assign(&profile_id, strategy_id.as_deref())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn with_data_dir() -> (tempfile::TempDir, crate::app_dirs::TestDirGuard) {
    let dir = tempfile::tempdir().unwrap();
    let guard = crate::app_dirs::set_test_data_dir(dir.path().to_path_buf());
    (dir, guard)
  }

  #[test]
  fn the_title_is_the_first_heading() {
    assert_eq!(title_of("\n# 海外 AI 账号\n适用：ChatGPT"), "海外 AI 账号");
    assert_eq!(title_of("适用：ChatGPT\n# 后面的标题"), "后面的标题");
    assert_eq!(title_of("## 小标题\n正文"), "小标题");
    assert_eq!(title_of("  \n"), "");
  }

  #[test]
  fn every_save_keeps_the_text_it_replaced() {
    let (_dir, _guard) = with_data_dir();
    let first = create("# 海外 AI\n- 美国 IP").unwrap();
    assert_eq!(list().len(), 1);

    std::thread::sleep(std::time::Duration::from_millis(5));
    let second = update(
      &first.id,
      "# 海外 AI\n- 美国住宅 IP",
      Some(first.updated_at),
    )
    .unwrap();
    assert_eq!(second.content, "# 海外 AI\n- 美国住宅 IP");

    let versions = history(&first.id).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(
      version(&first.id, versions[0].saved_at).unwrap(),
      "# 海外 AI\n- 美国 IP"
    );

    let restored = restore(&first.id, versions[0].saved_at).unwrap();
    assert_eq!(restored.content, "# 海外 AI\n- 美国 IP");
    assert_eq!(history(&first.id).unwrap().len(), 2);
  }

  #[test]
  fn a_save_over_a_newer_edit_is_refused() {
    let (_dir, _guard) = with_data_dir();
    let first = create("# A\n1").unwrap();
    let stale = first.updated_at.wrapping_sub(1);
    let refused = update(&first.id, "# A\n2", Some(stale)).unwrap_err();
    assert!(refused.contains("STRATEGY_CHANGED"));
    assert_eq!(get(&first.id).unwrap().content, "# A\n1");
  }

  #[test]
  fn profiles_follow_a_strategy_until_it_is_deleted() {
    let (_dir, _guard) = with_data_dir();
    let strategy = create("# 国内创作者号").unwrap();
    let profile = uuid::Uuid::new_v4().to_string();
    assign(&profile, Some(&strategy.id)).unwrap();
    assert_eq!(of_profile(&profile), Some(strategy.id.clone()));
    assert_eq!(list()[0].profile_ids, vec![profile.clone()]);

    delete(&strategy.id).unwrap();
    assert!(list().is_empty());
    assert_eq!(of_profile(&profile), None);
    assert_eq!(history(&strategy.id).unwrap().len(), 1);
  }

  #[test]
  fn ids_that_are_not_uuids_never_become_paths() {
    let (_dir, _guard) = with_data_dir();
    assert!(get("../settings/api_token").is_err());
    assert!(version("../../x", 1).is_err());
    assert!(assign("not-a-profile", None).is_err());
  }
}
