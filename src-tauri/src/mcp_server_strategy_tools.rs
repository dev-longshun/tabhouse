//! Tools for strategies: the person's Markdown notes on how a kind of project
//! is set up and checked. See [`crate::strategy`].

use super::{McpError, McpServer, McpTool};
use serde_json::{json, Value};

pub(super) const TOOL_NAMES: &[&str] = &[
  "list_strategies",
  "get_strategy",
  "create_strategy",
  "update_strategy",
  "list_strategy_history",
  "get_strategy_version",
  "restore_strategy_version",
  "set_profile_strategy",
];

pub(super) fn tools() -> Vec<McpTool> {
  let tool = |name: &str, description: &str, input_schema: Value| McpTool {
    name: name.to_string(),
    description: description.to_string(),
    input_schema,
  };
  let strategy_id =
    json!({ "type": "string", "description": "The id of the strategy, from list_strategies" });
  let saved_at =
    json!({ "type": "integer", "description": "The version, from list_strategy_history" });
  vec![
    tool(
      "list_strategies",
      "List the person's strategies: Markdown notes, one per kind of project, saying what result a profile must reach and how to check it (which site, what to read there, what passes). Each entry has id, title, updated_at and the profiles that follow it (id and name).",
      json!({ "type": "object", "properties": {} }),
    ),
    tool(
      "get_strategy",
      "Read one strategy's full Markdown, by strategy_id, or the one a profile follows, by profile_id. Before setting up or checking a profile, read its strategy: propose the settings it implies, wait for the person to agree, and check on the sites it names by opening them in that profile's own browser and reading their result.",
      json!({
        "type": "object",
        "properties": {
          "strategy_id": strategy_id,
          "profile_id": { "type": "string", "description": "The UUID of a profile; reads the strategy it follows" }
        }
      }),
    ),
    tool(
      "create_strategy",
      "Add a strategy. Write it in the person's language as Markdown starting with a '# Title' line, then the results required and a table of checks (what, site, what passes). Only after the person agreed to its text.",
      json!({
        "type": "object",
        "properties": {
          "content": { "type": "string", "description": "The whole Markdown text" }
        },
        "required": ["content"]
      }),
    ),
    tool(
      "update_strategy",
      "Replace a strategy's text with a new whole text. Only after the person agreed to the change. The replaced text is kept in its history. Pass base_updated_at (the updated_at you read) so a change the person made meanwhile is not overwritten: the save is then refused with STRATEGY_CHANGED and you read it again.",
      json!({
        "type": "object",
        "properties": {
          "strategy_id": strategy_id,
          "content": { "type": "string", "description": "The whole new Markdown text" },
          "base_updated_at": { "type": "integer", "description": "updated_at of the version you edited" }
        },
        "required": ["strategy_id", "content"]
      }),
    ),
    tool(
      "list_strategy_history",
      "List a strategy's earlier versions, newest first: saved_at (when it was replaced) and its title.",
      json!({ "type": "object", "properties": { "strategy_id": strategy_id }, "required": ["strategy_id"] }),
    ),
    tool(
      "get_strategy_version",
      "Read the Markdown of one earlier version of a strategy.",
      json!({
        "type": "object",
        "properties": { "strategy_id": strategy_id, "saved_at": saved_at },
        "required": ["strategy_id", "saved_at"]
      }),
    ),
    tool(
      "restore_strategy_version",
      "Bring an earlier version of a strategy back. The current text goes into history first. Only when the person asked for it.",
      json!({
        "type": "object",
        "properties": { "strategy_id": strategy_id, "saved_at": saved_at },
        "required": ["strategy_id", "saved_at"]
      }),
    ),
    tool(
      "set_profile_strategy",
      "Make a profile follow a strategy, or none (strategy_id null). Only after the person agreed.",
      json!({
        "type": "object",
        "properties": {
          "profile_id": { "type": "string", "description": "The UUID of the profile" },
          "strategy_id": { "type": ["string", "null"], "description": "The strategy, or null for none" }
        },
        "required": ["profile_id", "strategy_id"]
      }),
    ),
  ]
}

fn failed(err: String) -> McpError {
  let data = serde_json::from_str::<Value>(&err)
    .ok()
    .filter(|value| value.get("code").is_some());
  McpError {
    code: -32000,
    message: err,
    data,
  }
}

fn invalid(message: &str) -> McpError {
  McpError {
    code: -32602,
    message: message.to_string(),
    data: None,
  }
}

