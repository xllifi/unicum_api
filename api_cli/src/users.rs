use std::process::exit;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use image::Luma;
use inquire::{Confirm, MultiSelect, Text};
use log::{error, info, warn};
use qrcode::{QrCode, render::unicode};
use url::Url;

use super::Database;
use crate::{
    auth::hash_token,
    model::{Permissions, User},
};

const TOKEN_BYTES: usize = 32;
const QR_MODULE_SIZE: u32 = 8;

fn prompt_username(username: Option<String>) -> String {
    username.unwrap_or_else(|| {
        Text::new("Username").prompt().unwrap_or_else(|error| {
            error!("Failed to read username: {error}");
            exit(2);
        })
    })
}

fn generate_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn build_auth_uri(base_url: &str, token: &str) -> Result<String, url::ParseError> {
    let uri = Url::parse_with_params("uapi://auth", &[("url", base_url), ("token", token)])?;
    Ok(uri.into())
}

fn save_qr_png(code: &QrCode, path: &str) -> Result<(), image::ImageError> {
    code.render::<Luma<u8>>()
        .quiet_zone(true)
        .module_dimensions(QR_MODULE_SIZE, QR_MODULE_SIZE)
        .build()
        .save(path)
}

fn output_new_token(username: &str, token: &str) {
    println!("Token: {token}");

    let base_url = Text::new("Base URL (press ESC to skip QR)")
        .prompt_skippable()
        .unwrap_or_else(|error| {
            error!("Failed to read base URL: {error}");
            exit(2);
        });

    let Some(base_url) = base_url.map(|value| value.trim().to_owned()) else {
        return;
    };
    if base_url.is_empty() {
        return;
    }

    let uri = match build_auth_uri(&base_url, token) {
        Ok(uri) => uri,
        Err(error) => {
            error!("Failed to build auth URI: {error}");
            return;
        }
    };

    let code = match QrCode::new(uri.as_bytes()) {
        Ok(code) => code,
        Err(error) => {
            error!("Failed to generate QR code: {error}");
            return;
        }
    };

    let terminal_qr = code
        .render::<unicode::Dense1x2>()
        .quiet_zone(true)
        .build();
    println!("\n{terminal_qr}\n");

    let default_path = format!("{username}.png");
    let output_path = Text::new("QR PNG output path (press ESC to skip)")
        .with_default(&default_path)
        .prompt_skippable()
        .unwrap_or_else(|error| {
            error!("Failed to read output path: {error}");
            exit(2);
        });

    if let Some(path) = output_path.map(|value| value.trim().to_owned())
        && !path.is_empty()
    {
        match save_qr_png(&code, &path) {
            Ok(()) => info!("Saved QR code to {path}"),
            Err(error) => error!("Failed to save QR code to {path}: {error}"),
        }
    }
}

pub async fn add_user(database: &Database, username: Option<String>) {
    let username = prompt_username(username);
    let existing = match database.find_user(&username).await {
        Ok(user) => user,
        Err(error) => {
            error!("Failed to look up user {username}: {error}");
            exit(2);
        }
    };

    if existing.is_some() {
        warn!("User exists; updating permissions. Press ESC to keep existing permissions.");
    }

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
                .as_ref()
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

    let (token_hash, generated_token) = match existing {
        Some(existing_user) => (existing_user.token_hash, None),
        None => {
            let token = generate_token().unwrap_or_else(|error| {
                error!("Failed to generate token: {error}");
                exit(2);
            });
            let hash = hash_token(&token);
            (hash, Some(token))
        }
    };

    let user = User {
        username: username.clone(),
        token_hash,
        permissions,
    };
    match database.upsert_user(&user).await {
        Ok(_) => {
            if let Some(token) = generated_token {
                info!("User added successfully!");
                output_new_token(&username, &token);
            } else {
                info!("User updated successfully!");
            }
        }
        Err(error) => error!("Failed to save user: {error}"),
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

    match database.delete_user(&username).await {
        Ok(false) => warn!("User {username} does not exist."),
        Ok(true) => info!("User deleted successfully!"),
        Err(error) => error!("Failed to delete user: {error}"),
    }
}
