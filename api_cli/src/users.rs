use std::process::exit;

use argon2::{
    Argon2, PasswordHasher,
    password_hash::{SaltString, rand_core::OsRng},
};
use inquire::{Confirm, MultiSelect, Text};
use log::{error, info, warn};

use super::Database;
use crate::model::{Permissions, User};

pub async fn add_user(database: &Database, username: Option<String>) {
    let username = username.unwrap_or_else(|| {
        Text::new("Username").prompt().unwrap_or_else(|error| {
            error!("Failed to read username: {error}");
            exit(2);
        })
    });
    let existing = match self.find_user(&username).await {
        Ok(user) => user,
        Err(error) => {
            error!("Failed to look up user {username}: {error}");
            exit(2);
        }
    };

    if existing.is_some() {
        warn!("User exists; updating it. Press ESC to keep each existing value.");
    }

    let password = Text::new("Password")
        .prompt_skippable()
        .unwrap_or_else(|error| {
            error!("Failed to read password: {error}");
            exit(2);
        });
    let password_hash = match password {
        Some(password) => hash_password(&password).unwrap_or_else(|error| {
            error!("Failed to hash password: {error}");
            exit(2);
        }),
        None => existing
            .as_ref()
            .map(|user| user.password_hash.clone())
            .unwrap_or_else(|| {
                error!("Please provide a password.");
                exit(2);
            }),
    };

    let permissions = {
        let selected = MultiSelect::new("Permissions", Permissions::all().iter().collect())
            .prompt_skippable()
            .unwrap_or_else(|error| {
                error!("Failed to read permissions: {error}");
                exit(2);
            });

        match selected {
            Some(values) => values
                .into_iter()
                .fold(Permissions::empty(), |permissions, value| {
                    permissions | value
                }),
            None => existing
                .map(|user| user.permissions)
                .unwrap_or(Permissions::empty()),
        }
    };
    let confirmed = Confirm::new("Confirm user creation with the above settings")
        .prompt()
        .unwrap_or_else(|error| {
            error!("Failed to read confirmation: {error}");
            exit(2);
        });

    if !confirmed {
        info!("Cancelled.");
        return;
    }

    let user = User {
        username,
        password_hash,
        permissions,
    };
    match self.upsert_user(&user).await {
        Ok(_) => info!("User added successfully!"),
        Err(error) => error!("Failed to add user: {error}"),
    }
}

pub async fn del_user(database: &Database, username: Option<String>) {
    let username = prompt_username(username);
    let confirmed = Confirm::new("Are you sure you want to delete the user?")
        .prompt()
        .unwrap_or_else(|error| {
            error!("Failed to read confirmation: {error}");
            exit(2);
        });

    if !confirmed {
        info!("Cancelled.");
        return;
    }

    match self.delete_user(&username).await {
        Ok(false) => warn!("User {username} does not exist."),
        Ok(true) => info!("User deleted successfully!"),
        Err(error) => error!("Failed to delete user: {error}"),
    }
}

fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}
