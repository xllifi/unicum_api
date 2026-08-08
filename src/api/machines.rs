use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};

use crate::{
    api::{ApiError, AppState},
    contracts::Contracts,
    entities::Machine,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct GetMachinesRequest {
    pub use_cache: bool,
}
impl Default for GetMachinesRequest {
    fn default() -> Self {
        Self { use_cache: true }
    }
}

pub async fn get(
    State(state): State<AppState>,
    request: Option<Json<GetMachinesRequest>>,
) -> Result<Json<Vec<Machine>>, ApiError> {
    let request = if let Some(Json(request)) = request {
        request
    } else {
        GetMachinesRequest::default()
    };
    let machines = state
        .unicum
        .lock()
        .await
        .get_machines(request.use_cache)
        .await?;

    Ok(Json(machines))
}
