//! The tabs a browser opens by itself when it starts.
//!
//! The engine loads the `--load-extension` folders after it has opened its
//! first tab, and takes each of them for a new install on every start. So the
//! first tab misses an extension's new tab page, and extensions open their
//! welcome page on every start, not once. For a few seconds after a launch
//! this holds every new page before it loads: a page that opened by itself is
//! closed before it shows anything when every extension was already installed
//! before this start, and a new tab that missed the override is opened again.
//!
//! A window reopened while the browser runs needs none of this: the launch
//! keeps the profile loaded after its last window closes
//! (`DestroyProfileOnBrowserClose` is off), so its extensions are not loaded,
//! and installed, again.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

/// How long after a launch new pages are held. Extensions open their welcome
/// page within the first seconds after their service worker starts.
const WATCH: Duration = Duration::from_secs(12);
const TICK: Duration = Duration::from_millis(500);
/// A new tab opened before the override was loaded is asked where it is this
/// often, and opened again while it still shows the browser's own page, at
/// most this many times. Opening it again only works once the extensions are
/// loaded, a few seconds after the start.
const REOPEN_EVERY: Duration = Duration::from_millis(1200);
const REOPEN_TRIES: u32 = 8;

/// `session.restore_on_startup` when the browser opens a new tab page.
const RESTORE_NEW_TAB: i64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
  /// An extension replaces the new tab page.
  pub overrides_new_tab: bool,
  /// Pages that open by themselves are closed.
  pub close_extra: bool,
  /// The host of the URL the launch asked for; its tab is kept.
  pub keep_host: Option<String>,
}

/// Read before the launch, while the profile's preferences still say what
/// it had before this start. `None` when there is nothing to watch.
pub fn plan(user_data_dir: &Path, extension_paths: &[String], url: Option<&str>) -> Option<Plan> {
  if extension_paths.is_empty() {
    return None;
  }
  let overrides_new_tab = extension_paths
    .iter()
    .any(|dir| manifest_overrides_new_tab(&Path::new(dir).join("manifest.json")));
  let preferences = read_json(&user_data_dir.join("Default").join("Preferences"));
  let all_installed_before = extension_paths
    .iter()
    .all(|dir| crate::extension_manager::installed_before(Path::new(dir), user_data_dir));
  let opens_new_tab = preferences
    .as_ref()
    .and_then(|prefs| prefs.pointer("/session/restore_on_startup"))
    .and_then(Value::as_i64)
    .is_none_or(|mode| mode == RESTORE_NEW_TAB);
  let plan = Plan {
    overrides_new_tab,
    close_extra: all_installed_before && opens_new_tab,
    keep_host: url.and_then(host_of),
  };
  (plan.overrides_new_tab || plan.close_extra).then_some(plan)
}

/// Watch the tabs of the browser on `cdp_port` in the background.
pub fn spawn(profile_id: String, cdp_port: u16, plan: Plan) {
  tokio::spawn(async move {
    match watch(cdp_port, &plan).await {
      Ok((reopened, closed)) if reopened + closed > 0 => {
        log::info!("Startup tabs tidied profile={profile_id} reopened={reopened} closed={closed}");
      }
      Ok(_) => {}
      Err(e) => log::warn!("Startup tabs not watched profile={profile_id} err=\"{e}\""),
    }
  });
}

/// One page the browser socket is attached to.
#[derive(Debug, Default)]
struct Tab {
  session: String,
  url: String,
  /// Opened again into the new tab override: tries and the last one.
  reopens: u32,
  reopened_at: Option<tokio::time::Instant>,
  /// Its page was asked where it really is (the target URL of every new tab
  /// reads `chrome://newtab/`, override or not).
  asking: bool,
  /// It shows the override, or is no new tab any more.
  settled: bool,
}

/// A CDP command on the browser socket, or on a page's session.
fn command(
  next_id: &mut u64,
  method: &str,
  params: Value,
  session: Option<&str>,
) -> (u64, Message) {
  *next_id += 1;
  let mut message = json!({ "id": *next_id, "method": method, "params": params });
  if let Some(session) = session {
    message["sessionId"] = json!(session);
  }
  (*next_id, Message::Text(message.to_string().into()))
}

