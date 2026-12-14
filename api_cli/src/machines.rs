use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState};
use unicum_client::entities::Machine;

fn default_use_cache() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GetMachinesQuery {
    #[serde(default = "default_use_cache")]
    pub use_cache: bool,
}

pub async fn get(
    State(state): State<AppState>,
    Query(query): Query<GetMachinesQuery>,
) -> Result<Json<Vec<Machine>>, ApiError> {
    let machines = state.unicum.get_machines(query.use_cache).await?;

    Ok(Json(machines))
}
