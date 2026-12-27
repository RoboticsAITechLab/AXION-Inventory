//! Multi-Warehouse Management, Inter-Warehouse Transfers, and Physical Stock
//! Verification (Cycle Counting) storage operations.
//!
//! Posting a stock verification adjusts the immutable `stock_movements` ledger
//! atomically inside `BEGIN IMMEDIATE` and updates `stock_balances` consistently.

use crate::{Database, StorageError};
use axion_domain::commerce::format_document_number;
use axion_domain::{EntityId, MovementType, Quantity, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};

fn read_id(bytes: Vec<u8>) -> Result<EntityId, rusqlite::Error> {
    EntityId::from_slice(&bytes).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Blob,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })
}

fn next_doc_number(
    tx: &Transaction<'_>,
    business_id: EntityId,
    doc_type: &str,
    default_prefix: &str,
) -> Result<String, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    tx.execute(
        "INSERT OR IGNORE INTO document_sequences (business_id, doc_type, prefix, next_number, padding, updated_at)
         VALUES (?1, ?2, ?3, 1, 5, ?4)",
        params![business_id.as_bytes().as_slice(), doc_type, default_prefix, now],
    )?;
    let (prefix, seq, padding): (String, i64, u32) = tx.query_row(
        "SELECT prefix, next_number, padding FROM document_sequences WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    tx.execute(
        "UPDATE document_sequences SET next_number = next_number + 1, updated_at = ?3
         WHERE business_id = ?1 AND doc_type = ?2",
        params![business_id.as_bytes().as_slice(), doc_type, now],
    )?;
    Ok(format_document_number(&prefix, seq, padding))
}

/// Warehouse master record.
#[derive(Debug, Clone)]
pub struct WarehouseRecord {
    /// Warehouse UUID.
    pub id: String,
    /// Short code (e.g. `"MAIN"`).
    pub code: String,
    /// Display name.
    pub name: String,
    /// Optional address.
    pub address: Option<String>,
    /// Whether this is the default warehouse.
    pub is_default: bool,
    /// Whether active.
    pub is_active: bool,
    /// Distinct products allocated in this warehouse.
    pub product_count: i64,
    /// Sum of allocated quantities scaled by 10,000.
    pub total_quantity_scaled: i64,
}

/// Per-warehouse stock balance row.
#[derive(Debug, Clone)]
pub struct WarehouseStockRow {
    /// Warehouse UUID.
    pub warehouse_id: String,
    /// Warehouse code.
    pub warehouse_code: String,
    /// Product UUID.
    pub product_id: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Quantity scaled by 10,000.
    pub quantity_scaled: i64,
    /// Global on-hand stock from `stock_balances` scaled by 10,000.
    pub global_on_hand_scaled: i64,
    /// Remaining unallocated stock (`global - sum(allocated)`) scaled by 10,000.
    pub unallocated_scaled: i64,
    /// Optional shelf/bin label.
    pub location_bin: Option<String>,
}

/// Inter-warehouse transfer summary.
#[derive(Debug, Clone)]
pub struct WarehouseTransferRecord {
    /// Transfer UUID.
    pub id: String,
    /// Document number (`TRF-00001`).
    pub doc_number: String,
    /// Source warehouse code.
    pub from_warehouse_code: String,
    /// Destination warehouse code.
    pub to_warehouse_code: String,
    /// Product name.
    pub product_name: String,
    /// Quantity scaled by 10,000.
    pub quantity_scaled: i64,
    /// Status (`PENDING`, `COMPLETED`, `CANCELLED`).
    pub status: String,
    /// Created UTC epoch ms.
    pub created_at: i64,
}

/// Physical stock verification session summary.
#[derive(Debug, Clone)]
pub struct StockVerificationSummary {
    /// Session UUID.
    pub id: String,
    /// Document number (`SV-00001`).
    pub doc_number: String,
    /// Linked warehouse code, if scoped.
    pub warehouse_code: Option<String>,
    /// Status (`OPEN`, `POSTED`, `CANCELLED`).
    pub status: String,
    /// Optional notes.
    pub notes: Option<String>,
    /// Number of counted lines.
    pub item_count: i64,
    /// Created UTC epoch ms.
    pub created_at: i64,
    /// Posted UTC epoch ms (if posted).
    pub posted_at: Option<i64>,
}