async fn watch(cdp_port: u16, plan: &Plan) -> Result<(u32, u32), String> {
  let version: Value = reqwest::Client::builder()
    .no_proxy()
    .timeout(Duration::from_secs(3))
    .build()
    .map_err(|e| e.to_string())?
    .get(format!("http://127.0.0.1:{cdp_port}/json/version"))
    .send()
    .await
    .map_err(|e| e.to_string())?
    .json()
    .await
    .map_err(|e| e.to_string())?;
  let ws_url = version
    .get("webSocketDebuggerUrl")
    .and_then(Value::as_str)
    .ok_or("no browser socket")?;
  let (mut socket, _) = tokio_tungstenite::connect_async(ws_url)
    .await
    .map_err(|e| e.to_string())?;

  let mut next_id = 0u64;
  let pages = json!([{ "type": "page" }]);
  for (method, params) in [
    (
      "Target.setAutoAttach",
      json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": pages }),
    ),
    (
      "Target.setDiscoverTargets",
      json!({ "discover": true, "filter": pages }),
    ),
  ] {
    let (_, message) = command(&mut next_id, method, params, None);
    socket.send(message).await.map_err(|e| e.to_string())?;
  }

  let deadline = tokio::time::Instant::now() + WATCH;
  let mut tabs: HashMap<String, Tab> = HashMap::new();
  // Pages decided as the person's: never closed, whatever they load later.
  let mut kept: HashSet<String> = HashSet::new();
  // `location.href` questions in flight, by command id.
  let mut asked: HashMap<u64, String> = HashMap::new();
  let (mut reopened, mut closed) = (0u32, 0u32);
  let mut tick = tokio::time::interval(TICK);
  while tokio::time::Instant::now() < deadline {
    let mut out = Vec::new();
    tokio::select! {
      message = tokio::time::timeout_at(deadline, socket.next()) => {
        let Ok(message) = message else { break };
        let Some(Ok(Message::Text(text))) = message else {
          if message.is_none() { break; }
          continue;
        };
        let Ok(event) = serde_json::from_str::<Value>(&text) else { continue };
        if let Some(target) = event["id"].as_u64().and_then(|id| asked.remove(&id)) {
          let href = event.pointer("/result/result/value").and_then(Value::as_str).unwrap_or_default();
          if let Some(tab) = tabs.get_mut(&target) {
            tab.asking = false;
            if href.starts_with("chrome://new-tab-page") {
              let now = tokio::time::Instant::now();
              tab.reopens += 1;
              tab.reopened_at = Some(now);
              out.push(command(&mut next_id, "Page.navigate", json!({ "url": "chrome://newtab/" }), Some(&tab.session)).1);
              reopened += 1;
            } else {
              tab.settled = true;
            }
          }
        } else {
        let params = &event["params"];
        let info = &params["targetInfo"];
        let target = info["targetId"].as_str().unwrap_or_default().to_string();
        let url = info["url"].as_str().unwrap_or_default().to_string();
        match event["method"].as_str() {
          Some("Target.attachedToTarget") => {
            let session = params["sessionId"].as_str().unwrap_or_default().to_string();
            // A page another page opened (a link, a popup) is the person's.
            let opened_by_page = info["openerId"].as_str().is_some_and(|id| !id.is_empty());
            let action = if opened_by_page { Action::Keep } else { classify(&url, plan, false) };
            if action == Action::Close {
              out.push(command(&mut next_id, "Target.closeTarget", json!({ "targetId": target }), None).1);
              closed += 1;
            } else {
              if params["waitingForDebugger"].as_bool() == Some(true) {
                out.push(command(&mut next_id, "Runtime.runIfWaitingForDebugger", json!({}), Some(&session)).1);
              }
              if matches!(action, Action::Keep | Action::Reopen) {
                kept.insert(target.clone());
              }
              tabs.insert(target, Tab { session, url, ..Tab::default() });
            }
          }
          Some("Target.targetInfoChanged") => {
            if let Some(tab) = tabs.get_mut(&target) {
              tab.url = url.clone();
              match classify(&url, plan, kept.contains(&target)) {
                Action::Close => {
                  out.push(command(&mut next_id, "Target.closeTarget", json!({ "targetId": target }), None).1);
                  tabs.remove(&target);
                  closed += 1;
                }
                Action::Keep | Action::Reopen => {
                  kept.insert(target);
                }
                Action::Ignore => {}
              }
            }
          }
          Some("Target.detachedFromTarget") | Some("Target.targetDestroyed") => {
            if let Some(id) = params["targetId"].as_str() {
              tabs.remove(id);
            }
          }
          _ => {}
        }
        }
      }
      _ = tick.tick() => {
        let now = tokio::time::Instant::now();
        for (target, tab) in tabs.iter_mut() {
          let due = tab.reopened_at.is_none_or(|at| now.duration_since(at) >= REOPEN_EVERY);
          let candidate = plan.overrides_new_tab
            && is_builtin_new_tab(&tab.url)
            && !tab.settled
            && !tab.asking
            && tab.reopens < REOPEN_TRIES;
          if candidate && due {
            tab.asking = true;
            let (id, message) = command(
              &mut next_id,
              "Runtime.evaluate",
              json!({ "expression": "location.href", "returnByValue": true }),
              Some(&tab.session),
            );
            asked.insert(id, target.clone());
            out.push(message);
          }
        }
      }
    }
    for message in out {
      socket.send(message).await.map_err(|e| e.to_string())?;
    }
  }
  let (_, message) = command(
    &mut next_id,
    "Target.setAutoAttach",
    json!({ "autoAttach": false, "waitForDebuggerOnStart": false }),
    None,
  );
  let _ = socket.send(message).await;
  let _ = socket.close(None).await;
  Ok((reopened, closed))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
  /// A new tab that opened before the override was loaded.
  Reopen,
  /// A page that opened by itself.
  Close,
  /// The person's own tab.
  Keep,
  /// Nothing to decide yet.
  Ignore,
}

