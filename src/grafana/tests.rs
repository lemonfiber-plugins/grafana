use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use lemonfiber_adapter_kit::signing::Held;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_pinned::fake::{tls, Served};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{
    Dashboard, Datasource, Failure, Handed, Panel, Provisioning, Rendering as _,
};
use serde_json::{json, Value};

use super::testing::{a_password, answered, living, Directory, AT};
use super::{unpresented, Grafana};

/// The core's query endpoint, presenting a certificate made for one test.
fn the_core() -> Served {
    let Some(served) = tls(axum::Router::new()) else {
        unreachable!("the fake serves");
    };
    served
}

fn a_dashboard(name: &str) -> Dashboard {
    Dashboard {
        name: name.to_owned(),
        title: name.to_owned(),
        panels: vec![Panel {
            title: "up".to_owned(),
            query: "up".to_owned(),
        }],
    }
}

fn handed(core: &Served, names: &[&str], key: &str) -> Provisioning {
    Provisioning {
        dashboards: names.iter().map(|name| a_dashboard(name)).collect(),
        datasource: Datasource {
            address: format!("{}api/metrics/query", core.base.as_url()),
            key: key.to_owned(),
            pin: core.pin.clone(),
        },
        dry_run: false,
    }
}

fn rehearsed(provisioning: &Provisioning) -> Provisioning {
    Provisioning {
        dry_run: true,
        ..provisioning.clone()
    }
}

/// What an operator saved in Grafana.
fn saved() -> Value {
    json!({ "uid": "adm8ft", "title": "Mine", "panels": [] })
}

/// The files of the `kind` of provisioning, in order.
fn files(directory: &Directory, kind: &str) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(directory.provisioning(kind))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    files
}

/// The datasource Grafana is provisioned with.
fn source(directory: &Directory) -> Value {
    std::fs::read(
        directory
            .provisioning("datasources")
            .join("lemonfiber.yaml"),
    )
    .ok()
    .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    .unwrap_or_default()
}

fn detail(failure: Result<impl std::fmt::Debug, Failure>) -> String {
    match failure {
        Err(Failure::Refused { detail, .. } | Failure::Disallowed { detail, .. }) => detail,
        other => format!("{other:?}"),
    }
}

