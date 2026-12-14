use axum::http::StatusCode;
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState, auth::RequirePermissions, model::Permissions};
use unicum_client::entities::{MachineId, MachineState, MachineStateUpdate};

fn default_use_cache() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GetStateQuery {
    #[serde(default = "default_use_cache")]
    pub use_cache: bool,
}

pub async fn get(
    State(state): State<AppState>,
    Path(machine_id): Path<MachineId>,
    Query(query): Query<GetStateQuery>,
) -> Result<Json<MachineState>, ApiError> {
    let machine_state = state.unicum.get_state(machine_id, query.use_cache).await?;

    Ok(Json(machine_state))
}

pub async fn set(
    _auth: RequirePermissions<{ Permissions::STOCK_WRITE.bits() }>,
    State(state): State<AppState>,
    Path(machine_id): Path<MachineId>,
    Json(machine_state): Json<MachineStateUpdate>,
) -> Result<StatusCode, ApiError> {
    state.unicum.set_state(machine_id, machine_state).await?;

    Ok(StatusCode::NO_CONTENT)
}
