//! LazyLibrarian, the book curator, asked through its own API with the key lemonfiber
//! wrote into its configuration for this adapter.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_adapter_kit::credential::Holding;
use lemonfiber_adapter_kit::endpoint::{form_encoded, Endpoint};
use lemonfiber_adapter_kit::guarding::own;
use lemonfiber_ports::http::{Http, Method, Request, Response};
use lemonfiber_ports::service::Failure;
use serde::de::DeserializeOwned;
use serde::Deserialize;

mod clients;
mod collecting;
mod curating;
pub(crate) mod offering;
mod pulling;
mod tracing;
mod wire;

/// What every failure is blamed on.
pub const SERVICE: &str = "lazylibrarian";

const API: &str = "/api";

const VERSION: &str = "getCurrentVersion";

const KEY_REFUSED: [u16; 2] = [401, 503];

const DONE: &str = "OK";

const READ_SETTING: &str = "readCFG";

const NO_KEY: &str = "this adapter could not read its key for LazyLibrarian in upstream.json";

const NOT_DONE: &str = "LazyLibrarian did not do what it was asked";

/// Each reason LazyLibrarian gives, without the names it gives it with.
const REASONS: [&str; 13] = [
    "Already Exists",
    "is already Snatched",
    "is already Have",
    "is already Open",
    "Invalid id",
    "not found in config",
    "No config entry",
    "Unable to update CFG entry",
    "Unknown command",
    "Missing parameter",
    "Invalid parameter",
    "API not enabled",
    "No API key",
];

/// A client for one LazyLibrarian, presenting the key `held` supplies on every call.
pub struct LazyLibrarian {
    endpoint: Endpoint,
    http: Arc<dyn Http>,
    held: Arc<dyn Holding>,
    handed: pulling::Handed,
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "Success")]
    success: bool,
    #[serde(rename = "Data", default)]
    data: serde_json::Value,
    #[serde(rename = "Error", default)]
    error: Option<Said>,
}

#[derive(Deserialize)]
struct Said {
    #[serde(rename = "Code", default)]
    code: u16,
    #[serde(rename = "Message", default)]
    message: String,
}

impl LazyLibrarian {
    /// The LazyLibrarian reached at `base` over `http`, asked with the key `held` supplies.
    #[must_use]
    pub fn new(http: Arc<dyn Http>, base: impl Into<String>, held: Arc<dyn Holding>) -> Self {
        Self {
            endpoint: Endpoint::new(Arc::clone(&http), base, SERVICE),
            http,
            held,
            handed: pulling::Handed::default(),
        }
    }

    /// Whether LazyLibrarian answers its API to the key this adapter holds.
    pub async fn answers(&self) -> bool {
        self.version().await.is_ok()
    }

    async fn version(&self) -> Result<String, Failure> {
        let answered: Envelope = self.read(VERSION, &[]).await?;
        answered
            .data
            .as_str()
            .filter(|version| !version.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                self.endpoint
                    .refused_itself("LazyLibrarian named no version")
            })
    }

    fn asked(&self, command: &str, fields: &[(&str, &str)]) -> Result<Request, Failure> {
        let key = self
            .held
            .key()
            .map_err(|_| self.endpoint.refused_itself(NO_KEY))?;
        let mut query = vec![("cmd", command)];
        query.extend_from_slice(fields);
        query.push(("apikey", key.as_str()));
        Ok(Request {
            method: Method::Get,
            url: self
                .endpoint
                .url(&format!("{API}?{}", form_encoded(&query))),
            headers: Vec::new(),
            body: None,
            pinned: None,
            deadline: None,
        })
    }

    async fn answered(
        &self,
        command: &str,
        fields: &[(&str, &str)],
        within: Option<Duration>,
    ) -> Result<Response, Failure> {
        let request = Request {
            deadline: within,
            ..self.asked(command, fields)?
        };
        let response = self.endpoint.send(&request).await?;
        self.endpoint.expect_success(&response)?;
        if let Ok(Envelope {
            success: false,
            error,
            ..
        }) = serde_json::from_str::<Envelope>(&response.body)
        {
            let said = error.unwrap_or(Said {
                code: 0,
                message: String::new(),
            });
            return Err(if KEY_REFUSED.contains(&said.code) {
                self.endpoint.unauthorised()
            } else {
                self.not_done(&said.message)
            });
        }
        Ok(response)
    }

    async fn read<T: DeserializeOwned>(
        &self,
        command: &str,
        fields: &[(&str, &str)],
    ) -> Result<T, Failure> {
        let response = self.answered(command, fields, None).await?;
        self.endpoint
            .decode(&response, &format!("LazyLibrarian's answer to {command}"))
    }

    async fn text(
        &self,
        command: &str,
        fields: &[(&str, &str)],
        within: Option<Duration>,
    ) -> Result<String, Failure> {
        Ok(self
            .answered(command, fields, within)
            .await?
            .body
            .trim()
            .to_owned())
    }

    /// The value of the setting `name` in `group`, as `readCFG` answers it bracketed, or
    /// nothing and what was said where it answered otherwise.
    async fn configured(&self, group: &str, name: &str) -> Result<Result<String, String>, Failure> {
        let said = self
            .text(READ_SETTING, &[("name", name), ("group", group)], None)
            .await?;
        Ok(said
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .map(str::to_owned)
            .ok_or(said))
    }

    async fn done(&self, command: &str, fields: &[(&str, &str)]) -> Result<(), Failure> {
        let said = self.text(command, fields, None).await?;
        if said == DONE {
            Ok(())
        } else {
            Err(self.not_done(&said))
        }
    }

    /// The refusal `said` amounts to: why, where it is a reason this adapter knows.
    fn not_done(&self, said: &str) -> Failure {
        self.endpoint.refused_for(NOT_DONE, said, &REASONS)
    }
}

fn unsupported(detail: &'static str) -> Failure {
    Failure::Unsupported {
        service: SERVICE.to_owned(),
        detail: own(detail),
        behind: None,
    }
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