#[tokio::test]
async fn grafana_answers_while_it_says_its_database_is_up() {
    let directory = Directory::new("health");
    for (answer, up) in [
        (Answer::reply(200, r#"{"database":"ok"}"#), true),
        (Answer::reply(503, r#"{"database":"ok"}"#), false),
        (Answer::reply(200, r#"{"database":"failing"}"#), false),
        (Answer::reply(200, "<html>"), false),
        (Answer::unreached("refused"), false),
    ] {
        assert_eq!(directory.grafana(Fake::always(answer)).answers().await, up);
    }
}

#[tokio::test]
async fn it_is_provisioned_owner_only_reads_it_again_and_holds_it_beside_what_was_saved() {
    let directory = Directory::new("provisioned");
    let core = the_core();
    let fake = living(&directory, &saved());
    let grafana = directory.grafana(Arc::clone(&fake) as _);
    let provisioning = handed(&core, &["stack", "unpackerr"], "minted");

    assert_eq!(
        grafana.provision(&rehearsed(&provisioning)).await.ok(),
        Some(Handed::Changed)
    );
    assert!(files(&directory, "dashboards").is_empty());
    assert!(files(&directory, "datasources").is_empty());
    assert!(fake.requests().is_empty());

    assert_eq!(
        grafana.provision(&provisioning).await.ok(),
        Some(Handed::Changed)
    );

    assert_eq!(
        files(&directory, "dashboards"),
        ["stack.json", "unpackerr.json"]
    );
    for file in [
        directory.provisioning("dashboards").join("stack.json"),
        directory
            .provisioning("datasources")
            .join("lemonfiber.yaml"),
    ] {
        assert_eq!(
            std::fs::metadata(file)
                .map(|held| held.permissions().mode() & 0o777)
                .ok(),
            Some(0o600)
        );
    }
    let source = source(&directory);
    assert_eq!(
        source.pointer("/datasources/0/jsonData/serverName"),
        Some(&json!("127.0.0.1"))
    );
    assert_eq!(
        source.pointer("/datasources/0/secureJsonData/httpHeaderValue1"),
        Some(&json!("Bearer minted"))
    );
    let asked = fake.requests();
    assert_eq!(
        asked
            .iter()
            .filter(|one| one.method == Method::Post)
            .map(|one| one.url.clone())
            .collect::<Vec<_>>(),
        ["datasources", "dashboards"]
            .map(|kind| format!("{AT}/api/admin/provisioning/{kind}/reload"))
    );
    assert!(asked.iter().all(|one| one.headers
        == [(
            "Authorization".to_owned(),
            "Basic YWRtaW46YWJjZGVmZ2hpamtsbW5vcA==".to_owned()
        )]));
    assert_eq!(a_password(), "abcdefghijklmnop");

    let mut held = grafana.dashboards().await.unwrap_or_default();
    held.sort_by(|one, other| one.name.cmp(&other.name));
    assert_eq!(
        held.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(),
        ["Mine (adm8ft)", "stack", "unpackerr"]
    );
    assert!(provisioning.dashboards.iter().all(|one| held.contains(one)));
}

#[tokio::test]
async fn what_it_already_holds_is_unchanged_and_a_dashboard_no_longer_generated_is_taken_away() {
    let directory = Directory::new("again");
    let core = the_core();
    let grafana = directory.grafana(living(&directory, &saved()));
    let provisioning = handed(&core, &["stack", "unpackerr"], "minted");
    assert!(std::fs::write(
        directory.provisioning("dashboards").join("lemonfiber.yaml"),
        "apiVersion: 1\n"
    )
    .is_ok());
    assert!(grafana.provision(&provisioning).await.is_ok());

    assert_eq!(
        grafana.provision(&rehearsed(&provisioning)).await.ok(),
        Some(Handed::Unchanged)
    );
    assert_eq!(
        grafana.provision(&provisioning).await.ok(),
        Some(Handed::Unchanged)
    );
    for other in [
        handed(&core, &["stack", "unpackerr"], "another"),
        handed(&core, &["stack"], "minted"),
        handed(&the_core(), &["stack", "unpackerr"], "minted"),
    ] {
        assert_eq!(
            grafana.provision(&rehearsed(&other)).await.ok(),
            Some(Handed::Changed)
        );
    }
    assert_eq!(
        grafana
            .provision(&handed(&core, &["stack"], "another"))
            .await
            .ok(),
        Some(Handed::Changed)
    );
    assert_eq!(
        files(&directory, "dashboards"),
        ["lemonfiber.yaml", "stack.json"]
    );
    assert_eq!(
        source(&directory).pointer("/datasources/0/secureJsonData/httpHeaderValue1"),
        Some(&json!("Bearer another"))
    );
}

#[tokio::test]
async fn an_address_presenting_another_certificate_is_refused_and_nothing_written() {
    let directory = Directory::new("unpinned");
    let core = the_core();
    let grafana = directory.grafana(Fake::silent());
    let mut provisioning = handed(&core, &["stack"], "minted");
    provisioning.datasource.pin = "0".repeat(64);

    let said = detail(grafana.provision(&provisioning).await);

    assert_eq!(
        said,
        format!(
            "{} does not present the certificate it was told to pin",
            provisioning.datasource.address
        )
    );
    assert!(files(&directory, "dashboards").is_empty());
    assert!(files(&directory, "datasources").is_empty());
}

#[tokio::test]
async fn a_certificate_made_out_to_nothing_is_refused_and_nothing_written() {
    let directory = Directory::new("nameless");
    let nameless = include_str!("testing/nobody.pem");
    let der = lemonfiber_pinned::certificate::der(nameless).unwrap_or_default();
    let mut provisioning = handed(&the_core(), &["stack"], "minted");
    provisioning.datasource.pin = lemonfiber_pinned::sha256(&der);
    let file = json!({ "datasources": [{ "secureJsonData": { "tlsCACert": nameless } }] });
    assert!(std::fs::write(
        directory
            .provisioning("datasources")
            .join("lemonfiber.yaml"),
        file.to_string()
    )
    .is_ok());

    assert_eq!(
        detail(
            directory
                .grafana(Fake::silent())
                .provision(&provisioning)
                .await
        ),
        "the certificate it was told to pin names nothing it is presented as"
    );
    assert!(files(&directory, "dashboards").is_empty());
}

#[tokio::test]
async fn what_grafana_cannot_be_provisioned_with_is_disallowed() {
    let directory = Directory::new("disallowed");
    let core = the_core();
    let grafana = directory.grafana(Fake::silent());
    let sound = handed(&core, &["stack"], "minted");
    let with = |change: fn(&mut Provisioning)| {
        let mut changed = sound.clone();
        change(&mut changed);
        changed
    };
    for (provisioning, said) in [
        (
            with(|one| "http://core/api".clone_into(&mut one.datasource.address)),
            "the datasource's address is no https address",
        ),
        (
            with(|one| "short".clone_into(&mut one.datasource.pin)),
            "the digest to pin is no SHA-256 in lower-case hexadecimal",
        ),
        (
            with(|one| "a key\n".clone_into(&mut one.datasource.key)),
            "the datasource's key is not spelled as a key is",
        ),
        (
            with(|one| one.dashboards = vec![a_dashboard("../out")]),
            "a dashboard's name cannot be a file's: \"../out.json\" is not one plain file name",
        ),
        (
            with(|one| one.dashboards = vec![a_dashboard("stack"), a_dashboard("stack")]),
            "two dashboards share a name",
        ),
    ] {
        let answer = grafana.provision(&provisioning).await;
        assert!(matches!(answer, Err(Failure::Disallowed { .. })));
        assert_eq!(detail(answer), said);
    }
}

#[tokio::test]
async fn grafana_not_answering_refusing_the_account_or_answering_unreadably_says_which() {
    let directory = Directory::new("refusing");
    let asked = |fake| {
        let grafana = directory.grafana(fake);
        async move { grafana.dashboards().await }
    };
    assert!(matches!(
        asked(Fake::silent()).await,
        Err(Failure::Unavailable { .. })
    ));
    for status in [401, 403] {
        assert!(matches!(
            asked(Fake::always(Answer::reply(status, ""))).await,
            Err(Failure::Unauthorised { .. })
        ));
    }
    let listing = "/api/search?type=dash-db&limit=1000&page=1";
    assert_eq!(
        detail(asked(Fake::always(Answer::reply(500, ""))).await),
        format!("it answered 500 at {listing}")
    );
    assert_eq!(
        detail(asked(Fake::always(Answer::reply(200, "<html>"))).await),
        format!("it answered unreadably at {listing}")
    );

    let unkeyed = Grafana::new(
        Fake::silent(),
        AT.to_owned(),
        &directory.0,
        Arc::new(lemonfiber_adapter_kit::credential::Upstream::in_directory(
            &directory.0,
            "password",
        )),
    );
    assert!(detail(unkeyed.dashboards().await).starts_with("upstream.json could not be read"));
}

#[tokio::test]
async fn a_password_grafana_refused_is_not_presented_to_it_again() {
    let directory = Directory::new("refused");
    let fake = Fake::always(Answer::reply(401, ""));
    let grafana = directory.grafana(Arc::clone(&fake) as _);

    assert!(matches!(
        grafana.dashboards().await,
        Err(Failure::Unauthorised { .. })
    ));
    assert!(matches!(
        grafana.dashboards().await,
        Err(Failure::Remembered { .. })
    ));

    assert_eq!(fake.requests().len(), 1);
}

#[tokio::test]
async fn a_refused_password_is_presented_once_more_after_grafana_was_away() {
    let directory = Directory::new("away");
    let refusing = || Answer::reply(401, "");
    let fake = Fake::in_turn(vec![refusing(), Answer::unreached("refused"), refusing()]);
    let grafana = directory.grafana(Arc::clone(&fake) as _);

    assert!(grafana.dashboards().await.is_err());
    assert!(!grafana.answers().await);
    assert!(matches!(
        grafana.dashboards().await,
        Err(Failure::Unauthorised { .. })
    ));
    assert!(matches!(
        grafana.dashboards().await,
        Err(Failure::Remembered { .. })
    ));

    assert_eq!(fake.requests().len(), 3);
}

#[tokio::test]
async fn what_says_nothing_against_the_password_leaves_it_to_be_presented_again() {
    let directory = Directory::new("presented-again");
    for answer in [
        Answer::unreached("refused"),
        Answer::reply(403, ""),
        Answer::reply(500, ""),
    ] {
        let fake = Fake::always(answer);
        let grafana = directory.grafana(Arc::clone(&fake) as _);

        for _ in 0..2 {
            assert!(grafana.dashboards().await.is_err());
        }

        assert_eq!(fake.requests().len(), 2);
    }
}

#[test]
fn a_password_held_back_is_refused_from_memory_or_not_answered() {
    assert!(matches!(
        unpresented(Held::Refused),
        Failure::Remembered { .. }
    ));
    for held in [Held::Shut, Held::TooOften] {
        assert!(matches!(unpresented(held), Failure::Unavailable { .. }));
    }
}

#[tokio::test]
async fn every_page_is_read_and_a_dashboard_deleted_since_it_was_listed_is_passed_over() {
    let directory = Directory::new("pages");
    let page: Vec<Value> = (0..1_000).map(|_| json!({ "uid": "gone" })).collect();
    let fake = Fake::by_path(vec![
        ("page=1", Answer::reply(200, json!(page).to_string())),
        ("page=2", Answer::reply(200, r#"[{"uid":"mine"}]"#)),
        ("/uid/gone", Answer::reply(404, "")),
        (
            "/uid/mine",
            Answer::reply(200, answered(None, &json!({ "title": "Mine" })).to_string()),
        ),
    ]);

    let held = directory
        .grafana(Arc::clone(&fake) as _)
        .dashboards()
        .await
        .unwrap_or_default();

    assert_eq!(
        held.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(),
        ["Mine (mine)"]
    );
    assert!(!fake.asked_for("page=3"));
}

#[tokio::test]
async fn a_reload_grafana_refuses_and_dashboards_it_never_takes_up_are_said() {
    let directory = Directory::new("untaken");
    let core = the_core();
    let provisioning = handed(&core, &["stack"], "minted");
    assert_eq!(
        detail(
            directory
                .grafana(Fake::always(Answer::reply(500, "")))
                .provision(&provisioning)
                .await
        ),
        "it answered 500 asked to read its datasources again"
    );

    tokio::time::pause();
    let said = "it did not take up the dashboards it was provisioned with within 10 seconds";
    assert_eq!(
        detail(
            directory
                .grafana(Fake::always(Answer::reply(200, "[]")))
                .provision(&provisioning)
                .await
        ),
        said
    );
    let kept = Fake::by_path(vec![
        ("/api/search", Answer::reply(200, r#"[{"uid":"stack"}]"#)),
        (
            "/uid/stack",
            Answer::reply(
                200,
                answered(Some("stack.json"), &json!({ "title": "stack" })).to_string(),
            ),
        ),
        ("/reload", Answer::reply(200, "{}")),
    ]);
    assert_eq!(
        detail(
            directory
                .grafana(kept)
                .provision(&handed(&core, &[], "minted"))
                .await
        ),
        said
    );
}

#[tokio::test]
async fn a_provisioning_directory_that_is_not_there_or_is_a_link_is_refused_by_name() {
    let directory = Directory::new("unreached");
    let core = the_core();
    let provisioning = handed(&core, &["stack"], "minted");
    let grafana = directory.grafana(Fake::silent());
    let dashboards = directory.provisioning("dashboards");
    assert!(std::fs::remove_dir(&dashboards).is_ok());
    assert_eq!(
        detail(grafana.provision(&provisioning).await),
        "its provisioning could not be reached: stack.json could not be reached: its directory is not there"
    );
    assert!(std::os::unix::fs::symlink("/tmp", &dashboards).is_ok());
    assert_eq!(
        detail(grafana.provision(&provisioning).await),
        "its provisioning could not be reached: dashboards is a link or not a plain file"
    );
    assert!(std::fs::remove_file(&dashboards).is_ok());
    assert!(std::fs::create_dir(&dashboards).is_ok());
    assert!(std::fs::remove_dir(directory.provisioning("datasources")).is_ok());
    assert_eq!(
        detail(grafana.provision(&provisioning).await),
        "its provisioning could not be reached: lemonfiber.yaml could not be reached: its directory is not there"
    );
}
