use thiserror::Error;

use crate::model::User;

mod postgres;

#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("missing database URL scheme")]
    MissingScheme,

    #[error("unsupported database URL scheme: {scheme:?}")]
    UnsupportedScheme { scheme: String },

    #[error("postgres error: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("invalid stored user data: {0}")]
    InvalidData(String),
}

#[derive(Clone)]
pub enum Database {
    Postgres(postgres::PostgresDb),
}

impl Database {
    pub async fn connect(url: &str) -> Result<Self, DatabaseError> {
        match url.split_once("://").map(|(scheme, _)| scheme) {
            Some("postgres" | "postgresql") => {
                Ok(Self::Postgres(postgres::PostgresDb::connect(url).await?))
            }
            Some(scheme) => Err(DatabaseError::UnsupportedScheme {
                scheme: scheme.to_owned(),
            }),
            None => Err(DatabaseError::MissingScheme),
        }
    }

    pub async fn find_user(&self, username: &str) -> Result<Option<User>, DatabaseError> {
        match self {
            Self::Postgres(db) => db.find_user(username).await,
        }
    }

    pub async fn find_user_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<User>, DatabaseError> {
        match self {
            Self::Postgres(db) => db.find_user_by_token_hash(token_hash).await,
        }
    }

    pub async fn upsert_user(&self, user: &User) -> Result<(), DatabaseError> {
        match self {
            Self::Postgres(db) => db.upsert_user(user).await,
        }
    }

    pub async fn delete_user(&self, username: &str) -> Result<bool, DatabaseError> {
        match self {
            Self::Postgres(db) => db.delete_user(username).await,
        }
    }
}
