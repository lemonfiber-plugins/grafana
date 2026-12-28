//! What Grafana is provisioned with: a dashboard as the file Grafana draws it from, and the
//! datasource every panel reads, as the file Grafana reads it from.

use lemonfiber_ports::service::{Dashboard, Datasource};
use serde_json::{json, Value};

use lemonfiber_pinned::certificate;

/// What the datasource is named, and identified by.
const SOURCE: &str = "lemonfiber";

/// The datasource's kind, which speaks Prometheus' HTTP API.
const KIND: &str = "prometheus";

/// How often the core scrapes, below which a panel asks for no finer step.
const SCRAPED_EVERY: &str = "30s";

/// The version of Grafana's dashboard schema a dashboard is written in.
const SCHEMA: u32 = 41;

/// How many columns Grafana's grid has.
const COLUMNS: usize = 24;

/// How many of them a panel takes.
const WIDTH: usize = 12;

/// How many rows a panel takes.
const HEIGHT: usize = 8;

/// The legend Grafana names a line in by its label's value where one label tells it apart.
const ONLY_WHAT_DIFFERS: &str = "__auto";

/// What the list beside a panel says of each line: its last value.
const LAST: &str = "lastNotNull";

/// The column of that list Grafana heads [`LAST`] with, which orders it.
const LAST_COLUMN: &str = "Last *";

/// The longest identifier Grafana takes for a dashboard.
const LONGEST: usize = 40;

/// Where a datasource's file holds the certificate it trusts.
const CERTIFICATE: &str = "/datasources/0/secureJsonData/tlsCACert";

/// What Grafana identifies the dashboard `name` by: its name where Grafana takes it, and
/// otherwise the start of its SHA-256.
#[must_use]
pub fn identifier(name: &str) -> String {
    let taken = !name.is_empty()
        && name.len() <= LONGEST
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if taken {
        name.to_owned()
    } else {
        lemonfiber_pinned::sha256(name.as_bytes())
            .chars()
            .take(LONGEST)
            .collect()
    }
}

/// `dashboard` as Grafana draws it: a panel a query, two abreast, each reading the
/// datasource lemonfiber provisions, its lines listed beside it from the lowest last value up.
#[must_use]
pub fn drawn(dashboard: &Dashboard) -> Vec<u8> {
    let source = json!({ "type": KIND, "uid": SOURCE });
    let abreast = COLUMNS / WIDTH;
    let panels: Vec<Value> = dashboard
        .panels
        .iter()
        .enumerate()
        .map(|(at, panel)| {
            json!({
                "id": at + 1,
                "type": "timeseries",
                "title": panel.title,
                "datasource": source,
                "gridPos": {
                    "x": at % abreast * WIDTH,
                    "y": at / abreast * HEIGHT,
                    "w": WIDTH,
                    "h": HEIGHT,
                },
                "targets": [{
                    "refId": "A",
                    "datasource": source,
                    "expr": panel.query,
                    "legendFormat": ONLY_WHAT_DIFFERS,
                    "range": true,
                }],
                "options": {
                    "legend": {
                        "showLegend": true,
                        "displayMode": "table",
                        "placement": "right",
                        "calcs": [LAST],
                        "sortBy": LAST_COLUMN,
                        "sortDesc": false,
                    },
                    "tooltip": { "mode": "multi", "sort": "asc" },
                },
            })
        })
        .collect();
    let dashboard = json!({
        "uid": identifier(&dashboard.name),
        "title": dashboard.title,
        "schemaVersion": SCHEMA,
        "editable": false,
        "refresh": SCRAPED_EVERY,
        "time": { "from": "now-24h", "to": "now" },
        "panels": panels,
    });
    serde_json::to_vec_pretty(&dashboard).unwrap_or_default()
}

/// `source` as the file Grafana reads it from, trusting `presented` alone, a certificate as
/// DER, under the name it is made out to; nothing where it is made out to none. JSON is
/// YAML, and every `$` is doubled, since Grafana reads one as a variable's.
#[must_use]
pub fn datasource(source: &Datasource, presented: &[u8]) -> Option<Vec<u8>> {
    let checked_as = certificate::made_out_to(presented)?;
    let file = json!({
        "apiVersion": 1,
        "prune": true,
        "datasources": [{
            "name": SOURCE,
            "uid": SOURCE,
            "type": KIND,
            "access": "proxy",
            "url": literal(&source.address),
            "isDefault": true,
            "editable": false,
            "jsonData": {
                "httpMethod": "GET",
                "timeInterval": SCRAPED_EVERY,
                "tlsAuthWithCACert": true,
                "serverName": literal(&checked_as),
                "httpHeaderName1": "Authorization",
            },
            "secureJsonData": {
                "tlsCACert": certificate::pem(presented),
                "httpHeaderValue1": literal(&format!("Bearer {}", source.key)),
            },
        }],
    });
    serde_json::to_vec_pretty(&file).ok()
}

/// The certificate the datasource's file `written` trusts, as DER; nothing where it holds
/// none.
#[must_use]
pub fn certificate_in(written: &[u8]) -> Option<Vec<u8>> {
    let file: Value = serde_json::from_slice(written).ok()?;
    certificate::der(file.pointer(CERTIFICATE)?.as_str()?)
}

/// `text` as Grafana's provisioning reads it unchanged.
fn literal(text: &str) -> String {
    text.replace('$', "$$")
}

#[cfg(test)]
mod tests;
