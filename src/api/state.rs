use axum::{Json, extract::State};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::{
    api::{ApiError, AppState}, contracts::Contracts, entities::{MachineId, MachineState},
};

#[derive(Debug, Serialize, Deserialize)]
pub struct GetStateRequest {
    pub machine_id: MachineId,
    pub use_cache: bool,
}

pub async fn get(
    State(state): State<AppState>,
    Json(request): Json<GetStateRequest>,
) -> Result<Json<MachineState>, ApiError> {
    let machine_state = state
        .unicum
        .lock()
        .await
        .get_state(request.machine_id, request.use_cache)
        .await?;

    Ok(Json(machine_state))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SetStateRequest {
    pub machine_id: MachineId,
    pub machine_state: MachineState,
}

pub async fn set(
    State(state): State<AppState>,
    Json(request): Json<SetStateRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .unicum
        .lock()
        .await
        .set_state(request.machine_id, request.machine_state)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
