//! Grafana as the metrics renderer. What lemonfiber hands it is written into the
//! provisioning directory Grafana reads, a file a dashboard and one for the datasource, and
//! taken up through its administration API without restarting it. Every dashboard it holds,
//! lemonfiber's and those an operator saved in it, is read back through its API.

pub mod reading;
pub mod shaping;

#[cfg(test)]
pub(crate) mod testing;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use lemonfiber_adapter_kit::credential::{spelled_as_a_key, Holding};
use lemonfiber_adapter_kit::guarding::{sentence, Part};
use lemonfiber_adapter_kit::presented;
use lemonfiber_adapter_kit::shared::{Shared, SharedName, Unshared};
use lemonfiber_adapter_kit::signing::{Held, Judged, Limits, Signing};
use lemonfiber_pinned::Https;
use lemonfiber_ports::http::{Http, Method, Request, Response};
use lemonfiber_ports::service::{Dashboard, Datasource, Failure, Handed, Provisioning, Rendering};
use serde_json::Value;

/// What a failure names Grafana as.
pub const SERVICE: &str = "grafana";

/// The account Grafana's first start makes, which the adapter signs in as.
const ADMINISTRATOR: &str = "admin";

/// The directory beneath Grafana's data directory it reads its provisioning from.
const PROVISIONING: &str = "provisioning";

/// The directory of the provisioning its datasources are read from.
const DATASOURCES: &str = "datasources";

/// The directory of the provisioning its dashboards are read from.
const DASHBOARDS: &str = "dashboards";

/// The file the datasource is written in.
const DATASOURCE: &str = "lemonfiber.yaml";

/// What a dashboard's file is named after its dashboard.
const DRAWN: &str = ".json";

/// The mode every file is written with: its owner's alone.
const WRITTEN: u32 = 0o600;

/// Where Grafana answers whether it and its database are up.
const HEALTH: &str = "/api/health";

/// What Grafana says of its database while it is up.
const OK: &str = "ok";

/// The most dashboards asked for at once.
const PAGE: usize = 1_000;

/// How long Grafana is waited for.
const PATIENCE: Duration = Duration::from_secs(10);

/// How long Grafana is given to hold the dashboards it was told to read again.
const HELD_WITHIN: Duration = Duration::from_secs(10);

/// How long between the asks whether it does.
const ASKED_EVERY: Duration = Duration::from_millis(500);

/// When Grafana shuts an account out: at five wrong passwords within five minutes, each
/// counted here for twice as long.
const SHUTS_OUT: Limits = Limits {
    shuts_out_at: 5,
    counts_for: Some(Duration::from_secs(10 * 60)),
    at_once: 3,
    shut_for: Duration::from_secs(60),
    rates: &[],
};

/// Grafana, as the adapter reaches it.
pub struct Grafana {
    http: Arc<dyn Http>,
    at: String,
    shared: Shared,
    password: Arc<dyn Holding>,
    signing: Signing,
}

/// The files of the provisioning directory that are lemonfiber's, as they stand.
struct Standing {
    /// Each dashboard's file, by its name.
    dashboards: BTreeMap<String, Vec<u8>>,
    /// The datasource's file, where one was written.
    datasource: Option<Vec<u8>>,
}

impl Grafana {
    /// Grafana at `at`, asked through `http` as its administrator with `password`, its data
    /// directory shared at `shared`.
    #[must_use]
    pub fn new(http: Arc<dyn Http>, at: String, shared: &Path, password: Arc<dyn Holding>) -> Self {
        Self {
            http,
            at,
            shared: Shared::at(shared),
            password,
            signing: Signing::new(SHUTS_OUT),
        }
    }

    /// Whether Grafana answers that it and its database are up. Where it does not answer, a
    /// password it refused may be presented to it once more.
    pub async fn answers(&self) -> bool {
        let answered = self.sent(Method::Get, HEALTH, Vec::new()).await;
        if answered.is_err() {
            self.signing.away();
        }
        answered.is_ok_and(|answer| {
            answer.is_success()
                && serde_json::from_str::<Value>(&answer.body)
                    .is_ok_and(|said| said.get("database").and_then(Value::as_str) == Some(OK))
        })
    }

