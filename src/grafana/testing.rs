//! What the tests share: a data directory of their own, Grafana at it, and Grafana's
//! answers to what it holds.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_ports::http::{Http, Response};
use serde_json::{json, Value};

use super::Grafana;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Where Grafana answers in the tests.
pub const AT: &str = "http://grafana:3000";

/// The administrator's password in the tests.
pub fn a_password() -> String {
    ('a'..='p').collect()
}

/// Grafana's data directory, of its own and removed when dropped, with the provisioning
/// directories its starting files make.
pub struct Directory(pub PathBuf);

impl Directory {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "grafana-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        for kind in ["dashboards", "datasources"] {
            let _ = std::fs::create_dir_all(path.join("provisioning").join(kind));
        }
        Self(path)
    }

    /// The directory its `kind` of provisioning is read from.
    pub fn provisioning(&self, kind: &str) -> PathBuf {
        self.0.join("provisioning").join(kind)
    }

    /// Grafana asked through `http`, at this directory.
    pub fn grafana(&self, http: Arc<dyn Http>) -> Grafana {
        Grafana::new(http, AT.to_owned(), &self.0, Arc::new(a_password()))
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What Grafana answers for a dashboard read from the provisioning file `file`, or saved in
/// it where there is none, as `dashboard`.
pub fn answered(file: Option<&str>, dashboard: &Value) -> Value {
    json!({
        "meta": { "provisioned": file.is_some(), "provisionedExternalId": file.unwrap_or_default() },
        "dashboard": dashboard,
    })
}

/// Grafana answering from the files in `directory` as it stands at each ask, each dashboard
/// identified by its file's own identifier, beside `saved`, one saved in it.
pub fn living(directory: &Directory, saved: &Value) -> Arc<Fake> {
    let drawn = directory.provisioning("dashboards");
    let saved = saved.clone();
    Fake::handing(move |asked| {
        let mut held = vec![(None, saved.clone())];
        for entry in std::fs::read_dir(&drawn).into_iter().flatten().flatten() {
            let path = entry.path();
            let dashboard_file = path.extension().is_some_and(|kind| kind == "json");
            let file = entry.file_name().to_string_lossy().into_owned();
            let read = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            if let (true, Some(dashboard)) = (dashboard_file, read) {
                held.push((Some(file), dashboard));
            }
        }
        let uid = |one: &Value| one.get("uid").cloned().unwrap_or_default();
        let body = if asked.url.contains("/api/search") {
            held.iter()
                .map(|(_, one)| json!({ "uid": uid(one) }))
                .collect()
        } else {
            held.iter()
                .find(|(_, one)| {
                    asked
                        .url
                        .ends_with(&format!("/{}", uid(one).as_str().unwrap_or_default()))
                })
                .map(|(file, one)| answered(file.as_deref(), one))
                .unwrap_or_default()
        };
        Box::pin(async move {
            Ok(Response {
                status: 200,
                headers: Vec::new(),
                body: body.to_string(),
            })
        })
    })
}
