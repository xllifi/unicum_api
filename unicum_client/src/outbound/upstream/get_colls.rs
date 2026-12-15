use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    entities::MachineId,
    outbound::{ModuleError, UnicumApi, User, upstream::COLL_LIST_ROUTE},
};

impl UnicumApi {
    pub(crate) async fn get_encashments_and_bm(
        &self,
        machine_id: MachineId,
        count: u8,
    ) -> Result<EncashmentsAndBookmark, ModuleError> {
        let req = CollListRequest {
            machineguid: machine_id.to_string(),
            collcount: count,
            timestamp: OffsetDateTime::now_utc(),
        };
        let res = self
            .send_authenticated(|client| client.post(COLL_LIST_ROUTE).json(&req))
            .await?;

        let json: CollListResponse = res.json().await?;

        self.set_token(json.user.token).await;

        let hex = Self::convert_machine_bookmark_to_hex(json.bookmark)?;
        Ok(EncashmentsAndBookmark {
            hex_bookmark: hex,
            encashments: json.encashments,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct CollListRequest {
    pub machineguid: String,
    pub collcount: u8,
    #[serde(rename = "date", with = "time::serde::rfc3339")]
    pub timestamp: OffsetDateTime,
}

#[derive(Debug, Serialize, Deserialize)]
struct CollListResponse {
    pub user: User,
    #[serde(rename = "bm")]
    pub bookmark: String,
    #[serde(rename = "collections")]
    pub encashments: Vec<Encashment>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Encashment {
    #[serde(rename = "collection")]
    pub id: String,
    #[serde(rename = "startstime", default, with = "time::serde::rfc3339::option")]
    pub start_time: Option<OffsetDateTime>,
    #[serde(default)]
    pub closed: Option<bool>,
}

pub struct EncashmentsAndBookmark {
    pub encashments: Vec<Encashment>,
    pub hex_bookmark: String,
}
