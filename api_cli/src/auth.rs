use std::fmt::Write;

use axum::http::header;
use axum::{
    extract::{FromRequestParts, Request, State},
    http::request::Parts,
    middleware::Next,
    response::Response,
};
use log::{error, info, warn};
use sha2::{Digest, Sha256};

use crate::{
    ApiError,
    model::{Permissions, User},
};

const BEARER_PREFIX: &str = "Bearer ";

pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn extract_bearer_token(request: &Request) -> Result<&str, ApiError> {
    let header = request
        .headers()
        .get(header::AUTHORIZATION)
        .ok_or(ApiError::Unauthorized)?
        .to_str()
        .map_err(|_| ApiError::bad_request("invalid authorization header"))?;

    let token = header
        .strip_prefix(BEARER_PREFIX)
        .ok_or(ApiError::bad_request(
            "authorization must use Bearer authentication",
        ))?;

    if token.is_empty() {
        return Err(ApiError::bad_request("bearer token must not be empty"));
    }

    Ok(token)
}

pub struct RequirePermissions<const REQUIRED_BITS: u32>;

impl<S, const REQUIRED_BITS: u32> FromRequestParts<S> for RequirePermissions<REQUIRED_BITS>
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let user = parts
            .extensions
            .get::<User>()
            .ok_or(ApiError::Unauthorized)?;
        let required = Permissions::from_bits_truncate(REQUIRED_BITS);

        if user.permissions.contains(required) {
            Ok(Self)
        } else {
            Err(ApiError::Forbidden)
        }
    }
}