/// Physical stock verification line item.
#[derive(Debug, Clone)]
pub struct StockVerificationItemRecord {
    /// Item UUID.
    pub id: String,
    /// Product UUID.
    pub product_id: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Expected quantity scaled by 10,000.
    pub expected_scaled: i64,
    /// Counted physical quantity scaled by 10,000.
    pub counted_scaled: i64,
    /// Variance (`counted - expected`) scaled by 10,000.
    pub variance_scaled: i64,
}

/// Idempotently seeds a default `"MAIN"` warehouse for a business.
pub fn ensure_default_warehouse(
    db: &mut Database,
    business_id: EntityId,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        tx.execute(
            "INSERT OR IGNORE INTO warehouses (
                id, business_id, code, name, is_default, is_active, created_at, updated_at
            ) VALUES (?1, ?2, 'MAIN', 'Main Warehouse', 1, 1, ?3, ?3)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                now
            ],
        )?;
        Ok(())
    })
}

/// Lists all warehouses for a business with live stock summary counts.
pub fn list_warehouses(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<WarehouseRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT w.id, w.code, w.name, w.address, w.is_default, w.is_active,
                (SELECT COUNT(*) FROM warehouse_stock ws WHERE ws.warehouse_id = w.id AND ws.quantity_scaled > 0),
                COALESCE((SELECT SUM(ws.quantity_scaled) FROM warehouse_stock ws WHERE ws.warehouse_id = w.id), 0)
         FROM warehouses w WHERE w.business_id = ?1 ORDER BY w.is_default DESC, w.code ASC",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(WarehouseRecord {
            id: read_id(r.get(0)?)?.to_string(),
            code: r.get(1)?,
            name: r.get(2)?,
            address: r.get(3)?,
            is_default: r.get::<_, i64>(4)? != 0,
            is_active: r.get::<_, i64>(5)? != 0,
            product_count: r.get(6)?,
            total_quantity_scaled: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Creates a new warehouse.
pub fn create_warehouse(
    db: &mut Database,
    business_id: EntityId,
    code: &str,
    name: &str,
    address: Option<&str>,
) -> Result<WarehouseRecord, StorageError> {
    let code = code.trim().to_ascii_uppercase();
    let name = name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(StorageError::Conflict(
            "Warehouse code and name are required.".to_string(),
        ));
    }
    let id = EntityId::new_v7();
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let dup: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM warehouses WHERE business_id = ?1 AND upper(code) = ?2 LIMIT 1",
                params![business_id.as_bytes().as_slice(), code],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(StorageError::Conflict(format!(
                "A warehouse with code '{code}' already exists."
            )));
        }
        tx.execute(
            "INSERT INTO warehouses (id, business_id, code, name, address, is_default, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 1, ?6, ?6)",
            params![id.as_bytes().as_slice(), business_id.as_bytes().as_slice(), code, name, address, now],
        )?;
        Ok(WarehouseRecord {
            id: id.to_string(),
            code,
            name: name.to_string(),
            address: address.map(ToOwned::to_owned),
            is_default: false,
            is_active: true,
            product_count: 0,
            total_quantity_scaled: 0,
        })
    })
}

