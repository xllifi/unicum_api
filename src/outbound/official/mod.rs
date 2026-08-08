mod cache;
mod error;
mod scraper;
mod types;
mod upstream;
mod util;

use async_trait::async_trait;
use error::ModuleError;
pub(crate) use error::ScraperError;
use time::OffsetDateTime;
pub(crate) use types::UserInResponse;
pub(super) use util::RequestBuilderExt;

use crate::{
    contracts::{ContractError, Contracts},
    entities::{Machine, MachineId, MachineSales, MachineState},
    outbound::official::cache::UnicumApiCache,
};
use tokio::time::{Duration as TokioDuration, sleep};

use log::info;
use reqwest::Client;

pub static TOKEN_COOKIE_PREFIX: &str = "nvmc_login=";

#[derive(Debug, Clone)]
pub struct UnicumApi {
    pub(super) http_client: Client,
    pub(super) username: String,
    pub(super) password: String,

    cache: UnicumApiCache,
}

impl UnicumApi {
    pub fn new(username: String, password: String) -> Self {
        Self {
            http_client: Client::new(),
            username,
            password,
            cache: UnicumApiCache::default(),
        }
    }

    pub(super) fn set_token(&mut self, token: String) {
        info!("Setting a new Unicum API token: {}", token);
        self.cache.token.set(token);
    }

    pub(super) async fn get_token(&mut self) -> Result<String, ModuleError> {
        match self.cache.token.get() {
            Some(token) => return Ok(token.to_string()),
            None => loop {
                match self.try_login().await {
                    Err(ModuleError::RetryLogin) => {
                        info!("API busy, retrying in 200ms");
                        sleep(TokioDuration::from_millis(200)).await;
                    }
                    Ok(token) => {
                        self.set_token(token.clone());
                        return Ok(token);
                    }
                    Err(error) => return Err(error),
                }
            },
        }
    }
}

#[async_trait]
impl Contracts for UnicumApi {
    async fn get_machines(&mut self, use_cache: bool) -> Result<Vec<Machine>, ContractError> {
        self.get_machines_upstream(use_cache)
            .await
            .map_err(Into::into)
    }
    async fn get_state(
        &mut self,
        machine_id: MachineId,
        use_cache: bool,
    ) -> Result<MachineState, ContractError> {
        self.get_state_upstream(machine_id, use_cache)
            .await
            .map_err(Into::into)
    }
    async fn set_state(
        &mut self,
        machine_id: MachineId,
        state: MachineState,
    ) -> Result<(), ContractError> {
        self.set_state_upstream(machine_id, state)
            .await
            .map_err(Into::into)
    }

    async fn get_sales(
        &mut self,
        machine_id: MachineId,
        since: i64,
        until: i64,
    ) -> Result<MachineSales, ContractError> {
        let since_date = OffsetDateTime::from_unix_timestamp(since)
            .map_err(|error| ContractError::Parse {
                cause: error.to_string(),
            })?
            .date();
        let until_date = OffsetDateTime::from_unix_timestamp(until)
            .map_err(|error| ContractError::Parse {
                cause: error.to_string(),
            })?
            .date();
        self.get_sales_upstream(machine_id, since_date, until_date)
            .await
            .map_err(Into::into)
    }
}
