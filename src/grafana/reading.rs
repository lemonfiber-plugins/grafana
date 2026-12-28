//! The dashboards Grafana holds, read from what its API answers.

use lemonfiber_ports::service::{Dashboard, Panel};
use serde_json::Value;

/// The identifier of each dashboard a page of Grafana's search lists.
#[must_use]
pub fn identifiers(found: &Value) -> Vec<String> {
    found
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.get("uid").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// The provisioning file the dashboard `answered` was read from, where it was read from one.
#[must_use]
pub fn provisioned_from(answered: &Value) -> Option<&str> {
    let provisioned = answered.pointer("/meta/provisioned")?.as_bool()?;
    let file = answered.pointer("/meta/provisionedExternalId")?.as_str()?;
    provisioned.then_some(file)
}

/// The dashboard `answered`, identified by `uid`: under the name `provisioned` says where
/// lemonfiber provisioned it, and otherwise its title and its identifier, which tell apart
/// two an operator titled alike.
#[must_use]
pub fn dashboard(answered: &Value, provisioned: Option<&str>, uid: &str) -> Dashboard {
    let held = answered.get("dashboard").unwrap_or(&Value::Null);
    let title = text(held, "title");
    Dashboard {
        name: provisioned.map_or_else(|| format!("{title} ({uid})"), str::to_owned),
        title,
        panels: panels(held),
    }
}

/// Every panel within `held`, those folded into a row in its place, one for each query a
/// panel draws, and one with no query for a panel drawing none.
fn panels(held: &Value) -> Vec<Panel> {
    let mut read = Vec::new();
    for panel in held
        .get("panels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if text(panel, "type") == "row" {
            read.extend(panels(panel));
            continue;
        }
        let title = text(panel, "title");
        let mut queries: Vec<String> = panel
            .get("targets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|target| text(target, "expr"))
            .collect();
        if queries.is_empty() {
            queries.push(String::new());
        }
        read.extend(queries.into_iter().map(|query| Panel {
            title: title.clone(),
            query,
        }));
    }
    read
}

/// What `held` says at `field`, or nothing at all.
fn text(held: &Value, field: &str) -> String {
    held.get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests;