    /// Ask Grafana `method` at `path` with `headers`; unavailable where nothing answered.
    async fn sent(
        &self,
        method: Method,
        path: &str,
        headers: Vec<(String, String)>,
    ) -> Result<Response, Failure> {
        self.http
            .send(&Request {
                method,
                url: format!("{}{path}", self.at),
                headers,
                body: None,
                pinned: None,
                deadline: Some(PATIENCE),
            })
            .await
            .map_err(|_| unavailable())
    }

    /// Ask Grafana `method` at `path` as its administrator, refused where it takes the
    /// account for nobody's. A password it refused is not presented to it again by itself.
    async fn asked(&self, method: Method, path: &str) -> Result<Response, Failure> {
        let password = self
            .password
            .key()
            .map_err(|_| refused("the password lemonfiber wrote for it could not be read"))?;
        let account =
            base64::engine::general_purpose::STANDARD.encode(format!("{ADMINISTRATOR}:{password}"));
        presented(&account);
        let sending = self.sent(
            method,
            path,
            vec![("Authorization".to_owned(), format!("Basic {account}"))],
        );
        let answer = self
            .signing
            .presenting(&[ADMINISTRATOR, &password], sending, judged)
            .await
            .map_err(unpresented)??;
        match answer.status {
            401 | 403 => Err(unauthorised()),
            _ => Ok(answer),
        }
    }

    /// What Grafana answers at `path`, or none where nothing is there.
    async fn read(&self, path: &str) -> Result<Option<Value>, Failure> {
        let answer = self.asked(Method::Get, path).await?;
        if answer.status == 404 {
            return Ok(None);
        }
        if !answer.is_success() {
            return Err(refused_saying(&[
                Part::Own("it answered "),
                Part::Number(answer.status.into()),
                Part::Own(" asked what it holds"),
            ]));
        }
        serde_json::from_str(&answer.body)
            .map(Some)
            .map_err(|_| refused("it answered unreadably asked what it holds"))
    }

    /// The identifier of every dashboard Grafana holds, in the order it lists them.
    async fn listed(&self) -> Result<Vec<String>, Failure> {
        let mut listed = Vec::new();
        for page in 1.. {
            let found = self
                .read(&format!(
                    "/api/search?type=dash-db&limit={PAGE}&page={page}"
                ))
                .await?
                .unwrap_or_default();
            let on_this = reading::identifiers(&found);
            let last = on_this.len() < PAGE;
            listed.extend(on_this);
            if last {
                break;
            }
        }
        Ok(listed)
    }

    /// Every dashboard Grafana holds, one deleted between being listed and read passed over.
    async fn held(&self) -> Result<Vec<Dashboard>, Failure> {
        let mut held = Vec::new();
        for uid in self.listed().await? {
            let Some(answered) = self.read(&format!("/api/dashboards/uid/{uid}")).await? else {
                continue;
            };
            let name =
                reading::provisioned_from(&answered).and_then(|file| file.strip_suffix(DRAWN));
            held.push(reading::dashboard(&answered, name, &uid));
        }
        Ok(held)
    }

    /// The directory of the provisioning named `name`.
    fn provisioning(&self, name: &str) -> Result<Shared, Unshared> {
        Ok(self
            .shared
            .beneath(SharedName::new(PROVISIONING)?)
            .beneath(SharedName::new(name)?))
    }

    /// The files that are lemonfiber's, as they stand.
    async fn standing(&self) -> Result<Standing, Unshared> {
        let directory = self.provisioning(DASHBOARDS)?;
        let mut dashboards = BTreeMap::new();
        for name in directory.names().await? {
            if !name.as_str().ends_with(DRAWN) {
                continue;
            }
            if let Some(bytes) = directory.read(&name).await? {
                dashboards.insert(name.as_str().to_owned(), bytes);
            }
        }
        let datasource = self
            .provisioning(DATASOURCES)?
            .read(&SharedName::new(DATASOURCE)?)
            .await?;
        Ok(Standing {
            dashboards,
            datasource,
        })
    }