fn classify(url: &str, plan: &Plan, kept: bool) -> Action {
  if is_builtin_new_tab(url) {
    return if plan.overrides_new_tab {
      Action::Reopen
    } else {
      Action::Keep
    };
  }
  if kept || url.is_empty() || url == "about:blank" {
    return Action::Ignore;
  }
  if url.starts_with("chrome://") || url.starts_with("chrome-extension://") {
    return Action::Keep;
  }
  if !plan.close_extra {
    return Action::Keep;
  }
  let requested = plan
    .keep_host
    .as_deref()
    .is_some_and(|host| host_of(url).as_deref() == Some(host));
  if requested {
    Action::Keep
  } else {
    Action::Close
  }
}

fn is_builtin_new_tab(url: &str) -> bool {
  url.starts_with("chrome://newtab") || url.starts_with("chrome://new-tab-page")
}

fn read_json(path: &Path) -> Option<Value> {
  serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn manifest_overrides_new_tab(manifest: &Path) -> bool {
  read_json(manifest)
    .and_then(|manifest| {
      manifest
        .pointer("/chrome_url_overrides/newtab")
        .and_then(Value::as_str)
        .map(|page| !page.is_empty())
    })
    .unwrap_or(false)
}

fn host_of(url: &str) -> Option<String> {
  url::Url::parse(url)
    .ok()?
    .host_str()
    .map(|host| host.trim_start_matches("www.").to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn plan(overrides_new_tab: bool, close_extra: bool, keep_host: Option<&str>) -> Plan {
    Plan {
      overrides_new_tab,
      close_extra,
      keep_host: keep_host.map(str::to_string),
    }
  }

  #[test]
  fn the_first_new_tab_opens_the_override() {
    let with = plan(true, false, None);
    let without = plan(false, true, None);
    let first = "chrome://new-tab-page-third-party/";
    assert_eq!(classify(first, &with, false), Action::Reopen);
    assert_eq!(classify(first, &without, false), Action::Keep);
  }

  #[test]
  fn welcome_pages_close_only_on_a_relaunch() {
    let welcome = "https://darkreader.org/help/zh-CN/";
    assert_eq!(
      classify(welcome, &plan(false, true, None), false),
      Action::Close
    );
    assert_eq!(
      classify(welcome, &plan(false, false, None), false),
      Action::Keep
    );
  }

  #[test]
  fn the_persons_own_tabs_stay() {
    let relaunch = plan(true, true, Some("member.bilibili.com"));
    let requested = "https://member.bilibili.com/platform/home";
    assert_eq!(classify(requested, &relaunch, false), Action::Keep);
    let typed = "https://example.com/";
    assert_eq!(classify(typed, &relaunch, true), Action::Ignore);
    let own_new_tab = "chrome-extension://abc/newtab.html";
    assert_eq!(classify(own_new_tab, &relaunch, false), Action::Keep);
    assert_eq!(classify("about:blank", &relaunch, false), Action::Ignore);
  }

  #[test]
  fn the_plan_reads_what_the_profile_had_before() {
    let root = tempfile::tempdir().unwrap();
    let ext = root.path().join("ext");
    std::fs::create_dir_all(&ext).unwrap();
    std::fs::write(
      ext.join("manifest.json"),
      r#"{"chrome_url_overrides":{"newtab":"newtab.html"}}"#,
    )
    .unwrap();
    let data = root.path().join("profile");
    std::fs::create_dir_all(data.join("Default")).unwrap();
    let paths = vec![ext.to_string_lossy().to_string()];

    let first = super::plan(&data, &paths, None).unwrap();
    assert!(first.overrides_new_tab);
    assert!(!first.close_extra);

    let secure = serde_json::json!({
      "extensions": { "settings": { "abc": { "path": ext.to_string_lossy() } } }
    });
    std::fs::write(
      data.join("Default").join("Secure Preferences"),
      secure.to_string(),
    )
    .unwrap();
    assert!(super::plan(&data, &paths, None).unwrap().close_extra);

    let restore = serde_json::json!({ "session": { "restore_on_startup": 1 } });
    std::fs::write(
      data.join("Default").join("Preferences"),
      restore.to_string(),
    )
    .unwrap();
    assert!(!super::plan(&data, &paths, None).unwrap().close_extra);

    assert_eq!(super::plan(&data, &[], None), None);
  }
}