/// Updates an existing warehouse's details.
/// Protects the default `MAIN` warehouse code from being renamed.
pub fn update_warehouse(
    db: &mut Database,
    business_id: EntityId,
    warehouse_id: EntityId,
    code: &str,
    name: &str,
    address: Option<&str>,
) -> Result<WarehouseRecord, StorageError> {
    let code = code.trim().to_ascii_uppercase();
    let name = name.trim();
    if code.is_empty() || name.is_empty() {
        return Err(StorageError::Conflict(
            "Warehouse code and name are required.".to_string(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let existing: Option<(String, bool, bool)> = tx
            .query_row(
                "SELECT code, is_default, is_active FROM warehouses WHERE id = ?1 AND business_id = ?2",
                params![warehouse_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0, r.get::<_, i64>(2)? != 0)),
            )
            .optional()?;
        let Some((old_code, is_default, is_active)) = existing else {
            return Err(StorageError::NotFound("Warehouse not found.".to_string()));
        };
        if is_default && code != old_code {
            return Err(StorageError::Conflict(
                "The default MAIN warehouse code cannot be changed.".to_string(),
            ));
        }
        let dup: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM warehouses WHERE business_id = ?1 AND upper(code) = ?2 AND id != ?3 LIMIT 1",
                params![
                    business_id.as_bytes().as_slice(),
                    code,
                    warehouse_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(StorageError::Conflict(format!(
                "Another warehouse already uses code '{code}'."
            )));
        }
        tx.execute(
            "UPDATE warehouses SET code = ?3, name = ?4, address = ?5, updated_at = ?6
             WHERE id = ?1 AND business_id = ?2",
            params![
                warehouse_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                code,
                name,
                address,
                now
            ],
        )?;
        let (product_count, total_quantity_scaled): (i64, i64) = tx.query_row(
            "SELECT
                (SELECT COUNT(*) FROM warehouse_stock WHERE warehouse_id = ?1 AND quantity_scaled > 0),
                COALESCE((SELECT SUM(quantity_scaled) FROM warehouse_stock WHERE warehouse_id = ?1), 0)",
            [warehouse_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(WarehouseRecord {
            id: warehouse_id.to_string(),
            code,
            name: name.to_string(),
            address: address.map(ToOwned::to_owned),
            is_default,
            is_active,
            product_count,
            total_quantity_scaled,
        })
    })
}

/// Adjusts or sets stock allocation for a product inside a specific warehouse.
/// Prevents negative allocations, inactive warehouse allocations, and over-allocating
/// beyond available global stock (`stock_balances.on_hand_scaled`).
pub fn set_warehouse_stock_allocation(
    db: &mut Database,
    business_id: EntityId,
    warehouse_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    location_bin: Option<&str>,
) -> Result<(), StorageError> {
    if quantity_scaled < 0 {
        return Err(StorageError::Conflict(
            "Allocated quantity cannot be negative.".to_string(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let is_active: Option<bool> = tx
            .query_row(
                "SELECT is_active FROM warehouses WHERE id = ?1 AND business_id = ?2",
                params![warehouse_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| Ok(r.get::<_, i64>(0)? != 0),
            )
            .optional()?;
        match is_active {
            None => return Err(StorageError::NotFound("Warehouse not found.".to_string())),
            Some(false) => {
                return Err(StorageError::Conflict(
                    "Cannot allocate stock to an inactive warehouse.".to_string(),
                ));
            }
            Some(true) => {}
        }

        let global_on_hand_opt: Option<i64> = tx
            .query_row(
                "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
                params![business_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(global_on_hand) = global_on_hand_opt {
            let other_allocated: i64 = tx.query_row(
                "SELECT COALESCE(SUM(quantity_scaled), 0) FROM warehouse_stock
                 WHERE business_id = ?1 AND product_id = ?2 AND warehouse_id != ?3",
                params![
                    business_id.as_bytes().as_slice(),
                    product_id.as_bytes().as_slice(),
                    warehouse_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )?;
            if other_allocated.saturating_add(quantity_scaled) > global_on_hand {
                let max_allowed = (global_on_hand - other_allocated).max(0);
                return Err(StorageError::Conflict(format!(
                    "Allocation exceeds available global stock. Maximum allowed for this warehouse is {:.4} units.",
                    max_allowed as f64 / 10_000.0
                )));
            }
        }

        tx.execute(
            "INSERT INTO warehouse_stock (warehouse_id, product_id, business_id, quantity_scaled, location_bin, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(warehouse_id, product_id) DO UPDATE SET
                quantity_scaled = excluded.quantity_scaled,
                location_bin = COALESCE(excluded.location_bin, warehouse_stock.location_bin),
                updated_at = excluded.updated_at",
            params![
                warehouse_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                quantity_scaled,
                location_bin,
                now
            ],
        )?;
        Ok(())
    })
}

/// Activates or deactivates a non-default warehouse.
pub fn set_warehouse_active(
    db: &mut Database,
    business_id: EntityId,
    warehouse_id: EntityId,
    is_active: bool,
) -> Result<(), StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let is_default: bool = tx.query_row(
            "SELECT is_default FROM warehouses WHERE id = ?1 AND business_id = ?2",
            params![
                warehouse_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |r| Ok(r.get::<_, i64>(0)? != 0),
        )?;
        if is_default && !is_active {
            return Err(StorageError::Conflict(
                "the default warehouse cannot be deactivated".to_string(),
            ));
        }
        tx.execute(
            "UPDATE warehouses SET is_active = ?3, updated_at = ?4 WHERE id = ?1 AND business_id = ?2",
            params![
                warehouse_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                i64::from(is_active),
                now
            ],
        )?;
        Ok(())
    })
}

/// Lists per-warehouse stock allocations with global & unallocated totals.
pub fn list_warehouse_stock(
    db: &Database,
    business_id: EntityId,
    warehouse_id: Option<EntityId>,
) -> Result<Vec<WarehouseStockRow>, StorageError> {
    let wid_bytes = warehouse_id.map(|w| w.as_bytes().to_vec());
    let mut stmt = db.connection().prepare(
        "SELECT ws.warehouse_id, w.code, ws.product_id, p.sku, p.name, ws.quantity_scaled,
                COALESCE(sb.on_hand_scaled, 0),
                COALESCE(sb.on_hand_scaled, 0) - COALESCE((SELECT SUM(ws2.quantity_scaled) FROM warehouse_stock ws2 WHERE ws2.business_id = ws.business_id AND ws2.product_id = ws.product_id), 0),
                ws.location_bin
         FROM warehouse_stock ws
         JOIN warehouses w ON w.id = ws.warehouse_id
         JOIN products p ON p.id = ws.product_id
         LEFT JOIN stock_balances sb ON sb.business_id = ws.business_id AND sb.product_id = ws.product_id
         WHERE ws.business_id = ?1 AND (?2 IS NULL OR ws.warehouse_id = ?2)
         ORDER BY w.code ASC, p.name ASC",
    )?;
    let rows = stmt.query_map(params![business_id.as_bytes().as_slice(), wid_bytes], |r| {
        Ok(WarehouseStockRow {
            warehouse_id: read_id(r.get(0)?)?.to_string(),
            warehouse_code: r.get(1)?,
            product_id: read_id(r.get(2)?)?.to_string(),
            sku: r.get(3)?,
            product_name: r.get(4)?,
            quantity_scaled: r.get(5)?,
            global_on_hand_scaled: r.get(6)?,
            unallocated_scaled: r.get(7)?,
            location_bin: r.get(8)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Atomically transfers stock between two warehouses (preserves total global stock).
#[allow(clippy::too_many_arguments)]
pub fn transfer_warehouse_stock(
    db: &mut Database,
    business_id: EntityId,
    from_warehouse_id: EntityId,
    to_warehouse_id: EntityId,
    product_id: EntityId,
    quantity_scaled: i64,
    notes: Option<&str>,
    idempotency_key: Option<&str>,
) -> Result<WarehouseTransferRecord, StorageError> {
    if from_warehouse_id == to_warehouse_id {
        return Err(StorageError::Conflict(
            "source and destination warehouses must differ".to_string(),
        ));
    }
    if quantity_scaled <= 0 {
        return Err(StorageError::Conflict(
            "transfer quantity must be positive".to_string(),
        ));
    }
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        if let Some(key) = idempotency_key.map(str::trim).filter(|s| !s.is_empty()) {
            let existing: Option<(Vec<u8>, String, i64)> = tx
                .query_row(
                    "SELECT id, doc_number, quantity_scaled FROM warehouse_transfers
                     WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if let Some((tid_b, doc_no, qty)) = existing {
                let from_code: String = tx.query_row(
                    "SELECT code FROM warehouses WHERE id = ?1",
                    [from_warehouse_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )?;
                let to_code: String = tx.query_row(
                    "SELECT code FROM warehouses WHERE id = ?1",
                    [to_warehouse_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )?;
                let product_name: String = tx.query_row(
                    "SELECT name FROM products WHERE id = ?1",
                    [product_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )?;
                return Ok(WarehouseTransferRecord {
                    id: read_id(tid_b)?.to_string(),
                    doc_number: doc_no,
                    from_warehouse_code: from_code,
                    to_warehouse_code: to_code,
                    product_name,
                    quantity_scaled: qty,
                    status: "COMPLETED".to_owned(),
                    created_at: now,
                });
            }
        }

        // Enforce active warehouse restriction for both source and destination.
        for (wid, label) in [(from_warehouse_id, "source"), (to_warehouse_id, "destination")] {
            let active: Option<i64> = tx
                .query_row(
                    "SELECT is_active FROM warehouses WHERE id = ?1 AND business_id = ?2",
                    params![wid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            match active {
                Some(1) => {}
                Some(_) => {
                    return Err(StorageError::Conflict(format!(
                        "cannot transfer stock involving an inactive {label} warehouse"
                    )));
                }
                None => {
                    return Err(StorageError::Conflict(format!(
                        "{label} warehouse not found for this business"
                    )));
                }
            }
        }

        let from_qty: i64 = tx
            .query_row(
                "SELECT quantity_scaled FROM warehouse_stock WHERE warehouse_id = ?1 AND product_id = ?2",
                params![from_warehouse_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        if from_qty < quantity_scaled {
            return Err(StorageError::Conflict(
                "insufficient stock in source warehouse".to_string(),
            ));
        }

        let doc_number = next_doc_number(tx, business_id, "WH_TRANSFER", "TRF")?;
        let trf_id = EntityId::new_v7();

        tx.execute(
            "UPDATE warehouse_stock SET quantity_scaled = quantity_scaled - ?3, updated_at = ?4
             WHERE warehouse_id = ?1 AND product_id = ?2",
            params![
                from_warehouse_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO warehouse_stock (warehouse_id, product_id, business_id, quantity_scaled, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(warehouse_id, product_id) DO UPDATE SET
                quantity_scaled = warehouse_stock.quantity_scaled + excluded.quantity_scaled,
                updated_at = excluded.updated_at",
            params![
                to_warehouse_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                quantity_scaled,
                now
            ],
        )?;
        tx.execute(
            "INSERT INTO warehouse_transfers (
                id, business_id, doc_number, from_warehouse_id, to_warehouse_id,
                product_id, quantity_scaled, status, notes, idempotency_key, created_at, completed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'COMPLETED', ?8, ?9, ?10, ?10)",
            params![
                trf_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                doc_number,
                from_warehouse_id.as_bytes().as_slice(),
                to_warehouse_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                quantity_scaled,
                notes,
                idempotency_key,
                now
            ],
        )?;

        // Cost-preserving FIFO layer transfer: move oldest source-warehouse layers to destination
        // warehouse while preserving exact original unit_cost_minor, currency, and received_at.
        let mut src_stmt = tx.prepare(
            "SELECT id, movement_id, qty_remaining_scaled, unit_cost_minor, currency_code, received_at
             FROM inventory_valuation_layers
             WHERE business_id = ?1 AND warehouse_id = ?2 AND product_id = ?3
               AND qty_remaining_scaled > 0
             ORDER BY received_at ASC, id ASC",
        )?;
        type SrcLayerRow = (Vec<u8>, Option<Vec<u8>>, i64, i64, String, i64);
        let src_layers: Vec<SrcLayerRow> = src_stmt
            .query_map(
                params![
                    business_id.as_bytes().as_slice(),
                    from_warehouse_id.as_bytes().as_slice(),
                    product_id.as_bytes().as_slice()
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        drop(src_stmt);

        if !src_layers.is_empty() {
            let total_avail: i64 = src_layers.iter().map(|(_, _, q, _, _, _)| *q).sum();
            if total_avail < quantity_scaled {
                return Err(StorageError::Conflict(format!(
                    "insufficient FIFO layer quantity in source warehouse ({total_avail} scaled available)"
                )));
            }
            let mut left = quantity_scaled;
            for (src_id_b, mov_id_b, avail, unit_cost_minor, currency_code, received_at) in
                src_layers
            {
                if left <= 0 {
                    break;
                }
                let take = left.min(avail);
                left -= take;
                let src_status = if avail - take == 0 {
                    "EXHAUSTED"
                } else {
                    "OPEN"
                };
                tx.execute(
                    "UPDATE inventory_valuation_layers
                     SET qty_remaining_scaled = qty_remaining_scaled - ?2, status = ?3
                     WHERE id = ?1",
                    params![src_id_b.as_slice(), take, src_status],
                )?;
                let dest_layer_id = EntityId::new_v7();
                tx.execute(
                    "INSERT INTO inventory_valuation_layers (
                        id, business_id, product_id, movement_id, warehouse_id, source_type,
                        source_layer_id, status, qty_received_scaled, qty_remaining_scaled,
                        unit_cost_minor, currency_code, received_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, 'TRANSFER_IN', ?6, 'OPEN', ?7, ?7, ?8, ?9, ?10)",
                    params![
                        dest_layer_id.as_bytes().as_slice(),
                        business_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice(),
                        mov_id_b.as_deref(),
                        to_warehouse_id.as_bytes().as_slice(),
                        src_id_b.as_slice(),
                        take,
                        unit_cost_minor,
                        currency_code,
                        received_at
                    ],
                )?;
                tx.execute(
                    "INSERT INTO inventory_valuation_layer_transfers (
                        id, business_id, transfer_id, product_id, from_warehouse_id,
                        to_warehouse_id, source_layer_id, dest_layer_id,
                        qty_transferred_scaled, unit_cost_minor, currency_code, transferred_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        EntityId::new_v7().as_bytes().as_slice(),
                        business_id.as_bytes().as_slice(),
                        trf_id.as_bytes().as_slice(),
                        product_id.as_bytes().as_slice(),
                        from_warehouse_id.as_bytes().as_slice(),
                        to_warehouse_id.as_bytes().as_slice(),
                        src_id_b.as_slice(),
                        dest_layer_id.as_bytes().as_slice(),
                        take,
                        unit_cost_minor,
                        currency_code,
                        now
                    ],
                )?;
            }
        }

        let from_code: String = tx.query_row(
            "SELECT code FROM warehouses WHERE id = ?1",
            [from_warehouse_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let to_code: String = tx.query_row(
            "SELECT code FROM warehouses WHERE id = ?1",
            [to_warehouse_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let product_name: String = tx.query_row(
            "SELECT name FROM products WHERE id = ?1",
            [product_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;

        Ok(WarehouseTransferRecord {
            id: trf_id.to_string(),
            doc_number,
            from_warehouse_code: from_code,
            to_warehouse_code: to_code,
            product_name,
            quantity_scaled,
            status: "COMPLETED".to_string(),
            created_at: now,
        })
    })
}

/// Lists inter-warehouse transfers (newest first).
pub fn list_warehouse_transfers(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<WarehouseTransferRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT t.id, t.doc_number, wf.code, wt.code, p.name, t.quantity_scaled, t.status, t.created_at
         FROM warehouse_transfers t
         JOIN warehouses wf ON wf.id = t.from_warehouse_id
         JOIN warehouses wt ON wt.id = t.to_warehouse_id
         JOIN products p ON p.id = t.product_id
         WHERE t.business_id = ?1
         ORDER BY t.created_at DESC LIMIT 200",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(WarehouseTransferRecord {
            id: read_id(r.get(0)?)?.to_string(),
            doc_number: r.get(1)?,
            from_warehouse_code: r.get(2)?,
            to_warehouse_code: r.get(3)?,
            product_name: r.get(4)?,
            quantity_scaled: r.get(5)?,
            status: r.get(6)?,
            created_at: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Opens a new physical stock verification (cycle count) session.
pub fn create_stock_verification(
    db: &mut Database,
    business_id: EntityId,
    warehouse_id: Option<EntityId>,
    notes: Option<&str>,
) -> Result<StockVerificationSummary, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let id = EntityId::new_v7();
        let doc_number = next_doc_number(tx, business_id, "STOCK_VERIFY", "SV")?;
        tx.execute(
            "INSERT INTO stock_verifications (id, business_id, doc_number, warehouse_id, status, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, 'OPEN', ?5, ?6)",
            params![
                id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                doc_number,
                warehouse_id.map(|w| w.as_bytes().to_vec()),
                notes,
                now
            ],
        )?;
        let warehouse_code: Option<String> = match warehouse_id {
            Some(wid) => tx
                .query_row(
                    "SELECT code FROM warehouses WHERE id = ?1 AND business_id = ?2",
                    params![wid.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        };
        Ok(StockVerificationSummary {
            id: id.to_string(),
            doc_number,
            warehouse_code,
            status: "OPEN".to_string(),
            notes: notes.map(ToOwned::to_owned),
            item_count: 0,
            created_at: now,
            posted_at: None,
        })
    })
}

/// Adds or updates a counted product line inside an OPEN stock verification session.
pub fn record_verification_count(
    db: &mut Database,
    business_id: EntityId,
    verification_id: EntityId,
    product_id: EntityId,
    counted_scaled: i64,
    notes: Option<&str>,
) -> Result<StockVerificationItemRecord, StorageError> {
    if counted_scaled < 0 {
        return Err(StorageError::Conflict(
            "counted quantity cannot be negative".to_string(),
        ));
    }
    db.with_write_tx(|tx| {
        let status: String = tx.query_row(
            "SELECT status FROM stock_verifications WHERE id = ?1 AND business_id = ?2",
            params![verification_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if status != "OPEN" {
            return Err(StorageError::Conflict(
                "cannot record counts on a non-OPEN verification session".to_string(),
            ));
        }

        let expected_scaled: i64 = tx
            .query_row(
                "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
                params![business_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let variance_scaled = counted_scaled - expected_scaled;
        let item_id = EntityId::new_v7();

        tx.execute(
            "INSERT INTO stock_verification_items (
                id, verification_id, product_id, expected_scaled, counted_scaled, variance_scaled, notes
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(verification_id, product_id) DO UPDATE SET
                expected_scaled = excluded.expected_scaled,
                counted_scaled = excluded.counted_scaled,
                variance_scaled = excluded.variance_scaled,
                notes = excluded.notes",
            params![
                item_id.as_bytes().as_slice(),
                verification_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                expected_scaled,
                counted_scaled,
                variance_scaled,
                notes
            ],
        )?;

        let (sku, product_name): (String, String) = tx.query_row(
            "SELECT sku, name FROM products WHERE id = ?1",
            [product_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        Ok(StockVerificationItemRecord {
            id: item_id.to_string(),
            product_id: product_id.to_string(),
            sku,
            product_name,
            expected_scaled,
            counted_scaled,
            variance_scaled,
        })
    })
}

/// Posts a stock verification session, appending `STOCK_ADJUSTMENT` ledger movements
/// for every non-zero variance atomically inside `BEGIN IMMEDIATE`.
pub fn post_stock_verification(
    db: &mut Database,
    business_id: EntityId,
    verification_id: EntityId,
) -> Result<usize, StorageError> {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let (doc_number, status): (String, String) = tx.query_row(
            "SELECT doc_number, status FROM stock_verifications WHERE id = ?1 AND business_id = ?2",
            params![verification_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if status != "OPEN" {
            return Err(StorageError::Conflict(
                "verification session is already posted or cancelled".to_string(),
            ));
        }

        let items: Vec<(Vec<u8>, i64)> = tx
            .prepare(
                "SELECT product_id, variance_scaled FROM stock_verification_items
                 WHERE verification_id = ?1 AND variance_scaled != 0",
            )?
            .query_map([verification_id.as_bytes().as_slice()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut adjusted = 0usize;
        for (pid_b, variance) in items {
            let pid = EntityId::from_slice(&pid_b)?;
            let prev: i64 = tx
                .query_row(
                    "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
                    params![business_id.as_bytes().as_slice(), pid_b.as_slice()],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or(0);
            let next = Quantity::from_scaled(prev).checked_add(Quantity::from_scaled(variance))?;
            let mov_id = EntityId::new_v7();
            tx.execute(
                "INSERT INTO stock_movements (
                    id, business_id, product_id, movement_type, quantity_delta_scaled,
                    previous_quantity_scaled, resulting_quantity_scaled,
                    source_document_type, source_document_id, reason, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'STOCK_VERIFICATION', ?8, ?9, ?10)",
                params![
                    mov_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice(),
                    pid.as_bytes().as_slice(),
                    MovementType::StockAdjustment.as_str(),
                    variance,
                    prev,
                    next.scaled(),
                    verification_id.as_bytes().as_slice(),
                    format!("Stock count adjustment ({doc_number})"),
                    now
                ],
            )?;
            tx.execute(
                "INSERT INTO stock_balances (business_id, product_id, on_hand_scaled, last_movement_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(business_id, product_id) DO UPDATE SET
                    on_hand_scaled = excluded.on_hand_scaled,
                    last_movement_id = excluded.last_movement_id,
                    updated_at = excluded.updated_at",
                params![
                    business_id.as_bytes().as_slice(),
                    pid.as_bytes().as_slice(),
                    next.scaled(),
                    mov_id.as_bytes().as_slice(),
                    now
                ],
            )?;
            adjusted += 1;
        }

        tx.execute(
            "UPDATE stock_verifications SET status = 'POSTED', posted_at = ?2 WHERE id = ?1",
            params![verification_id.as_bytes().as_slice(), now],
        )?;
        Ok(adjusted)
    })
}

/// Cancels an OPEN stock verification session without modifying inventory.
pub fn cancel_stock_verification(
    db: &mut Database,
    business_id: EntityId,
    verification_id: EntityId,
) -> Result<(), StorageError> {
    db.with_write_tx(|tx| {
        let status: Option<String> = tx
            .query_row(
                "SELECT status FROM stock_verifications WHERE id = ?1 AND business_id = ?2",
                params![
                    verification_id.as_bytes().as_slice(),
                    business_id.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        match status.as_deref() {
            None => return Err(StorageError::NotFound("Stock verification session not found.".to_string())),
            Some("OPEN") => {}
            Some(other) => {
                return Err(StorageError::Conflict(format!(
                    "Only OPEN count sessions can be cancelled (current status: {other})."
                )));
            }
        }
        tx.execute(
            "UPDATE stock_verifications SET status = 'CANCELLED' WHERE id = ?1 AND business_id = ?2",
            params![
                verification_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
        )?;
        Ok(())
    })
}

/// Lists stock verification sessions (newest first).
pub fn list_stock_verifications(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<StockVerificationSummary>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT sv.id, sv.doc_number, w.code, sv.status, sv.notes, sv.created_at, sv.posted_at,
                (SELECT COUNT(*) FROM stock_verification_items svi WHERE svi.verification_id = sv.id)
         FROM stock_verifications sv
         LEFT JOIN warehouses w ON w.id = sv.warehouse_id
         WHERE sv.business_id = ?1
         ORDER BY sv.created_at DESC LIMIT 100",
    )?;
    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |r| {
        Ok(StockVerificationSummary {
            id: read_id(r.get(0)?)?.to_string(),
            doc_number: r.get(1)?,
            warehouse_code: r.get(2)?,
            status: r.get(3)?,
            notes: r.get(4)?,
            created_at: r.get(5)?,
            posted_at: r.get(6)?,
            item_count: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lists line items of a stock verification session.
pub fn list_verification_items(
    db: &Database,
    verification_id: EntityId,
) -> Result<Vec<StockVerificationItemRecord>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT svi.id, svi.product_id, p.sku, p.name, svi.expected_scaled, svi.counted_scaled, svi.variance_scaled
         FROM stock_verification_items svi
         JOIN products p ON p.id = svi.product_id
         WHERE svi.verification_id = ?1
         ORDER BY p.name ASC",
    )?;
    let rows = stmt.query_map([verification_id.as_bytes().as_slice()], |r| {
        Ok(StockVerificationItemRecord {
            id: read_id(r.get(0)?)?.to_string(),
            product_id: read_id(r.get(1)?)?.to_string(),
            sku: r.get(2)?,
            product_name: r.get(3)?,
            expected_scaled: r.get(4)?,
            counted_scaled: r.get(5)?,
            variance_scaled: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
