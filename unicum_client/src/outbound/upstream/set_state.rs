// Url: https://online.unicum.ru/n/vmcloading.html?03<hex_machine_bm>
//
// Formdata:
// c<row><col> - how many left in the slot
// m - collection ID
// a - just has to be present (?). can be empty.

use std::{collections::HashMap, sync::LazyLock};

use log::debug;
use scraper::{Html, Selector};

use crate::entities::{MachineId, MachineState};
use crate::outbound::cache::StateMapping;
use crate::outbound::scraper::{GetText, coordinate_to_row_and_col, parse_required_attr};
use crate::outbound::upstream::SET_STATE_ROUTE;
use crate::outbound::{ModuleError, RequestBuilderExt, ScraperError, UnicumApi};

static ROW_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("form > table tr:not(:first-child)").expect("static selector should be valid")
});
static COORDINATE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("td:first-child").expect("static selector should be valid"));
static INPUT_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("input").expect("static selector should be valid"));

impl UnicumApi {
    pub(in crate::outbound) async fn set_state_upstream(
        &mut self,
        machine_id: MachineId,
        state: MachineState,
    ) -> Result<(), ModuleError> {
        let result = self.get_encashments_and_bm(machine_id, 1).await?;

        #[rustfmt::skip]
        let encashment_id = result.encashments.first()
            .ok_or(ScraperError::MissingElement {
                element: "encashment".into(),
            })?
            .id.clone();

        let url = SET_STATE_ROUTE(result.hex_bookmark.clone());

        // Get mappings
        let mapping = match self.cache.get_state_mapping_cache(machine_id) {
            Some(v) => v.clone(),
            None => {
                let resp = self
                    .http_client
                    .get(&url)
                    .add_token_cookie(self.get_token().await?)
                    .send_checked()
                    .await?;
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

                    let input =
                        row.select(&INPUT_SELECTOR)
                            .next()
                            .ok_or(ScraperError::MissingElement {
                                element: "input".into(),
                            })?;
                    let mapped_to = parse_required_attr(input, "name")?.to_owned();

                    state_mapping.insert((r, c), mapped_to);
                }

                self.cache
                    .set_state_mapping_cache(machine_id, state_mapping.clone());

                state_mapping
            }
        };

        let mut req: HashMap<String, String> = HashMap::new();
        for entry in state {
            let mapped_to = mapping
                .get(&(entry.product.row, entry.product.col))
                .ok_or(ModuleError::Scraper(ScraperError::ParseError {
                    cause: format!(
                        "Missing mapping for row{} col{}",
                        entry.product.row, entry.product.col
                    ),
                }))?
                .clone();
            req.insert(mapped_to, entry.cur.to_string());
        }
        req.insert("m".into(), encashment_id);
        req.insert("a".into(), String::new());

        debug!(
            "Setting state for bookmark {} with {req:?}",
            result.hex_bookmark
        );

        let response = self
            .http_client
            .post(url)
            .form(&req)
            .add_token_cookie(self.get_token().await?)
            .send_checked()
            .await?;
        response.text().await?;
        self.cache.invalidate_state_cache(&machine_id);

        Ok(())
    }
}
