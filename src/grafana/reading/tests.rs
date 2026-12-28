use lemonfiber_ports::service::Panel;
use serde_json::json;

use super::{dashboard, identifiers, provisioned_from};
use crate::grafana::testing::answered;

#[test]
fn each_dashboard_listed_is_identified_and_what_lists_none_answers_none() {
    let found = json!([{ "uid": "stack" }, { "title": "no identifier" }, { "uid": "mine" }]);
    assert_eq!(identifiers(&found), ["stack", "mine"]);
    assert!(identifiers(&json!({})).is_empty());
}

#[test]
fn only_a_dashboard_read_from_a_file_says_which() {
    let provisioned = answered(Some("stack.json"), &json!({}));
    assert_eq!(provisioned_from(&provisioned), Some("stack.json"));
    assert_eq!(provisioned_from(&answered(None, &json!({}))), None);
    assert_eq!(provisioned_from(&json!({})), None);
}

#[test]
fn every_query_is_read_those_folded_in_a_row_too_and_a_saved_one_is_named_by_its_title() {
    let held = answered(
        None,
        &json!({
            "title": "Mine",
            "panels": [
                { "type": "row", "title": "folded", "panels": [
                    { "type": "timeseries", "title": "both", "targets": [{ "expr": "up" }, { "expr": "down" }] },
                ]},
                { "type": "row", "title": "open" },
                { "type": "text", "title": "a note" },
                { "type": "timeseries", "title": "elsewhere", "targets": [{ "rawSql": "select 1" }] },
            ],
        }),
    );
    let read = dashboard(&held, None, "adm8ft");
    let panel = |title: &str, query: &str| Panel {
        title: title.to_owned(),
        query: query.to_owned(),
    };

    assert_eq!(read.name, "Mine (adm8ft)");
    assert_eq!(read.title, "Mine");
    assert_eq!(
        read.panels,
        [
            panel("both", "up"),
            panel("both", "down"),
            panel("a note", ""),
            panel("elsewhere", ""),
        ]
    );
    assert_eq!(dashboard(&held, Some("stack"), "stack").name, "stack");
    assert_eq!(dashboard(&json!({}), None, "x").title, "");
}
