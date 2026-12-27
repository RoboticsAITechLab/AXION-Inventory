//! FFI router for Multi-Warehouse Management, Transfers & Physical Stock Verification.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    Database, StockVerificationItemRecord, StockVerificationSummary, WarehouseRecord,
    WarehouseStockRow, WarehouseTransferRecord, cancel_stock_verification,
    create_stock_verification, create_warehouse, list_stock_verifications, list_verification_items,
    list_warehouse_stock, list_warehouse_transfers, list_warehouses, post_stock_verification,
    record_verification_count, set_warehouse_active, set_warehouse_stock_allocation,
    transfer_warehouse_stock, update_warehouse,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum OperationsCommand {
    ListWarehouses,
    CreateWarehouse {
        code: String,
        name: String,
        address: Option<String>,
    },
    UpdateWarehouse {
        warehouse_id: String,
        code: String,
        name: String,
        address: Option<String>,
    },
    SetWarehouseActive {
        warehouse_id: String,
        is_active: bool,
    },
    SetWarehouseStock {
        warehouse_id: String,
        product_id: String,
        quantity_scaled: i64,
        location_bin: Option<String>,
    },
    ListWarehouseStock {
        warehouse_id: Option<String>,
    },
    TransferWarehouseStock {
        from_warehouse_id: String,
        to_warehouse_id: String,
        product_id: String,
        quantity_scaled: i64,
        notes: Option<String>,
        idempotency_key: Option<String>,
    },
    ListWarehouseTransfers,
    CreateStockVerification {
        warehouse_id: Option<String>,
        notes: Option<String>,
    },
    RecordVerificationCount {
        verification_id: String,
        product_id: String,
        counted_scaled: i64,
        notes: Option<String>,
    },
    PostStockVerification {
        verification_id: String,
    },
    CancelStockVerification {
        verification_id: String,
    },
    ListStockVerifications,
    ListVerificationItems {
        verification_id: String,
    },
}

#[derive(Serialize)]
struct WarehouseDto {
    id: String,
    code: String,
    name: String,
    address: Option<String>,
    is_default: bool,
    is_active: bool,
    product_count: i64,
    total_quantity_scaled: i64,
}

impl From<WarehouseRecord> for WarehouseDto {
    fn from(r: WarehouseRecord) -> Self {
        Self {
            id: r.id,
            code: r.code,
            name: r.name,
            address: r.address,
            is_default: r.is_default,
            is_active: r.is_active,
            product_count: r.product_count,
            total_quantity_scaled: r.total_quantity_scaled,
        }
    }
}

#[derive(Serialize)]
struct WarehouseStockDto {
    warehouse_id: String,
    warehouse_code: String,
    product_id: String,
    sku: String,
    product_name: String,
    quantity_scaled: i64,
    global_on_hand_scaled: i64,
    unallocated_scaled: i64,
    location_bin: Option<String>,
}

impl From<WarehouseStockRow> for WarehouseStockDto {
    fn from(r: WarehouseStockRow) -> Self {
        Self {
            warehouse_id: r.warehouse_id,
            warehouse_code: r.warehouse_code,
            product_id: r.product_id,
            sku: r.sku,
            product_name: r.product_name,
            quantity_scaled: r.quantity_scaled,
            global_on_hand_scaled: r.global_on_hand_scaled,
            unallocated_scaled: r.unallocated_scaled,
            location_bin: r.location_bin,
        }
    }
}

#[derive(Serialize)]
struct WarehouseTransferDto {
    id: String,
    doc_number: String,
    from_warehouse_code: String,
    to_warehouse_code: String,
    product_name: String,
    quantity_scaled: i64,
    status: String,
    created_at: i64,
}

impl From<WarehouseTransferRecord> for WarehouseTransferDto {
    fn from(r: WarehouseTransferRecord) -> Self {
        Self {
            id: r.id,
            doc_number: r.doc_number,
            from_warehouse_code: r.from_warehouse_code,
            to_warehouse_code: r.to_warehouse_code,
            product_name: r.product_name,
            quantity_scaled: r.quantity_scaled,
            status: r.status,
            created_at: r.created_at,
        }
    }
}

#[derive(Serialize)]
struct StockVerificationDto {
    id: String,
    doc_number: String,
    warehouse_code: Option<String>,
    status: String,
    notes: Option<String>,
    item_count: i64,
    created_at: i64,
    posted_at: Option<i64>,
}

impl From<StockVerificationSummary> for StockVerificationDto {
    fn from(r: StockVerificationSummary) -> Self {
        Self {
            id: r.id,
            doc_number: r.doc_number,
            warehouse_code: r.warehouse_code,
            status: r.status,
            notes: r.notes,
            item_count: r.item_count,
            created_at: r.created_at,
            posted_at: r.posted_at,
        }
    }
}

#[derive(Serialize)]
struct StockVerificationItemDto {
    id: String,
    product_id: String,
    sku: String,
    product_name: String,
    expected_scaled: i64,
    counted_scaled: i64,
    variance_scaled: i64,
}

impl From<StockVerificationItemRecord> for StockVerificationItemDto {
    fn from(r: StockVerificationItemRecord) -> Self {
        Self {
            id: r.id,
            product_id: r.product_id,
            sku: r.sku,
            product_name: r.product_name,
            expected_scaled: r.expected_scaled,
            counted_scaled: r.counted_scaled,
            variance_scaled: r.variance_scaled,
        }
    }
}

fn parse_uuid(s: &str, field: &str) -> Result<EntityId, (i32, String)> {
    EntityId::parse_str(s.trim()).map_err(|_| {
        err_json(
            STATUS_BAD_REQUEST,
            "INVALID_ID",
            format!("Invalid UUID for '{field}'."),
        )
    })
}

