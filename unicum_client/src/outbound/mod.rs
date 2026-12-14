mod cache;
mod error;
mod model;
mod scraper;
mod upstream;
mod util;

use std::sync::Arc;

use async_trait::async_trait;
use error::ModuleError;
pub(crate) use error::ScraperError;
pub(crate) use model::User;
pub(super) use util::RequestBuilderExt;

use crate::{
    contracts::{ContractError, Contracts},
    entities::{Date, Machine, MachineId, MachineSales, MachineState},
    outbound::cache::UnicumApiCache,
};
use tokio::time::{Duration as TokioDuration, sleep};

use log::info;
use reqwest::{Client, StatusCode};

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

    async fn invalidate_token_if_unauthorized<T>(
        &self,
        result: Result<T, ModuleError>,
    ) -> Result<T, ContractError> {
        if let Err(ModuleError::HttpStatus { status }) = &result
            && matches!(*status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
        {
            self.cache.token.write().await.invalidate();
        }
        result.map_err(Into::into)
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
        let result = self.get_machines_upstream(use_cache).await;
        self.invalidate_token_if_unauthorized(result).await
    }
    async fn get_state(
        &self,
        machine_id: MachineId,
        use_cache: bool,
    ) -> Result<MachineState, ContractError> {
        let result = self.get_state_upstream(machine_id, use_cache).await;
        self.invalidate_token_if_unauthorized(result).await
    }
    async fn set_state(
        &self,
        machine_id: MachineId,
        state: MachineState,
    ) -> Result<(), ContractError> {
        let result = self.set_state_upstream(machine_id, state).await;
        self.invalidate_token_if_unauthorized(result).await
    }

    async fn get_sales(
        &self,
        machine_id: MachineId,
        since: Date,
        until: Date,
    ) -> Result<MachineSales, ContractError> {
        let result = self.get_sales_upstream(machine_id, since, until).await;
        self.invalidate_token_if_unauthorized(result).await
    }
}
