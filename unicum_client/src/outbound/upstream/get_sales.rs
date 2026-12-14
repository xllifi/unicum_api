use std::{num::ParseIntError, sync::LazyLock};

use log::debug;
use scraper::{ElementRef, Html, Selector};
use time::Month;

use crate::{
    entities::{Date, MachineId, MachineSales, MachineSalesEntry, Product},
    outbound::{
        ModuleError, ScraperError, UnicumApi,
        scraper::{GetText, to_digit_next},
        upstream::SALES_ROUTE,
    },
};

const MAX_MONTHS_PER_QUERY: usize = 240;

static TABLE_SELECTOR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("table").expect("static selector should be valid"));
static HEADER_ROW_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(
        "tr:first-child > :is(td,th):not(:first-child, :last-child, :nth-last-child(2))",
    )
    .expect("static selector should parse")
});
static HEADER_CELL_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(
        "tr:not(:first-child, :last-child, :nth-last-child(2)) > :is(td, th):first-child",
    )
    .expect("static selector should parse")
});
static NON_HEADER_ROW_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("tr:not(:first-child, :last-child, :nth-last-child(2))")
        .expect("static selector should be valid")
});
static NON_HEADER_CELL_SELECTOR: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(":is(td, th):not(:first-child, :last-child, :nth-last-child(2))")
        .expect("static selector should be valid")
});

impl UnicumApi {
    /// Returns sales from `since` through `until`.
    pub(in crate::outbound) async fn get_sales_upstream(
        &self,
        machine_id: MachineId,
        since: Date,
        until: Date,
    ) -> Result<MachineSales, ModuleError> {
        validate_date(since).map_err(|err| ModuleError::InvalidInput {
            cause: err.to_string(),
        })?;
        validate_date(until).map_err(|err| ModuleError::InvalidInput {
            cause: err.to_string(),
        })?;

        if until < since {
            return Err(ModuleError::InvalidInput {
                cause: "until must not be before since".into(),
            });
        }
        debug!("Fetching sales data since {since:?} until {until:?}");

        let months_to_query = get_months_between(since, until);
        if months_to_query.len() > MAX_MONTHS_PER_QUERY {
            return Err(ModuleError::InvalidInput {
                cause: format!("date range must not exceed {MAX_MONTHS_PER_QUERY} months"),
            });
        }
        debug!(
            "Querying months: [{}]",
            months_to_query
                .iter()
                .map(|(m, y)| { m.to_string() + &y.to_string() })
                .collect::<Vec<_>>()
                .join(", ")
        );

        let bookmark = self.get_hex_machine_bookmark(machine_id).await?;
        let url: String = SALES_ROUTE(bookmark);
        let mut results = Vec::new();
        for (month, year) in months_to_query {
            let req = [
                // Since
                ("day", "1".into()),
                ("month", (month as u8).to_string()),
                ("year", year.to_string()),
                // Until
                ("day1", month.length(year).to_string()),
                ("month1", (month as u8).to_string()),
                ("year1", year.to_string()),
            ];

            let resp = self
                .send_authenticated(|client| client.post(&url).form(&req))
                .await?;

            let resp_html = resp.text().await?;
            let resp_json = parse_sales_report(&resp_html, month, year)?;

            results.extend(
                resp_json
                    .into_iter()
                    .filter(|e| e.date >= since && e.date <= until),
            );
        }

        results.sort_by_key(|e| e.date);

        Ok(results)
    }
}

fn get_months_between(since: Date, until: Date) -> Vec<(Month, i32)> {
    // Return empty if the start date is after the end date
    if since > until {
        return Vec::new();
    }

    let mut current_year = since.year;
    let mut current_month = since.month;

    let end_year = until.year;
    let end_month = until.month;

    let mut results = Vec::new();

    // Loop until the current year/month surpasses the end year/month
    while (current_year < end_year) || (current_year == end_year && current_month <= end_month) {
        results.push((current_month, current_year));
        if (current_year, current_month) == (end_year, end_month) {
            break;
        }

        // If we are at December, increment the year before moving to January
        if current_month == Month::December {
            current_year += 1;
        }
        current_month = current_month.next(); // Built-in method that wraps December to January
    }

    results
}

