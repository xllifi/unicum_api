use reqwest::{RequestBuilder, Response};

use crate::outbound::official::TOKEN_COOKIE_PREFIX;

use super::ModuleError;

pub(crate) trait RequestBuilderExt {
    fn add_token_cookie(self, token: String) -> Self;

    async fn send_checked(self) -> Result<Response, ModuleError>;
}

impl RequestBuilderExt for RequestBuilder {
    fn add_token_cookie(self, token: String) -> Self {
        self.header("Cookie", format!("{TOKEN_COOKIE_PREFIX}{token}"))
    }

    async fn send_checked(self) -> Result<Response, ModuleError> {
        let response = self.send().await?;
        let status = response.status();
        if status.is_success() {
            Ok(response)
        } else {
            Err(ModuleError::HttpStatus { status })
        }
    }
}

pub(crate) trait ResponseExt {
    fn get_token_from_cookie(&self) -> Result<String, ModuleError>;
}

impl ResponseExt for Response {
    fn get_token_from_cookie(&self) -> Result<String, ModuleError> {
        let token_cookie_header = self
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|hv| hv.to_str().ok())
            .find(|x| x.contains(TOKEN_COOKIE_PREFIX));
        if let Some(val) = token_cookie_header {
            let start_idx = val //
                .find(TOKEN_COOKIE_PREFIX)
                .ok_or(ModuleError::ExtractTokenFromCookieError {
                    cause: format!("The found header should include {TOKEN_COOKIE_PREFIX}"),
                })?
                + TOKEN_COOKIE_PREFIX.len();
            let end_idx = val
                .find(";")
                .ok_or(ModuleError::ExtractTokenFromCookieError {
                    cause: "response's `set-cookie` header is invalid - missing ';'".into(),
                })?;

            Ok(val[start_idx..end_idx].to_string())
        } else {
            Err(ModuleError::ExtractTokenFromCookieError {
                cause: format!("Missing `set-cookie` with {TOKEN_COOKIE_PREFIX} cookie"),
            })
        }
    }
}
