use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState, auth::RequirePermissions, model::Permissions};
use unicum_client::{
    contracts::Contracts,
    entities::{Date, MachineId, MachineSales},
};

#[derive(Debug, Serialize, Deserialize)]
pub struct GetSalesRequest {
    pub machine_id: MachineId,
    pub since: Date,
    pub until: Date,
}

pub async fn get(
    _auth: RequirePermissions<{ Permissions::SALES_READ.bits() }>,
    State(state): State<AppState>,
    Json(request): Json<GetSalesRequest>,
) -> Result<Json<MachineSales>, ApiError> {
    let sales = state
        .unicum
        .lock()
        .await
        .get_sales(request.machine_id, request.since, request.until)
        .await?;

    Ok(Json(sales))
}