fn parse_sales_report(
    document: &str,
    month: Month,
    year: i32,
) -> Result<MachineSales, ScraperError> {
    let html = Html::parse_document(document);
    let table = html.select_first(&TABLE_SELECTOR, "sales table")?;

    let dates_row: Vec<Date> = table
        .select(&HEADER_ROW_SELECTOR)
        .map(|el| parse_date_value(el.text_string(), month, year))
        .filter(|res| {
            // Remove all dates which are invalid - the HTML has days 1-31 regardless of month.
            !matches!(res, Err(ScraperError::InvalidDate { value: _, cause: _ }))
        })
        .collect::<Result<_, _>>()?;
    let products_col: Vec<Product> = table
        .select(&HEADER_CELL_SELECTOR)
        .map(|el| parse_product_value(el.text_string()))
        .collect::<Result<_, _>>()?;

    let table: Vec<Vec<String>> = table
        .select(&NON_HEADER_ROW_SELECTOR)
        .map(|row| {
            row.select(&NON_HEADER_CELL_SELECTOR)
                .map(|cell| cell.text_string())
                .collect()
        })
        .collect();

    let capacity = table.len() * products_col.len();
    let sales = table.into_iter().enumerate().try_fold(
        Vec::with_capacity(capacity),
        |acc, (row_index, row)| {
            let product = products_col
                .get(row_index)
                .ok_or_else(|| ScraperError::JaggedTable {
                    cause: format!("Missing product for row index {row_index}"),
                })?;

            row.into_iter()
                .enumerate()
                .try_fold(acc, |mut acc, (col_index, col)| {
                    if col_index >= month.length(year) as usize {
                        // Skip this column since HTML includes columns for days 1-31 regardless of month
                        return Ok(acc);
                    }
                    let date =
                        dates_row
                            .get(col_index)
                            .ok_or_else(|| ScraperError::JaggedTable {
                                cause: format!("Missing date for col index {col_index}"),
                            })?;

                    let sales = parse_sales_value(&col, date, product)?;
                    acc.extend(sales);
                    Ok(acc)
                })
        },
    )?;
    Ok(sales)
}

fn validate_date(date: Date) -> Result<(), ScraperError> {
    let max_day = date.month.length(date.year);
    if date.day == 0 || date.day > max_day {
        return Err(ScraperError::InvalidDate {
            value: format!("{}/{}/{}", date.day, date.month, date.year),
            cause: format!("day must be in 1..={max_day}"),
        });
    }
    Ok(())
}

fn parse_date_value(value: String, month: Month, year: i32) -> Result<Date, ScraperError> {
    let day = value
        .as_str()
        .parse()
        .map_err(|e: ParseIntError| ScraperError::ParseError {
            cause: format!("for string {value}: {e}"),
        })?;
    let date = Date { day, month, year };
    validate_date(date)?;
    Ok(date)
}

fn parse_product_value(value: String) -> Result<Product, ScraperError> {
    let raw_coordinate: String = value.chars().take(4).collect();
    let coordinate = raw_coordinate
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
        .ok_or_else(|| ScraperError::InvalidValue {
            field: "product coordinate".into(),
            value: raw_coordinate.clone(),
        })?;

    let mut characters = coordinate.chars();
    let row = to_digit_next(&mut characters, 16)? as u8;
    let col = to_digit_next(&mut characters, 16)? as u8;

    let name = value
        .strip_prefix(&raw_coordinate)
        .ok_or_else(|| ScraperError::InvalidValue {
            field: "sales product name for coordinate".into(),
            value: coordinate.into(),
        })?
        .trim();
    if name.is_empty() {
        return Err(ScraperError::EmptyValue {
            what: format!("sales product name for coordinate {value}"),
        });
    }

    Ok(Product::new(row, col, name))
}

