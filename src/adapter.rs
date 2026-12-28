//! What this adapter says it is, and the kit that serves its contract.

use std::sync::Arc;

use lemonfiber_adapter_kit::{Kit, Readiness};
use lemonfiber_contract::adapter::{About, Release};
use lemonfiber_contract::capabilities::metrics;

use crate::grafana::Grafana;

/// Where Grafana answers, by its service id and the port it listens on.
pub const ADDRESS: &str = "http://grafana:3000";

/// Where Grafana's data directory is, in the adapter's container, which the adapter
/// shares.
pub const SHARED: &str = "/grafana";

/// The upstream this adapter fronts, as its project names itself.
pub const UPSTREAM: &str = "Grafana";

include!(concat!(env!("OUT_DIR"), "/fronted.rs"));

/// What this adapter says it is: the contract it speaks and the release it supports.
#[must_use]
pub fn about() -> About {
    About {
        speaks: vec![lemonfiber_contract::spoken(
            metrics::render::CAPABILITY,
            metrics::render::MAJOR,
        )],
        upstream: UPSTREAM.to_owned(),
        releases: vec![Release {
            version: RELEASE.to_owned(),
            digest: DIGEST.to_owned(),
        }],
    }
}

/// The contract, served from `grafana` under `key`, ready while Grafana answers.
#[must_use]
pub fn kit(key: String, grafana: Arc<Grafana>) -> Kit {
    let asked = Arc::clone(&grafana);
    let ready: Readiness = Arc::new(move || {
        let asked = Arc::clone(&asked);
        Box::pin(async move { asked.answers().await })
    });
    Kit::new(key, about())
        .ready_when(ready)
        .serving(metrics::render::served(grafana))
}

#[cfg(test)]
mod tests;
