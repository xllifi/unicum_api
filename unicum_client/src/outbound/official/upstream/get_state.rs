use serde::{Deserialize, Serialize};

use crate::outbound::official::upstream::CURSTATE_ROUTE;
use crate::outbound::official::{
    ModuleError, RequestBuilderExt, UnicumApi, UserInResponse, scraper::to_digit_next,
};
use crate::{
    entities::{MachineId, MachineState, MachineStateEntry, Product},
    outbound::official::types::UpstreamProduct,
};

#[derive(Debug, Serialize, Deserialize)]
struct CurstateRequest {
    pub machineguid: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct CurstateResponse {
    pub user: UserInResponse,
    pub products: Vec<UpstreamProduct>,
}

impl UnicumApi {
    pub(in crate::outbound::official) async fn get_state_upstream(
        &mut self,
        machine_id: MachineId,
        use_cache: bool,
    ) -> Result<MachineState, ModuleError> {
        if use_cache && let Some(state_cache) = self.cache.get_state_cache(machine_id) {
            return Ok(state_cache.clone());
        }

        let req = CurstateRequest {
            machineguid: machine_id.to_string(),
        };

        #[rustfmt::skip]
        let resp = self.http_client
            .post(CURSTATE_ROUTE)
            .json(&req)
            .add_token_cookie(self.get_token().await?)
            .send_checked().await?;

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
        self.set_token(resp_json.user.token);
        self.cache
            .set_state_cache(machine_id, machine_state.clone());

        Ok(machine_state)
    }
}
