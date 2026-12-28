use lemonfiber_ports::service::{Dashboard, Datasource, Panel};
use serde_json::{json, Value};

use super::{certificate_in, datasource, drawn, identifier};
use lemonfiber_pinned::certificate::der;

const LOCALHOST: &str = include_str!("../testing/localhost.pem");
const NOBODY: &str = include_str!("../testing/nobody.pem");

fn read(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or_default()
}

#[test]
fn a_dashboard_is_drawn_a_panel_a_query_two_abreast_from_lemonfiber_s_datasource() {
    let panel = |title: &str, query: &str| Panel {
        title: title.to_owned(),
        query: query.to_owned(),
    };
    let file = read(&drawn(&Dashboard {
        name: "unpackerr".to_owned(),
        title: "Unpackerr".to_owned(),
        panels: vec![
            panel("up", "up"),
            panel("a_total", "rate(a_total[5m])"),
            panel("b", "b"),
        ],
    }));

    assert_eq!(file.get("uid"), Some(&json!("unpackerr")));
    assert_eq!(file.get("title"), Some(&json!("Unpackerr")));
    assert_eq!(file.get("editable"), Some(&json!(false)));
    let placed: Vec<Value> = file
        .get("panels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|panel| {
            json!([
                panel.get("id"),
                panel.get("title"),
                panel.pointer("/targets/0/expr"),
                panel.pointer("/datasource/uid"),
                panel.pointer("/gridPos/x"),
                panel.pointer("/gridPos/y"),
            ])
        })
        .collect();
    assert_eq!(
        placed,
        [
            json!([1, "up", "up", "lemonfiber", 0, 0]),
            json!([2, "a_total", "rate(a_total[5m])", "lemonfiber", 12, 0]),
            json!([3, "b", "b", "lemonfiber", 0, 8]),
        ]
    );
}

#[test]
fn a_panel_lists_its_lines_beside_it_by_what_tells_them_apart_the_lowest_last_value_first() {
    let file = read(&drawn(&Dashboard {
        name: "gatus".to_owned(),
        title: "Gatus".to_owned(),
        panels: vec![Panel {
            title: "Results".to_owned(),
            query: "max by (name) (gatus_results_endpoint_success)".to_owned(),
        }],
    }));

    let panel = |at: &str| file.pointer(&format!("/panels/0/{at}")).cloned();
    assert_eq!(panel("targets/0/legendFormat"), Some(json!("__auto")));
    assert_eq!(panel("options/legend/displayMode"), Some(json!("table")));
    assert_eq!(panel("options/legend/calcs"), Some(json!(["lastNotNull"])));
    assert_eq!(panel("options/legend/sortBy"), Some(json!("Last *")));
    assert_eq!(panel("options/legend/sortDesc"), Some(json!(false)));
}

#[test]
fn a_name_grafana_takes_identifies_its_dashboard_and_any_other_by_its_digest() {
    let longest = "a".repeat(40);
    for taken in ["stack", "cross-seed", "a_b", longest.as_str()] {
        assert_eq!(identifier(taken), taken);
    }
    let longer = "a".repeat(41);
    for other in ["", "a b", longer.as_str()] {
        let digest = identifier(other);
        assert_eq!(digest.len(), 40);
        assert!(lemonfiber_pinned::sha256(other.as_bytes()).starts_with(&digest));
    }
}

#[test]
fn the_datasource_trusts_the_one_certificate_and_no_dollar_is_read_as_a_variable() {
    let presented = der(LOCALHOST).unwrap_or_default();
    let source = Datasource {
        address: "https://host.docker.internal:8443/api/metrics/query".to_owned(),
        key: "a$key".to_owned(),
        pin: lemonfiber_pinned::sha256(&presented),
    };

    let written = datasource(&source, &presented).unwrap_or_default();

    let file = read(&written);
    let at = |field: &str| file.pointer(&format!("/datasources/0/{field}")).cloned();
    assert_eq!(at("url"), Some(json!(source.address)));
    assert_eq!(at("editable"), Some(json!(false)));
    assert_eq!(at("jsonData/tlsAuthWithCACert"), Some(json!(true)));
    assert_eq!(at("jsonData/serverName"), Some(json!("localhost")));
    assert_eq!(at("jsonData/tlsSkipVerify"), None);
    assert_eq!(at("jsonData/httpMethod"), Some(json!("GET")));
    assert_eq!(at("secureJsonData/tlsCACert"), Some(json!(LOCALHOST)));
    assert_eq!(
        at("secureJsonData/httpHeaderValue1"),
        Some(json!("Bearer a$$key"))
    );
    assert_eq!(certificate_in(&written), Some(presented));
    assert_eq!(datasource(&source, &der(NOBODY).unwrap_or_default()), None);
}

#[test]
fn a_file_holding_no_certificate_answers_none() {
    for held in ["apiVersion: 1", "{}", r#"{"datasources":[{}]}"#] {
        assert_eq!(certificate_in(held.as_bytes()), None);
    }
}