    /// Write `drawn` as the dashboards' files, each that differs from `standing`, and take
    /// away every other.
    async fn drawn(
        &self,
        drawn: &BTreeMap<String, Vec<u8>>,
        standing: &Standing,
    ) -> Result<(), Unshared> {
        let directory = self.provisioning(DASHBOARDS)?;
        for (name, bytes) in drawn {
            if standing.dashboards.get(name) != Some(bytes) {
                directory
                    .write(&SharedName::new(name)?, bytes.clone(), WRITTEN)
                    .await?;
            }
        }
        for name in standing.dashboards.keys() {
            if !drawn.contains_key(name) {
                directory.remove(&SharedName::new(name)?).await?;
            }
        }
        Ok(())
    }

    /// Write `datasource` as the datasource's file.
    async fn sourced(&self, datasource: Vec<u8>) -> Result<(), Unshared> {
        self.provisioning(DATASOURCES)?
            .write(&SharedName::new(DATASOURCE)?, datasource, WRITTEN)
            .await
    }

    /// Have Grafana read its `kind` of provisioning again.
    async fn read_again(&self, kind: &'static str) -> Result<(), Failure> {
        let answer = self
            .asked(
                Method::Post,
                &format!("/api/admin/provisioning/{kind}/reload"),
            )
            .await?;
        if answer.is_success() {
            Ok(())
        } else {
            Err(refused_saying(&[
                Part::Own("it answered "),
                Part::Number(answer.status.into()),
                Part::Own(" asked to read its "),
                Part::Own(kind),
                Part::Own(" again"),
            ]))
        }
    }

    /// Nothing once Grafana holds each of `wanted` and none named in `gone`, asked again
    /// until [`HELD_WITHIN`] has passed.
    async fn took_up(&self, wanted: &[Dashboard], gone: &[&str]) -> Result<(), Failure> {
        let started = tokio::time::Instant::now();
        loop {
            let held = self.held().await?;
            if wanted.iter().all(|one| held.contains(one))
                && !held.iter().any(|one| gone.contains(&one.name.as_str()))
            {
                return Ok(());
            }
            if started.elapsed() >= HELD_WITHIN {
                return Err(refused_saying(&[
                    Part::Own("it did not take up the dashboards it was provisioned with within "),
                    Part::Number(HELD_WITHIN.as_secs()),
                    Part::Own(" seconds"),
                ]));
            }
            tokio::time::sleep(ASKED_EVERY).await;
        }
    }
}

#[async_trait]
impl Rendering for Grafana {
    async fn dashboards(&self) -> Result<Vec<Dashboard>, Failure> {
        self.held().await
    }

    async fn provision(&self, provisioning: &Provisioning) -> Result<Handed, Failure> {
        let source = &provisioning.datasource;
        let address = taken(source)?;
        let drawn = files(&provisioning.dashboards)?;
        let standing = self
            .standing()
            .await
            .map_err(|why| unshared("what it was provisioned with before", &why))?;
        let presented = standing
            .datasource
            .as_deref()
            .and_then(shaping::certificate_in)
            .filter(|der| lemonfiber_pinned::sha256(der) == source.pin);
        let unchanged = |certificate: &[u8]| {
            shaping::datasource(source, certificate)
                .is_some_and(|text| standing.datasource.as_ref() == Some(&text))
                && standing.dashboards == drawn
        };
        let handed = if presented.as_deref().is_some_and(unchanged) {
            Handed::Unchanged
        } else {
            Handed::Changed
        };
        if provisioning.dry_run {
            return Ok(handed);
        }
        let certificate = match presented {
            Some(certificate) => certificate,
            None => lemonfiber_pinned::presented(&address, &source.pin, PATIENCE)
                .await
                .ok_or_else(|| {
                    refused("the datasource's address does not present the certificate it was told to pin")
                })?,
        };
        let datasource = shaping::datasource(source, &certificate).ok_or_else(|| {
            refused("the certificate it was told to pin names nothing it is presented as")
        })?;
        self.drawn(&drawn, &standing)
            .await
            .map_err(|why| unshared("a dashboard's file", &why))?;
        self.sourced(datasource)
            .await
            .map_err(|why| unshared(DATASOURCE, &why))?;
        self.read_again(DATASOURCES).await?;
        self.read_again(DASHBOARDS).await?;
        let gone: Vec<&str> = standing
            .dashboards
            .keys()
            .filter(|file| !drawn.contains_key(*file))
            .filter_map(|file| file.strip_suffix(DRAWN))
            .collect();
        self.took_up(&provisioning.dashboards, &gone).await?;
        Ok(handed)
    }
}

