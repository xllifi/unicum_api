mod cache;
mod error;
mod model;
mod scraper;
mod upstream;

use std::sync::Arc;

use async_trait::async_trait;
use error::ModuleError;
pub(crate) use error::ScraperError;
pub(crate) use model::User;

use crate::{
    contracts::{ContractError, Contracts},
    entities::{
        Date, EncashmentTarget, Machine, MachineId, MachineSales, MachineState, MachineStateUpdate,
    },
    outbound::cache::UnicumApiCache,
};
use tokio::time::{Duration as TokioDuration, sleep};

use log::info;
use reqwest::{Client, RequestBuilder, Response, StatusCode};

pub static TOKEN_COOKIE_PREFIX: &str = "nvmc_login=";

#[derive(Debug, Clone)]
pub struct UnicumApi {
    pub(super) http_client: Client,
    pub(super) username: String,
    pub(super) password: String,

    cache: Arc<UnicumApiCache>,
}

impl UnicumApi {
    pub fn new(username: String, password: String) -> Self {
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("HTTP client should build");
        Self {
            http_client,
            username,
            password,
            cache: Arc::new(UnicumApiCache::default()),
        }
    }

    pub(super) async fn set_token(&self, token: String) {
        let prefix: String = token.chars().take(4).collect();
        info!("Setting a new Unicum API token: {prefix}...");
        self.cache.token.write().await.set(token);
    }

    pub(super) async fn send_authenticated(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Response, ModuleError> {
        for attempt in 0..2 {
            let token = self.get_token().await?;
            let response = build(&self.http_client)
                .header("Cookie", format!("{TOKEN_COOKIE_PREFIX}{token}"))
                .send()
                .await?;
            let status = response.status();

            if status.is_success() {
                if let Some(new_token) = Self::extract_token_from_cookie(&response) {
                    self.set_token(new_token).await;
                }
                return Ok(response);
            }

            if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
                let mut token_guard = self.cache.token.write().await;
                if token_guard.get() == Some(&token) {
                    token_guard.invalidate();
                }
                drop(token_guard);
                if attempt == 0 {
                    info!("Upstream returned {status}, refreshing token and retrying");
                    continue;
                }
            }

            return Err(ModuleError::HttpStatus { status });
        }
        unreachable!()
    }

    fn extract_token_from_cookie(response: &Response) -> Option<String> {
        let val = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|hv| hv.to_str().ok())
            .find(|x| x.contains(TOKEN_COOKIE_PREFIX))?;

        let start_idx = val.find(TOKEN_COOKIE_PREFIX)? + TOKEN_COOKIE_PREFIX.len();
        let rest = &val[start_idx..];
        let token = rest.split(';').next().unwrap_or(rest);
        Some(token.to_owned())
    }

    pub(super) async fn get_token(&self) -> Result<String, ModuleError> {
        if let Some(token) = self.cache.token.read().await.get() {
            return Ok(token.to_owned());
        }

        let mut token_guard = self.cache.token.write().await;
        if let Some(token) = token_guard.get() {
            return Ok(token.to_owned());
        }

        loop {
            match self.try_login().await {
                Err(ModuleError::RetryLogin) => {
                    info!("API busy, retrying in 200ms");
                    sleep(TokioDuration::from_millis(200)).await;
                }
                Ok(token) => {
                    let prefix: String = token.chars().take(4).collect();
                    info!("Setting a new Unicum API token: {prefix}...");
                    token_guard.set(token.clone());
                    return Ok(token);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

#[async_trait]
impl Contracts for UnicumApi {
    async fn get_machines(&self, use_cache: bool) -> Result<Vec<Machine>, ContractError> {
        self.get_machines_upstream(use_cache)
            .await
            .map_err(Into::into)
    }
    async fn get_state(
        &self,
        machine_id: MachineId,
        use_cache: bool,
    ) -> Result<MachineState, ContractError> {
        self.get_state_upstream(machine_id, use_cache)
            .await
            .map_err(Into::into)
    }
    async fn set_state(
        &self,
        machine_id: MachineId,
        state: MachineStateUpdate,
    ) -> Result<EncashmentTarget, ContractError> {
        self.set_state_upstream(machine_id, state)
            .await
            .map_err(Into::into)
    }

    async fn get_sales(
        &self,
        machine_id: MachineId,
        since: Date,
        until: Date,
    ) -> Result<MachineSales, ContractError> {
        self.get_sales_upstream(machine_id, since, until)
            .await
            .map_err(Into::into)
    }
}