const OPS_NAMES: &[&str] = &[
    "list_warehouses",
    "create_warehouse",
    "update_warehouse",
    "set_warehouse_active",
    "set_warehouse_stock",
    "list_warehouse_stock",
    "transfer_warehouse_stock",
    "list_warehouse_transfers",
    "create_stock_verification",
    "record_verification_count",
    "post_stock_verification",
    "cancel_stock_verification",
    "list_stock_verifications",
    "list_verification_items",
];

/// Handles Warehouse Management & Stock Verification FFI commands.
pub(crate) fn try_dispatch_operations(
    db: &mut Database,
    bid: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    let val: serde_json::Value = serde_json::from_str(req_json).ok()?;
    let op = val.get("op").and_then(|v| v.as_str())?;
    if !OPS_NAMES.contains(&op) {
        return None;
    }

    let cmd: OperationsCommand = match serde_json::from_value(val) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid operations request: {e}"),
            ));
        }
    };

    let res = match cmd {
        OperationsCommand::ListWarehouses => match list_warehouses(db, bid) {
            Ok(v) => ok_json(v.into_iter().map(WarehouseDto::from).collect::<Vec<_>>()),
            Err(e) => map_storage_err(e),
        },
        OperationsCommand::CreateWarehouse {
            code,
            name,
            address,
        } => match create_warehouse(db, bid, &code, &name, address.as_deref()) {
            Ok(v) => ok_json(WarehouseDto::from(v)),
            Err(e) => map_storage_err(e),
        },
        OperationsCommand::UpdateWarehouse {
            warehouse_id,
            code,
            name,
            address,
        } => {
            let wid = match parse_uuid(&warehouse_id, "warehouse_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match update_warehouse(db, bid, wid, &code, &name, address.as_deref()) {
                Ok(v) => ok_json(WarehouseDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::SetWarehouseActive {
            warehouse_id,
            is_active,
        } => {
            let wid = match parse_uuid(&warehouse_id, "warehouse_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match set_warehouse_active(db, bid, wid, is_active) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::SetWarehouseStock {
            warehouse_id,
            product_id,
            quantity_scaled,
            location_bin,
        } => {
            let wid = match parse_uuid(&warehouse_id, "warehouse_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let pid = match parse_uuid(&product_id, "product_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match set_warehouse_stock_allocation(
                db,
                bid,
                wid,
                pid,
                quantity_scaled,
                location_bin.as_deref(),
            ) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::ListWarehouseStock { warehouse_id } => {
            let wid = match warehouse_id.filter(|s| !s.trim().is_empty()) {
                Some(s) => match parse_uuid(&s, "warehouse_id") {
                    Ok(x) => Some(x),
                    Err(e) => return Some(e),
                },
                None => None,
            };
            match list_warehouse_stock(db, bid, wid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(WarehouseStockDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::TransferWarehouseStock {
            from_warehouse_id,
            to_warehouse_id,
            product_id,
            quantity_scaled,
            notes,
            idempotency_key,
        } => {
            let fid = match parse_uuid(&from_warehouse_id, "from_warehouse_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let tid = match parse_uuid(&to_warehouse_id, "to_warehouse_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let pid = match parse_uuid(&product_id, "product_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match transfer_warehouse_stock(
                db,
                bid,
                fid,
                tid,
                pid,
                quantity_scaled,
                notes.as_deref(),
                idempotency_key.as_deref(),
            ) {
                Ok(v) => ok_json(WarehouseTransferDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::ListWarehouseTransfers => match list_warehouse_transfers(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(WarehouseTransferDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        OperationsCommand::CreateStockVerification {
            warehouse_id,
            notes,
        } => {
            let wid = match warehouse_id.filter(|s| !s.trim().is_empty()) {
                Some(s) => match parse_uuid(&s, "warehouse_id") {
                    Ok(x) => Some(x),
                    Err(e) => return Some(e),
                },
                None => None,
            };
            match create_stock_verification(db, bid, wid, notes.as_deref()) {
                Ok(v) => ok_json(StockVerificationDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::RecordVerificationCount {
            verification_id,
            product_id,
            counted_scaled,
            notes,
        } => {
            let vid = match parse_uuid(&verification_id, "verification_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let pid = match parse_uuid(&product_id, "product_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match record_verification_count(db, bid, vid, pid, counted_scaled, notes.as_deref()) {
                Ok(v) => ok_json(StockVerificationItemDto::from(v)),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::PostStockVerification { verification_id } => {
            let vid = match parse_uuid(&verification_id, "verification_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match post_stock_verification(db, bid, vid) {
                Ok(count) => ok_json(count),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::CancelStockVerification { verification_id } => {
            let vid = match parse_uuid(&verification_id, "verification_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match cancel_stock_verification(db, bid, vid) {
                Ok(()) => ok_json(true),
                Err(e) => map_storage_err(e),
            }
        }
        OperationsCommand::ListStockVerifications => match list_stock_verifications(db, bid) {
            Ok(v) => ok_json(
                v.into_iter()
                    .map(StockVerificationDto::from)
                    .collect::<Vec<_>>(),
            ),
            Err(e) => map_storage_err(e),
        },
        OperationsCommand::ListVerificationItems { verification_id } => {
            let vid = match parse_uuid(&verification_id, "verification_id") {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            match list_verification_items(db, vid) {
                Ok(v) => ok_json(
                    v.into_iter()
                        .map(StockVerificationItemDto::from)
                        .collect::<Vec<_>>(),
                ),
                Err(e) => map_storage_err(e),
            }
        }
    };
    Some(res)
}
