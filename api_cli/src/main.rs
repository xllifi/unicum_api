use std::{net::Ipv4Addr, process::exit, sync::Arc};

use crate::{
    auth::{request_logger, require_auth},
    users::{add_user, del_user},
};
use axum::{
    Router, middleware,
    routing::{get, patch, post},
};

use clap::{Parser, Subcommand};
use log::{error, info};
use tokio::sync::Semaphore;

use crate::database::Database;
use unicum_client::{contracts::Contracts, outbound::UnicumApi};

mod auth;
mod config;
mod database;
mod error;
mod logging;
mod machines;
mod model;
mod sales;
mod state;
mod users;

use error::ApiError;

/// A convenient wrapper for Unicum's API
#[derive(Parser)]
#[command(name = "unicum_api")]
#[command(author = "xllifi <xllifi@kitten.red>")]
#[command(version = "1.0")]
#[command(about = "A convenient wrapper for Unicum's API", long_about = None)]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,

    /// The subcommands available in this tool
    #[command(subcommand)]
    command: Commands,
}
#[derive(Subcommand)]
enum Commands {
    /// Starts an API server.
    Serve {
        /// Port number to listen on
        #[arg(short, long, default_value_t = 3000)]
        port: u16,
        /// IP address to listen on
        #[arg(short, long, default_value_t = Ipv4Addr::new(127, 0, 0, 1))]
        ip: Ipv4Addr,
    },
    /// Add a user
    Useradd { username: Option<String> },
    /// Delete a user
    Userdel { username: Option<String> },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    if let Err(error) = logging::setup(cli.verbose).apply() {
        eprintln!("Failed to initialize logger: {error}");
        exit(2);
    }

    if let Err(error) = dotenvy::dotenv() {
        if error.not_found() {
            info!("No .env file found; using process environment");
        } else {
            error!("Failed to load .env file: {error}");
            exit(2);
        }
    }

    let database_url = config::database_url().unwrap_or_else(|error| {
        error!("{error}");
        exit(2);
    });
    let database = match Database::connect(&database_url).await {
        Ok(database) => database,
        Err(error) => {
            error!("Failed to initialize database: {error}");
            exit(2);
        }
    };

    match cli.command {
        Commands::Serve { port, ip } => {
            let username = config::unicum_username().unwrap_or_else(|error| {
                error!("{error}");
                exit(2);
            });
            let password = config::unicum_password().unwrap_or_else(|error| {
                error!("{error}");
                exit(2);
            });
            let unicum = UnicumApi::new(username, password);
            serve(port, ip, AppState::new(database, Arc::new(unicum))).await;
        }
        Commands::Useradd { username } => add_user(&database, username).await,
        Commands::Userdel { username } => del_user(&database, username).await,
    }
}

#[derive(Clone)]
pub struct AppState {
    pub database: Database,
    pub unicum: Arc<dyn Contracts>,
    pub password_checks: Arc<Semaphore>,
}

impl AppState {
    pub fn new(database: Database, unicum: Arc<dyn Contracts>) -> Self {
        let max_concurrent_checks = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Self {
            database,
            unicum,
            password_checks: Arc::new(Semaphore::new(max_concurrent_checks)),
        }
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/machines/{id}/sales", post(sales::get))
        .route("/machines/{id}/state", patch(state::set))
        .layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .route("/machines/{id}/state", get(state::get))
        .route("/machines", get(machines::get))
        .layer(middleware::from_fn(request_logger))
        .with_state(state)
}

pub async fn serve(port: u16, ip: Ipv4Addr, state: AppState) {
    let address = format!("{ip}:{port}");
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(error) => {
            error!("Failed to bind {address}: {error}");
            return;
        }
    };

    info!("Listening on {address}");
    if let Err(error) = axum::serve(listener, router(state)).await {
        error!("API server stopped: {error}");
    }
}
