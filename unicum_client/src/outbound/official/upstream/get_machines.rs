use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    entities::Machine,
    outbound::official::{
        ModuleError, RequestBuilderExt, UnicumApi, UserInResponse, upstream::GET_MACHINES_ROUTE,
    },
};

impl UnicumApi {
    pub(crate) async fn get_machines_upstream(
        &mut self,
        use_cache: bool,
    ) -> Result<Vec<Machine>, ModuleError> {
        if use_cache && let Some(machines_list_cache) = self.cache.machines_list_cache.get() {
            return Ok(machines_list_cache.clone());
        }

        let resp = self
            .http_client
            .post(GET_MACHINES_ROUTE)
            .add_token_cookie(self.get_token().await?)
            .send_checked()
            .await?;

        let resp_text = resp.text().await?;
        let resp_json: GetMachinesResponse = serde_json::from_str(&resp_text)?;

        let machines_list: Vec<Machine> = resp_json
            .machines
            .into_iter()
            .map(|x| Machine {
                guid: x.guid,
                comment: x.comment,
            })
            .collect();

        self.set_token(resp_json.user.token);
        self.cache.machines_list_cache.set(machines_list.clone());

        Ok(machines_list)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct GetMachinesResponse {
    pub machines: Vec<UpstreamMachine>,
    pub user: UserInResponse,
}

#[derive(Debug, Serialize, Deserialize)]
struct UpstreamMachine {
    pub guid: Uuid,
    pub comment: String,
}