/// The address `source` names, where it is one Grafana can be pointed at with a key and a
/// certificate to pin.
fn taken(source: &Datasource) -> Result<Https, Failure> {
    let address = Https::parse(&source.address)
        .ok_or_else(|| disallowed(&[Part::Own("the datasource's address is no https address")]))?;
    if !lemonfiber_pinned::is_pin(&source.pin) {
        return Err(disallowed(&[Part::Own(
            "the digest to pin is no SHA-256 in lower-case hexadecimal",
        )]));
    }
    if !spelled_as_a_key(&source.key) {
        return Err(disallowed(&[Part::Own(
            "the datasource's key is not spelled as a key is",
        )]));
    }
    Ok(address)
}

/// Each of `dashboards` as the file it is written in, by the file's name.
fn files(dashboards: &[Dashboard]) -> Result<BTreeMap<String, Vec<u8>>, Failure> {
    let mut files = BTreeMap::new();
    let mut identified = BTreeSet::new();
    for dashboard in dashboards {
        let name = SharedName::new(&format!("{}{DRAWN}", dashboard.name)).map_err(|_| {
            disallowed(&[
                Part::Own("no file can be named after the dashboard "),
                Part::Asked(&dashboard.name),
            ])
        })?;
        identified.insert(shaping::identifier(&dashboard.name));
        files.insert(name.as_str().to_owned(), shaping::drawn(dashboard));
    }
    if identified.len() == dashboards.len() {
        Ok(files)
    } else {
        Err(disallowed(&[Part::Own("two dashboards share a name")]))
    }
}

/// What `answer` says of the account it was asked under: 403 is one Grafana knows, which may
/// not do what was asked.
fn judged(answer: &Result<Response, Failure>) -> Judged {
    match answer {
        Err(_) => Judged::Away,
        Ok(answer) if answer.status == 401 => Judged::Refused,
        Ok(answer) if answer.is_success() => Judged::Taken,
        Ok(_) => Judged::Nothing,
    }
}

/// What an account not presented comes to.
fn unpresented(why: Held) -> Failure {
    match why {
        Held::Refused => Failure::Remembered {
            service: SERVICE.to_owned(),
        },
        Held::Shut | Held::TooOften => unavailable(),
    }
}

/// Grafana taking the administrator's account for nobody's.
fn unauthorised() -> Failure {
    Failure::Unauthorised {
        service: SERVICE.to_owned(),
    }
}

/// Grafana not answering.
fn unavailable() -> Failure {
    Failure::Unavailable {
        service: SERVICE.to_owned(),
    }
}

/// `file` of its provisioning, which could not be written or read.
fn unshared(file: &'static str, why: &Unshared) -> Failure {
    refused_saying(&[
        Part::Own("its provisioning could not be reached: "),
        Part::Unshared(file, why),
    ])
}

/// What Grafana cannot be provisioned with, for the sentence `parts` make together.
fn disallowed(parts: &[Part<'_>]) -> Failure {
    Failure::Disallowed {
        service: SERVICE.to_owned(),
        detail: sentence(parts),
    }
}

/// A refusal for `why`, a sentence written into the adapter.
fn refused(why: &'static str) -> Failure {
    refused_saying(&[Part::Own(why)])
}

/// A refusal for the sentence `parts` make together.
fn refused_saying(parts: &[Part<'_>]) -> Failure {
    Failure::Refused {
        service: SERVICE.to_owned(),
        detail: sentence(parts),
    }
}

#[cfg(test)]
mod tests;
