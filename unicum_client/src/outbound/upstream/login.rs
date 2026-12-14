use log::{error, info};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::outbound::{ModuleError, UnicumApi, upstream::LOGIN_ROUTE};

#[derive(Debug, Serialize, Deserialize)]
struct LoginRequest<'a> {
    #[serde(rename = "login")]
    username: &'a str,
    password: &'a str,
}

#[derive(Debug, Serialize, Deserialize)]
struct LoginResponse {
    token: String,
}

impl UnicumApi {
    pub(in crate::outbound) async fn try_login(&self) -> Result<String, ModuleError> {
        let req = LoginRequest {
            username: &self.username,
            password: &self.password,
        };
        info!("Authenticating with Unicum as {}", req.username);
        let response = self.http_client.post(LOGIN_ROUTE).json(&req).send().await?;

        let status = response.status();
        if !status.is_success() {
            error!("(UnicumApi::try_login) Error with status: {status:?}");
            if status == StatusCode::CONFLICT {
                return Err(ModuleError::RetryLogin);
            }
            return Err(ModuleError::HttpStatus { status });
        }

        let res: LoginResponse = response.json().await?;

        Ok(res.token)
    }
}
