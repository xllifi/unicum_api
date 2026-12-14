use axum::http::StatusCode;
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState, auth::RequirePermissions, model::Permissions};
use unicum_client::contracts::Contracts;
use unicum_client::entities::{MachineId, MachineState};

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
    _auth: RequirePermissions<{ Permissions::STOCK_WRITE.bits() }>,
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