pub async fn require_auth(
    State(state): State<crate::AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = extract_bearer_token(&request)?;
    let token_hash = hash_token(token);
    let user = state
        .database
        .find_user_by_token_hash(&token_hash)
        .await
        .map_err(|error| {
            error!("Token lookup failed: {error}");
            ApiError::Internal
        })?
        .ok_or_else(|| {
            warn!("Authentication failed for unknown token");
            ApiError::Unauthorized
        })?;

    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

pub async fn request_logger(request: Request, next: Next) -> Response {
    info!("Got a request for {}", request.uri());
    next.run(request).await
}

#[cfg(test)]
mod tests {
    mod extract_bearer_token {
        use axum::{
            body::Body,
            extract::Request,
            http::{HeaderValue, header::AUTHORIZATION},
        };

        use crate::{ApiError, auth::extract_bearer_token};

        fn request_with_authorization(value: &str) -> Request {
            Request::builder()
                .header(AUTHORIZATION, value)
                .body(Body::empty())
                .expect("request should be valid")
        }

        #[test]
        fn path_ok_bearer_token() {
            // Given
            let request = request_with_authorization("Bearer secret-token-value");

            // When
            let result = extract_bearer_token(&request);

            // Then
            assert!(result.is_ok());
            assert_eq!(
                "secret-token-value",
                result.expect("bearer token should extract")
            );
        }

        #[test]
        fn path_err_authorization_header_missing() {
            // Given
            let request = Request::new(Body::empty());

            // When
            let result = extract_bearer_token(&request);

            // Then
            assert!(result.is_err());
            assert!(matches!(result, Err(ApiError::Unauthorized)));
        }

        #[test]
        fn path_err_authorization_header_is_not_text() {
            // Given
            let request = Request::builder()
                .header(
                    AUTHORIZATION,
                    HeaderValue::from_bytes(&[0x80]).expect("header should accept an opaque value"),
                )
                .body(Body::empty())
                .expect("request should be valid");

            // When
            let result = extract_bearer_token(&request);

            // Then
            assert!(result.is_err());
            match result.expect_err("non-text header should fail") {
                ApiError::BadRequest { message } => {
                    assert_eq!("invalid authorization header", message);
                }
                error => panic!("expected BadRequest, got {error:?}"),
            }
        }

        #[test]
        fn path_err_authentication_scheme_is_not_bearer() {
            // Given
            let request = request_with_authorization("Basic dXNlcjpwYXNz");

            // When
            let result = extract_bearer_token(&request);

            // Then
            assert!(result.is_err());
            match result.expect_err("non-Bearer scheme should fail") {
                ApiError::BadRequest { message } => {
                    assert_eq!("authorization must use Bearer authentication", message);
                }
                error => panic!("expected BadRequest, got {error:?}"),
            }
        }

        #[test]
        fn path_err_bearer_token_is_empty() {
            // Given
            let request = request_with_authorization("Bearer ");

            // When
            let result = extract_bearer_token(&request);

            // Then
            assert!(result.is_err());
            match result.expect_err("empty bearer token should fail") {
                ApiError::BadRequest { message } => {
                    assert_eq!("bearer token must not be empty", message);
                }
                error => panic!("expected BadRequest, got {error:?}"),
            }
        }
    }

    mod require_permissions {
        use axum::{
            body::Body,
            extract::FromRequestParts,
            http::{Request, request::Parts},
        };

        use crate::{
            ApiError,
            auth::RequirePermissions,
            model::{Permissions, User},
        };

        fn request_parts(user: Option<User>) -> Parts {
            let mut request = Request::new(Body::empty());
            if let Some(user) = user {
                request.extensions_mut().insert(user);
            }
            request.into_parts().0
        }

        fn user_with_permissions(permissions: Permissions) -> User {
            User {
                username: "test".into(),
                token_hash: "hash".into(),
                permissions,
            }
        }

        #[tokio::test]
        async fn path_ok_user_has_required_permission() {
            // Given
            let user = user_with_permissions(Permissions::STOCK_READ | Permissions::SALES_READ);
            let mut parts = request_parts(Some(user));

            // When
            let result =
                RequirePermissions::<{ Permissions::STOCK_READ.bits() }>::from_request_parts(
                    &mut parts,
                    &(),
                )
                .await;

            // Then
            assert!(result.is_ok());
        }

        #[tokio::test]
        async fn path_ok_no_permissions_are_required() {
            // Given
            let user = user_with_permissions(Permissions::empty());
            let mut parts = request_parts(Some(user));

            // When
            let result = RequirePermissions::<0>::from_request_parts(&mut parts, &()).await;

            // Then
            assert!(result.is_ok());
        }

        #[tokio::test]
        async fn path_err_user_is_missing() {
            // Given
            let mut parts = request_parts(None);

            // When
            let result =
                RequirePermissions::<{ Permissions::STOCK_READ.bits() }>::from_request_parts(
                    &mut parts,
                    &(),
                )
                .await;

            // Then
            assert!(result.is_err());
            assert!(matches!(result, Err(ApiError::Unauthorized)));
        }

        #[tokio::test]
        async fn path_err_user_lacks_required_permission() {
            // Given
            let user = user_with_permissions(Permissions::SALES_READ);
            let mut parts = request_parts(Some(user));

            // When
            let result =
                RequirePermissions::<{ Permissions::STOCK_READ.bits() }>::from_request_parts(
                    &mut parts,
                    &(),
                )
                .await;

            // Then
            assert!(result.is_err());
            assert!(matches!(result, Err(ApiError::Forbidden)));
        }

        #[tokio::test]
        async fn path_err_user_has_only_some_required_permissions() {
            // Given
            let user = user_with_permissions(Permissions::STOCK_READ);
            let mut parts = request_parts(Some(user));
            const REQUIRED: u32 = Permissions::STOCK_READ.bits() | Permissions::STOCK_WRITE.bits();

            // When
            let result = RequirePermissions::<REQUIRED>::from_request_parts(&mut parts, &()).await;

            // Then
            assert!(result.is_err());
            assert!(matches!(result, Err(ApiError::Forbidden)));
        }
    }

    mod hash_token {
        use crate::auth::hash_token;

        #[test]
        fn path_ok_hashes_known_token() {
            // Given
            let token = "test";

            // When
            let result = hash_token(token);

            // Then
            assert_eq!(
                "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
                result
            );
        }

        #[test]
        fn anxiety_different_tokens_produce_different_hashes() {
            // Given
            let first = "token-one";
            let second = "token-two";

            // When
            let first_hash = hash_token(first);
            let second_hash = hash_token(second);

            // Then
            assert_ne!(first_hash, second_hash);
            assert_eq!(64, first_hash.len());
            assert_eq!(64, second_hash.len());
        }
    }
}
