//! What this adapter says it is, and the kit that serves its contract.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release, Statement};
use lemonfiber_contract::capabilities::metrics;
use lemonfiber_contract::Spoken;

use crate::grafana::Grafana;

/// Where Grafana answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://grafana:3000";

/// Where Grafana's data directory is, in the adapter's container, which the adapter
/// shares.
pub const SHARED: &str = "/grafana";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Grafana";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// The minor of `metrics.render` this adapter knows every operation and field up to.
const METRICS_RENDER_MINOR: u32 = 0;

/// Each contract this adapter speaks, offering every operation of it.
const SPEAKS: &[Spoken] = &[metrics::render::speaking(METRICS_RENDER_MINOR)];

/// What this adapter states of itself: what it speaks and offers, and the release it supports.
fn statement() -> Statement {
    Statement {
        speaks: SPEAKS,
        upstream: UPSTREAM,
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// What this adapter says it is.
#[must_use]
pub fn about() -> About {
    statement().about()
}

/// The contract, served from `grafana` under `key`, ready while Grafana answers.
#[must_use]
pub fn kit(key: String, grafana: Arc<Grafana>) -> Kit {
    let asked = Arc::clone(&grafana);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, statement())
        .ready_when(ready)
        .serving(metrics::render::served(grafana))
}

#[cfg(test)]
mod tests;