fn require_u64(arguments: &Value, key: &str) -> Result<u64, McpError> {
  arguments
    .get(key)
    .and_then(Value::as_u64)
    .ok_or_else(|| invalid(&format!("{key} must be a whole number")))
}

/// Profile id → name, for the answers that name the profiles of a strategy.
fn profile_names() -> std::collections::HashMap<String, String> {
  crate::profile::ProfileManager::instance()
    .list_profiles()
    .map(|profiles| {
      profiles
        .into_iter()
        .map(|p| (p.id.to_string(), p.name))
        .collect()
    })
    .unwrap_or_default()
}

fn named_profiles(ids: &[String], names: &std::collections::HashMap<String, String>) -> Value {
  Value::Array(
    ids
      .iter()
      .filter_map(|id| names.get(id).map(|name| json!({ "id": id, "name": name })))
      .collect(),
  )
}

impl McpServer {
  /// Runs one of [`tools`], or `None` for any other name.
  pub(super) fn dispatch_strategy_tool(
    &self,
    name: &str,
    arguments: &Value,
  ) -> Option<Result<Value, McpError>> {
    if !TOOL_NAMES.contains(&name) {
      return None;
    }
    Some((|| match name {
      "list_strategies" => {
        let names = profile_names();
        let list: Vec<Value> = crate::strategy::list()
          .into_iter()
          .map(|s| {
            json!({
              "id": s.id,
              "title": s.title,
              "updated_at": s.updated_at,
              "profiles": named_profiles(&s.profile_ids, &names),
            })
          })
          .collect();
        Self::json_content(&json!({ "strategies": list }))
      }
      "get_strategy" => {
        let id = match (
          arguments.get("strategy_id").and_then(Value::as_str),
          arguments.get("profile_id").and_then(Value::as_str),
        ) {
          (Some(id), _) => id.to_string(),
          (None, Some(profile)) => crate::strategy::of_profile(profile).ok_or_else(|| {
            failed(crate::backend_error_with_detail(
              "STRATEGY_NOT_FOUND",
              "this profile follows no strategy",
            ))
          })?,
          (None, None) => return Err(invalid("strategy_id or profile_id is required")),
        };
        let strategy = crate::strategy::get(&id).map_err(failed)?;
        let profile_ids: Vec<String> = crate::strategy::list()
          .into_iter()
          .find(|s| s.id == id)
          .map(|s| s.profile_ids)
          .unwrap_or_default();
        Self::json_content(&json!({
          "id": strategy.id,
          "title": strategy.title,
          "updated_at": strategy.updated_at,
          "content": strategy.content,
          "profiles": named_profiles(&profile_ids, &profile_names()),
        }))
      }
      "create_strategy" => {
        let strategy =
          crate::strategy::create(Self::require_str(arguments, "content")?).map_err(failed)?;
        Self::json_content(&strategy)
      }
      "update_strategy" => {
        let base = arguments.get("base_updated_at").and_then(Value::as_u64);
        let strategy = crate::strategy::update(
          Self::require_str(arguments, "strategy_id")?,
          Self::require_str(arguments, "content")?,
          base,
        )
        .map_err(failed)?;
        Self::json_content(&strategy)
      }
      "list_strategy_history" => {
        let versions =
          crate::strategy::history(Self::require_str(arguments, "strategy_id")?).map_err(failed)?;
        Self::json_content(&json!({ "versions": versions }))
      }
      "get_strategy_version" => {
        let content = crate::strategy::version(
          Self::require_str(arguments, "strategy_id")?,
          require_u64(arguments, "saved_at")?,
        )
        .map_err(failed)?;
        Self::json_content(&json!({ "content": content }))
      }
      "restore_strategy_version" => {
        let strategy = crate::strategy::restore(
          Self::require_str(arguments, "strategy_id")?,
          require_u64(arguments, "saved_at")?,
        )
        .map_err(failed)?;
        Self::json_content(&strategy)
      }
      "set_profile_strategy" => {
        let profile_id = Self::require_str(arguments, "profile_id")?;
        let strategy_id = match arguments.get("strategy_id") {
          None | Some(Value::Null) => None,
          Some(Value::String(id)) => Some(id.as_str()),
          Some(_) => return Err(invalid("strategy_id must be a string or null")),
        };
        if !profile_names().contains_key(profile_id) {
          return Err(failed(crate::backend_error("PROFILE_NOT_FOUND")));
        }
        crate::strategy::assign(profile_id, strategy_id).map_err(failed)?;
        Self::json_content(&json!({ "profile_id": profile_id, "strategy_id": strategy_id }))
      }
      _ => unreachable!("checked against TOOL_NAMES"),
    })())
  }
}
