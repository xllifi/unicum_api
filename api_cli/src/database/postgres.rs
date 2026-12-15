use sqlx::{PgPool, postgres::PgPoolOptions};

use super::DatabaseError;
use crate::model::{Permissions, User};

#[derive(sqlx::FromRow)]
struct UserRow {
    username: String,
    token_hash: String,
    permissions: i32,
}

impl TryFrom<UserRow> for User {
    type Error = DatabaseError;

    fn try_from(row: UserRow) -> Result<Self, Self::Error> {
        let permissions =
            Permissions::try_from(row.permissions).map_err(DatabaseError::InvalidData)?;
        Ok(Self {
            username: row.username,
            token_hash: row.token_hash,
            permissions,
        })
    }
}

#[derive(Clone)]
pub struct PostgresDb {
    pool: PgPool,
}

impl PostgresDb {
    pub async fn connect(postgres_url: &str) -> Result<Self, DatabaseError> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(postgres_url)
            .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS users (
                username TEXT NOT NULL PRIMARY KEY,
                token_hash TEXT NOT NULL UNIQUE,
                permissions INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    pub async fn find_user(&self, username: &str) -> Result<Option<User>, DatabaseError> {
        let row: Option<UserRow> = sqlx::query_as(
            "SELECT username, token_hash, permissions
             FROM users
             WHERE username = $1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        row.map(User::try_from).transpose()
    }

    pub async fn find_user_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<User>, DatabaseError> {
        let row: Option<UserRow> = sqlx::query_as(
            "SELECT username, token_hash, permissions
             FROM users
             WHERE token_hash = $1",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        row.map(User::try_from).transpose()
    }

    pub async fn upsert_user(&self, user: &User) -> Result<(), DatabaseError> {
        sqlx::query(
            "INSERT INTO users (username, token_hash, permissions)
             VALUES ($1, $2, $3)
             ON CONFLICT (username) DO UPDATE
             SET token_hash = EXCLUDED.token_hash,
                 permissions = EXCLUDED.permissions",
        )
        .bind(&user.username)
        .bind(&user.token_hash)
        .bind(i32::from(user.permissions))
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn delete_user(&self, username: &str) -> Result<bool, DatabaseError> {
        let result = sqlx::query("DELETE FROM users WHERE username = $1")
            .bind(username)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }
}
