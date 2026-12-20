//! Prints the API contract: `cargo run --bin openapi > openapi.json`.

use nursemate_api::openapi::ApiDoc;
use utoipa::OpenApi;

fn main() -> Result<(), serde_json::Error> {
    println!("{}", ApiDoc::openapi().to_pretty_json()?);
    Ok(())
}
