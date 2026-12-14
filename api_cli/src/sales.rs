use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState, auth::RequirePermissions, model::Permissions};
use unicum_client::entities::{Date, MachineId, MachineSales};

#[derive(Debug, Serialize, Deserialize)]
pub struct GetSalesRequest {
    pub since: Date,
    pub until: Date,
}

pub async fn get(
    _auth: RequirePermissions<{ Permissions::SALES_READ.bits() }>,
    State(state): State<AppState>,
    Path(machine_id): Path<MachineId>,
    Json(request): Json<GetSalesRequest>,
) -> Result<Json<MachineSales>, ApiError> {
    let sales = state
        .unicum
        .get_sales(machine_id, request.since, request.until)
        .await?;

    Ok(Json(sales))
}