fn parse_sales_value(
    value: &str,
    date: &Date,
    product: &Product,
) -> Result<Option<MachineSalesEntry>, ScraperError> {
    if value.is_empty() {
        // No sales for this day
        return Ok(None);
    }

    let (count, total_price) =
        value
            .split_once('/')
            .ok_or_else(|| ScraperError::InvalidSalesCell {
                value: value.into(),
                cause: format!("expected <count>/<total_price>, got: {value}"),
            })?;
    if total_price.contains('/') {
        return Err(ScraperError::InvalidSalesCell {
            value: value.into(),
            cause: format!("expected <count>/<total_price>, got: {value}"),
        });
    }

    let count = count
        .trim()
        .parse::<u32>()
        .map_err(|error| ScraperError::InvalidSalesCell {
            value: value.into(),
            cause: format!("unparseable count: {error}"),
        })?;
    if count == 0 {
        return Err(ScraperError::ZeroSalesCount);
    }
    let total_price =
        total_price
            .trim()
            .parse::<f32>()
            .map_err(|error| ScraperError::InvalidSalesCell {
                value: value.into(),
                cause: format!("unparseable total price: {error}"),
            })?;

    Ok(Some(MachineSalesEntry {
        date: *date,
        product: product.clone(),
        count,
        total_price,
    }))
}

trait SelectFirst<'a> {
    fn select_first(
        &'a self,
        selector: &Selector,
        element: &str,
    ) -> Result<ElementRef<'a>, ScraperError>;
}

impl<'a> SelectFirst<'a> for Html {
    fn select_first(
        &'a self,
        selector: &Selector,
        element: &str,
    ) -> Result<ElementRef<'a>, ScraperError> {
        self.select(selector)
            .next()
            .ok_or_else(|| ScraperError::MissingElement {
                element: element.to_owned(),
            })
    }
}

impl<'a> SelectFirst<'a> for ElementRef<'_> {
    fn select_first(
        &'a self,
        selector: &Selector,
        element: &str,
    ) -> Result<ElementRef<'a>, ScraperError> {
        self.select(selector)
            .next()
            .ok_or_else(|| ScraperError::MissingElement {
                element: element.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod parse_date_value {
        use super::*;

        #[test]
        fn path_ok_leap_day() {
            // Given
            let expected = Date {
                day: 29,
                month: Month::February,
                year: 2000,
            };
            // When
            let actual = super::super::parse_date_value("29".into(), Month::February, 2000);
            // Then
            assert_eq!(expected, actual.expect("leap day should parse"));
        }

        #[test]
        fn path_err_invalid_days() {
            // Given
            for (day, month, year) in [
                (0, Month::January, 2026),
                (29, Month::February, 1900),
                (31, Month::April, 2026),
            ] {
                // When
                let result = super::super::parse_date_value(day.to_string(), month, year);
                // Then
                assert!(matches!(result, Err(ScraperError::InvalidDate { .. })));
            }
        }
    }

    mod get_months_between {
        use super::*;

        #[test]
        fn path_ok_year_boundary_and_reversed_range() {
            // Given
            let since = Date {
                day: 31,
                month: Month::December,
                year: 2025,
            };
            let until = Date {
                day: 1,
                month: Month::January,
                year: 2026,
            };
            // When
            let months = super::super::get_months_between(since, until);
            let reversed = super::super::get_months_between(until, since);
            // Then
            assert_eq!(
                vec![(Month::December, 2025), (Month::January, 2026)],
                months
            );
            assert!(reversed.is_empty());
        }

        #[test]
        fn anxiety_last_representable_year() {
            // Given
            let date = Date {
                day: 31,
                month: Month::December,
                year: i32::MAX,
            };
            // When
            let months = super::super::get_months_between(date, date);
            // Then
            assert_eq!(vec![(Month::December, i32::MAX)], months);
        }
    }

    mod parse_sales_report {
        use super::*;

        #[test]
        fn path_ok_february_skips_extra_columns() {
            // Given
            let headers = (1..=31)
                .map(|day| format!("<th>{day}</th>"))
                .collect::<String>();
            let cells = (1..=31).map(|_| "<td>2/10</td>").collect::<String>();
            let html = format!(
                "<table><tr><th>Product</th>{headers}<th>Total</th><th>Sum</th></tr><tr><td>(11) Coffee</td>{cells}<td></td><td></td></tr><tr></tr><tr></tr></table>"
            );
            // When
            let sales = super::super::parse_sales_report(&html, Month::February, 2024)
                .expect("report should parse");
            // Then
            assert_eq!(29, sales.len());
            assert_eq!(
                Date {
                    day: 29,
                    month: Month::February,
                    year: 2024
                },
                sales.last().unwrap().date
            );
            assert!(
                sales
                    .iter()
                    .all(|sale| sale.count == 2 && sale.total_price == 10.0)
            );
        }
    }
}
