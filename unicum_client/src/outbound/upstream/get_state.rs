use serde::{Deserialize, Serialize};

use crate::entities::{MachineId, MachineState, MachineStateEntry, Product};
use crate::outbound::model::product::UpstreamProduct;
use crate::outbound::upstream::CURSTATE_ROUTE;
use crate::outbound::{ModuleError, UnicumApi, User, scraper::to_digit_next};

#[derive(Debug, Serialize, Deserialize)]
struct CurstateRequest {
    pub machineguid: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct CurstateResponse {
    pub user: User,
    pub products: Vec<UpstreamProduct>,
}

impl UnicumApi {
    pub(in crate::outbound) async fn get_state_upstream(
        &self,
        machine_id: MachineId,
        use_cache: bool,
    ) -> Result<MachineState, ModuleError> {
        if use_cache && let Some(state_cache) = self.cache.get_state_cache(machine_id) {
            return Ok(state_cache);
        }

        let req = CurstateRequest {
            machineguid: machine_id.to_string(),
        };

        let resp = self
            .send_authenticated(|client| client.post(CURSTATE_ROUTE).json(&req))
            .await?;

        let resp_text = resp.text().await?;
        let resp_json: CurstateResponse = serde_json::from_str(&resp_text)?;

        let mut machine_state: MachineState = Vec::new();
        for product in resp_json.products {
            let UpstreamProduct::Snack(product) = product else {
                continue;
            };

            let mut chars = product.common.selection.chars();
            let row = to_digit_next(&mut chars, 16)? as u8;
            let col = to_digit_next(&mut chars, 16)? as u8;
            let price = product.common.price as f32 / 10.0_f32.powi(product.common.decimal as i32);

            machine_state.push(MachineStateEntry {
                product: Product::new(row, col, product.common.name),
                price,
                max: product.common.max,
                cur: product.common.level.unwrap_or(0),
            });
        }

        machine_state.sort_by(|a, b| {
            a.product
                .row
                .cmp(&b.product.row)
                .then(a.product.col.cmp(&b.product.col))
        });

        // Update caches
        self.set_token(resp_json.user.token).await;
        self.cache
            .set_state_cache(machine_id, machine_state.clone());
        if !use_cache {
            self.cache.invalidate_state_mapping_cache(&machine_id);
        }

        Ok(machine_state)
    }
}
