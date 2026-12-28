//! FFI router for HSN/SAC product tax classifications and grouped outward summary.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    Database, get_hsn_sac_outward_summary, list_product_hsn_sac, set_product_hsn_sac,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum HsnSacCommand {
    SetProductHsnSac {
        product_id: String,
        hsn_sac_code: Option<String>,
        description: Option<String>,
    },
    ListProductHsnSac,
    GetHsnSacOutwardSummary {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
}

#[derive(Serialize)]
struct ProductHsnSacDto {
    product_id: String,
    sku: String,
    product_name: String,
    hsn_sac_code: Option<String>,
    description: Option<String>,
}

#[derive(Serialize)]
struct HsnSacSummaryDto {
    hsn_sac_code: String,
    description: Option<String>,
    line_count: i64,
    total_qty_scaled: i64,
    taxable_minor: i64,
    tax_minor: i64,
    total_minor: i64,
}

const HSN_OPS: &[&str] = &[
    "set_product_hsn_sac",
    "list_product_hsn_sac",
    "get_hsn_sac_outward_summary",
];

pub fn try_dispatch_hsn_sac(
    db: &mut Database,
    business_id: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    #[derive(Deserialize)]
    struct OpProbe {
        op: String,
    }
    let probe: OpProbe = serde_json::from_str(req_json).ok()?;
    if !HSN_OPS.contains(&probe.op.as_str()) {
        return None;
    }

    let cmd: HsnSacCommand = match serde_json::from_str(req_json) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid HSN/SAC command: {e}"),
            ));
        }
    };

    Some(match cmd {
        HsnSacCommand::SetProductHsnSac {
            product_id,
            hsn_sac_code,
            description,
        } => {
            let pid = match EntityId::parse_str(product_id.trim()) {
                Ok(v) => v,
                Err(_) => {
                    return Some(err_json(
                        STATUS_BAD_REQUEST,
                        "BAD_REQUEST",
                        format!("Invalid product_id: '{product_id}'"),
                    ));
                }
            };
            match set_product_hsn_sac(
                db,
                business_id,
                pid,
                hsn_sac_code.as_deref(),
                description.as_deref(),
            ) {
                Ok(saved) => ok_json(saved),
                Err(e) => map_storage_err(e),
            }
        }
        HsnSacCommand::ListProductHsnSac => match list_product_hsn_sac(db, business_id) {
            Ok(rows) => ok_json(
                rows.into_iter()
                    .map(|r| ProductHsnSacDto {
                        product_id: r.product_id.to_string(),
                        sku: r.sku,
                        product_name: r.product_name,
                        hsn_sac_code: r.hsn_sac_code,
                        description: r.description,
                    })
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        HsnSacCommand::GetHsnSacOutwardSummary { from_ms, to_ms } => {
            match get_hsn_sac_outward_summary(db, business_id, from_ms, to_ms) {
                Ok(rows) => ok_json(
                    rows.into_iter()
                        .map(|r| HsnSacSummaryDto {
                            hsn_sac_code: r.hsn_sac_code,
                            description: r.description,
                            line_count: r.line_count,
                            total_qty_scaled: r.total_qty_scaled,
                            taxable_minor: r.taxable_minor,
                            tax_minor: r.tax_minor,
                            total_minor: r.total_minor,
                        })
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
    })
}
