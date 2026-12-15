// Url: https://online.unicum.ru/n/vmcloading.html?03<hex_machine_bm>
//
// Formdata:
// c<row><col> - how many left in the slot
// m - collection ID
// a - just has to be present (?). can be empty.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use log::debug;
use scraper::{Html, Selector};
use time::{Duration, OffsetDateTime};

use crate::entities::{EncashmentTarget, MachineId, MachineStateUpdate, MachineStateUpdateEntry};
use crate::outbound::cache::StateMapping;
use crate::outbound::scraper::{GetText, coordinate_to_row_and_col, parse_required_attr};
use crate::outbound::upstream::{SET_STATE_ROUTE, get_colls::Encashment};
use crate::outbound::{ModuleError, ScraperError, UnicumApi};

const RECENT_ENCASHMENT_WINDOW: Duration = Duration::minutes(10);
const NEXT_ENCASHMENT_ID: &str = "T";

static ROW_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("form > table tr:not(:first-child)").expect("static selector should be valid")
});
static COORDINATE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("td:first-child").expect("static selector should be valid"));
static INPUT_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("input").expect("static selector should be valid"));

impl UnicumApi {
    async fn fetch_state_mapping(
        &self,
        machine_id: MachineId,
        url: &str,
    ) -> Result<StateMapping, ModuleError> {
        let resp = self.send_authenticated(|client| client.get(url)).await?;
        let resp_html = resp.text().await?;
        let html = Html::parse_document(&resp_html);

        let mut state_mapping: StateMapping = HashMap::new();
        for row in html.select(&ROW_SELECTOR) {
            let coordinate = row
                .select(&COORDINATE_SELECTOR)
                .next()
                .map(|td| td.text_string())
                .unwrap_or_default();
            let (r, c) = coordinate_to_row_and_col(coordinate.trim())?;

            let input = row
                .select(&INPUT_SELECTOR)
                .next()
                .ok_or(ScraperError::MissingElement {
                    element: "input".into(),
                })?;
            let mapped_to = parse_required_attr(input, "name")?.to_owned();

            state_mapping.insert((r, c), mapped_to);
        }

        self.cache
            .set_state_mapping_cache(machine_id, state_mapping.clone());

        Ok(state_mapping)
    }

    pub(in crate::outbound) async fn set_state_upstream(
        &self,
        machine_id: MachineId,
        state: MachineStateUpdate,
    ) -> Result<EncashmentTarget, ModuleError> {
        reject_duplicate_slots(&state)?;

        let result = self.get_encashments_and_bm(machine_id, 1).await?;
        let target = choose_encashment(&result.encashments, OffsetDateTime::now_utc());
        let encashment_id = match &target {
            EncashmentTarget::Previous { id, .. } => id.clone(),
            EncashmentTarget::Next => NEXT_ENCASHMENT_ID.to_owned(),
        };

        let url = SET_STATE_ROUTE(result.hex_bookmark.clone());

        let mut req = 'req: {
            if let Some(cached) = self.cache.get_state_mapping_cache(machine_id)
                && let Ok(req) = build_state_form_request(&state, &cached)
            {
                break 'req req;
            }

            self.cache.invalidate_state_mapping_cache(&machine_id);
            let fresh = self.fetch_state_mapping(machine_id, &url).await?;
            build_state_form_request(&state, &fresh)?
        };
        req.insert("m".into(), encashment_id);
        req.insert("a".into(), String::new());

        debug!(
            "Setting state for bookmark {} with {req:?}",
            result.hex_bookmark
        );

        let response = self
            .send_authenticated(|client| client.post(&url).form(&req))
            .await?;
        response.text().await?;
        self.cache.invalidate_state_cache(&machine_id);

        Ok(target)
    }
}

fn choose_encashment(encashments: &[Encashment], now: OffsetDateTime) -> EncashmentTarget {
    if let Some(latest) = encashments.first()
        && latest.closed == Some(false)
        && let Some(start_time) = latest.start_time
        && now - start_time <= RECENT_ENCASHMENT_WINDOW
    {
        return EncashmentTarget::Previous {
            id: latest.id.clone(),
            encashed_at: start_time.unix_timestamp(),
        };
    }

    EncashmentTarget::Next
}

fn reject_duplicate_slots(state: &[MachineStateUpdateEntry]) -> Result<(), ModuleError> {
    let mut seen = HashSet::with_capacity(state.len());
    for entry in state {
        if !seen.insert((entry.row, entry.col)) {
            return Err(ModuleError::InvalidInput {
                cause: format!("Duplicate entry for row{} col{}", entry.row, entry.col),
            });
        }
    }
    Ok(())
}

fn build_state_form_request(
    state: &[MachineStateUpdateEntry],
    mapping: &StateMapping,
) -> Result<HashMap<String, String>, ModuleError> {
    let mut req = HashMap::with_capacity(state.len() + 2);
    for entry in state {
        let mapped_to = mapping
            .get(&(entry.row, entry.col))
            .ok_or_else(|| ModuleError::InvalidInput {
                cause: format!("Missing mapping for row{} col{}", entry.row, entry.col),
            })?
            .clone();
        req.insert(mapped_to, entry.cur.to_string());
    }
    Ok(req)
}
