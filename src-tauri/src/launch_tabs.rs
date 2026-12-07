//! The first tab a browser opens when it starts.
//!
//! The engine loads the `--load-extension` folders after it has opened its
//! first tab, so that tab misses an extension's new tab page. For a few
//! seconds after a launch this asks each new tab still on the browser's own
//! new tab page where it really is, and opens it again once the override has
//! loaded.
//!
//! Nothing here closes a page. Extensions no longer open their welcome page
//! on every start: a staged extension the profile had before hears a browser
//! update instead of a new install (see `extension_manager::RELAUNCH_SHIM`).
//! Closing whatever opened in the first seconds also closed the tabs other
//! programs opened over CDP.
//!
//! A window reopened while the browser runs needs none of this: the launch
//! keeps the profile loaded after its last window closes
//! (`DestroyProfileOnBrowserClose` is off), so its extensions are not loaded
//! again.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

/// How long after a launch new tabs are watched.
const WATCH: Duration = Duration::from_secs(12);
const TICK: Duration = Duration::from_millis(500);
/// A new tab opened before the override was loaded is asked where it is this
/// often, and opened again while it still shows the browser's own page, at
/// most this many times. Opening it again only works once the extensions are
/// loaded, a few seconds after the start.
const REOPEN_EVERY: Duration = Duration::from_millis(1200);
const REOPEN_TRIES: u32 = 8;

/// Whether a launch with these extensions needs watching: one of them
/// replaces the new tab page.
pub fn wanted(extension_paths: &[String]) -> bool {
  extension_paths
    .iter()
    .any(|dir| manifest_overrides_new_tab(&Path::new(dir).join("manifest.json")))
}

/// Watch the tabs of the browser on `cdp_port` in the background.
pub fn spawn(profile_id: String, cdp_port: u16) {
  tokio::spawn(async move {
    match watch(cdp_port).await {
      Ok(reopened) if reopened > 0 => {
        log::info!("Startup tab opened again profile={profile_id} reopened={reopened}");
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

async fn watch(cdp_port: u16) -> Result<u32, String> {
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
  // Pages are not held when they open: they load as they would without
  // Tabhouse watching, whoever opened them.
  for (method, params) in [
    (
      "Target.setAutoAttach",
      json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true, "filter": pages }),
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
  // `location.href` questions in flight, by command id.
  let mut asked: HashMap<u64, String> = HashMap::new();
  let mut reopened = 0u32;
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
              tab.reopens += 1;
              tab.reopened_at = Some(tokio::time::Instant::now());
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
              tabs.insert(target, Tab { session, url, ..Tab::default() });
            }
            Some("Target.targetInfoChanged") => {
              if let Some(tab) = tabs.get_mut(&target) {
                tab.url = url;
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
          if needs_override(tab) && due {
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
  Ok(reopened)
}

/// A tab that may still show the browser's own new tab page instead of the
/// override. Any other page, whoever opened it, is left alone.
fn needs_override(tab: &Tab) -> bool {
  is_builtin_new_tab(&tab.url) && !tab.settled && !tab.asking && tab.reopens < REOPEN_TRIES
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

#[cfg(test)]
mod tests {
  use super::*;

  fn tab(url: &str) -> Tab {
    Tab {
      url: url.to_string(),
      ..Tab::default()
    }
  }

  #[test]
  fn only_the_browsers_own_new_tab_is_opened_again() {
    assert!(needs_override(&tab("chrome://new-tab-page-third-party/")));
    assert!(needs_override(&tab("chrome://newtab/")));
    for url in [
      "https://member.bilibili.com/platform/home",
      "https://darkreader.org/help/zh-CN/",
      "about:blank",
      "chrome-extension://abc/newtab.html",
      "",
    ] {
      assert!(!needs_override(&tab(url)), "{url} is left alone");
    }
    let settled = Tab {
      settled: true,
      ..tab("chrome://newtab/")
    };
    assert!(!needs_override(&settled));
    let tried = Tab {
      reopens: REOPEN_TRIES,
      ..tab("chrome://newtab/")
    };
    assert!(!needs_override(&tried));
  }

  #[test]
  fn a_launch_is_watched_only_when_an_extension_replaces_the_new_tab() {
    let root = tempfile::tempdir().unwrap();
    let newtab = root.path().join("newtab");
    let other = root.path().join("other");
    for dir in [&newtab, &other] {
      std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(
      newtab.join("manifest.json"),
      r#"{"chrome_url_overrides":{"newtab":"newtab.html"}}"#,
    )
    .unwrap();
    std::fs::write(other.join("manifest.json"), r#"{"name":"x"}"#).unwrap();
    let path = |dir: &Path| dir.to_string_lossy().to_string();

    assert!(wanted(&[path(&other), path(&newtab)]));
    assert!(!wanted(&[path(&other)]));
    assert!(!wanted(&[]));
  }
}
