//! Read-only FIFO audit report queries for transfers, consumptions, and returns.
//!
//! All queries are strictly scoped by `business_id`, deterministically ordered,
//! preserve legacy unallocated warehouse status honestly, and use exact integer
//! arithmetic for monetary values (no floating-point math).

use crate::connection::Database;
use crate::error::StorageError;
use axion_domain::{EntityId, QUANTITY_SCALE};

/// Audit row for a FIFO cost-layer transfer between warehouses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoLayerTransferReportRow {
    /// Transfer document number (e.g. `TRF-00001`).
    pub transfer_doc_no: String,
    /// Source warehouse code.
    pub from_warehouse_code: String,
    /// Destination warehouse code.
    pub to_warehouse_code: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Source FIFO cost-layer UUID.
    pub source_layer_id: String,
    /// Destination FIFO cost-layer UUID.
    pub dest_layer_id: String,
    /// Transferred quantity scaled by 10,000.
    pub qty_transferred_scaled: i64,
    /// Preserved original unit cost in minor currency units.
    pub unit_cost_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Transfer timestamp (UTC epoch milliseconds).
    pub transferred_at_ms: i64,
    /// Source movement reference (e.g. `GRN-00001` or `Unlinked`).
    pub source_movement_ref: String,
}

/// Audit row for a FIFO cost-layer consumption during sales fulfilment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoLayerConsumptionReportRow {
    /// Consumption record UUID.
    pub consumption_id: String,
    /// Sales fulfilment document number (e.g. `SHP-00001`).
    pub fulfilment_doc_no: String,
    /// Original sales order document number (e.g. `SO-00001`).
    pub so_doc_no: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Warehouse code (or `Legacy Unallocated`).
    pub warehouse_code: String,
    /// Consumed FIFO layer UUID.
    pub layer_id: String,
    /// Consumed quantity scaled by 10,000.
    pub qty_consumed_scaled: i64,
    /// Unit cost in minor currency units.
    pub unit_cost_minor: i64,
    /// Exact Cost of Goods Sold in minor units (half-up rounded).
    pub cogs_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Consumption timestamp (UTC epoch milliseconds).
    pub consumed_at_ms: i64,
}

/// Audit row for a sales return line and its FIFO restoration status.
/// Covers both restocked (`restock_flag = 1`) and non-restocked (`restock_flag = 0`) returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoLayerReturnReportRow {
    /// Return document number (e.g. `SRET-00001`).
    pub return_doc_no: String,
    /// Original fulfilment document number (e.g. `SHP-00001`).
    pub fulfilment_doc_no: String,
    /// Customer name (or `Walk-in Customer`).
    pub customer_name: String,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub product_name: String,
    /// Restored original FIFO layer UUID (or `None` when non-restocked/unlinked).
    pub layer_id: String,
    /// Warehouse code (or `Legacy Unallocated`).
    pub warehouse_code: String,
    /// Returned quantity on this return line (scaled by 10,000).
    pub returned_qty_scaled: i64,
    /// `true` if restocked, `false` if non-restocked.
    pub restocked: bool,
    /// Total quantity restored to original FIFO cost layers (scaled by 10,000).
    pub restored_qty_scaled: i64,
    /// Total restored inventory cost in minor units (0 if non-restocked).
    pub restored_cost_minor: i64,
    /// ISO 4217 currency code.
    pub currency_code: String,
    /// Return timestamp (UTC epoch milliseconds).
    pub returned_at_ms: i64,
}

fn id_str(bytes: &[u8], col: usize) -> rusqlite::Result<String> {
    EntityId::from_slice(bytes)
        .map(|id| id.to_string())
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(col, rusqlite::types::Type::Blob, Box::new(e))
        })
}

/// Lists all FIFO cost-layer transfers for the business, newest first.
pub fn get_fifo_layer_transfers(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<FifoLayerTransferReportRow>, StorageError> {
    let mut stmt = db.connection().prepare(
        "SELECT
            wt.doc_number,
            fw.code,
            tw.code,
            p.sku,
            p.name,
            lt.source_layer_id,
            lt.dest_layer_id,
            lt.qty_transferred_scaled,
            lt.unit_cost_minor,
            lt.currency_code,
            lt.transferred_at,
            COALESCE(m.reason, 'Unlinked')
         FROM inventory_valuation_layer_transfers lt
         INNER JOIN warehouse_transfers wt ON wt.id = lt.transfer_id
         INNER JOIN warehouses fw ON fw.id = lt.from_warehouse_id
         INNER JOIN warehouses tw ON tw.id = lt.to_warehouse_id
         INNER JOIN products p ON p.id = lt.product_id
         LEFT JOIN inventory_valuation_layers sl ON sl.id = lt.source_layer_id
         LEFT JOIN stock_movements m ON m.id = sl.movement_id
         WHERE lt.business_id = ?1
         ORDER BY lt.transferred_at DESC, wt.doc_number DESC, lt.id ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let src_b: Vec<u8> = r.get(5)?;
            let dst_b: Vec<u8> = r.get(6)?;
            Ok(FifoLayerTransferReportRow {
                transfer_doc_no: r.get(0)?,
                from_warehouse_code: r.get(1)?,
                to_warehouse_code: r.get(2)?,
                sku: r.get(3)?,
                product_name: r.get(4)?,
                source_layer_id: id_str(&src_b, 5)?,
                dest_layer_id: id_str(&dst_b, 6)?,
                qty_transferred_scaled: r.get(7)?,
                unit_cost_minor: r.get(8)?,
                currency_code: r.get(9)?,
                transferred_at_ms: r.get(10)?,
                source_movement_ref: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Lists all FIFO cost-layer consumptions for the business, newest first.
pub fn get_fifo_layer_consumptions(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<FifoLayerConsumptionReportRow>, StorageError> {
    let scale = i128::from(QUANTITY_SCALE);
    let mut stmt = db.connection().prepare(
        "SELECT
            lc.id,
            f.doc_number,
            so.doc_number,
            p.sku,
            p.name,
            COALESCE(w.code, 'Legacy Unallocated'),
            lc.layer_id,
            lc.qty_consumed_scaled,
            lc.unit_cost_minor,
            lc.currency_code,
            lc.consumed_at
         FROM inventory_valuation_layer_consumptions lc
         INNER JOIN sales_fulfilments f ON f.id = lc.fulfilment_id
         INNER JOIN sales_orders so ON so.id = f.so_id
         INNER JOIN products p ON p.id = lc.product_id
         LEFT JOIN inventory_valuation_layers l ON l.id = lc.layer_id
         LEFT JOIN warehouses w ON w.id = COALESCE(l.warehouse_id, f.warehouse_id)
         WHERE lc.business_id = ?1
         ORDER BY lc.consumed_at DESC, f.doc_number DESC, lc.id ASC",
    )?;
    let rows = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            let cid_b: Vec<u8> = r.get(0)?;
            let lid_b: Vec<u8> = r.get(6)?;
            let qty_scaled: i64 = r.get(7)?;
            let unit_cost_minor: i64 = r.get(8)?;
            let cogs_i128 =
                (i128::from(qty_scaled) * i128::from(unit_cost_minor) + (scale / 2)) / scale;
            Ok(FifoLayerConsumptionReportRow {
                consumption_id: id_str(&cid_b, 0)?,
                fulfilment_doc_no: r.get(1)?,
                so_doc_no: r.get(2)?,
                sku: r.get(3)?,
                product_name: r.get(4)?,
                warehouse_code: r.get(5)?,
                layer_id: id_str(&lid_b, 6)?,
                qty_consumed_scaled: qty_scaled,
                unit_cost_minor,
                cogs_minor: i64::try_from(cogs_i128).unwrap_or(0),
                currency_code: r.get(9)?,
                consumed_at_ms: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Lists all traced sales return lines (both restocked and non-restocked) with
/// aggregated FIFO restoration quantities and exact restored costs.
pub fn get_fifo_layer_returns(
    db: &Database,
    business_id: EntityId,
) -> Result<Vec<FifoLayerReturnReportRow>, StorageError> {
    let scale = i128::from(QUANTITY_SCALE);
    let mut stmt = db.connection().prepare(
        "SELECT
            r.document_number,
            f.doc_number,
            COALESCE(c.name, 'Walk-in Customer'),
            p.sku,
            p.name,
            COALESCE(w.code, 'Legacy Unallocated'),
            srl.quantity_scaled,
            srl.restock_flag,
            r.currency_code,
            srl.created_at,
            srl.return_id,
            srl.product_id
         FROM sales_return_line_links srl
         INNER JOIN returns r ON r.id = srl.return_id
         INNER JOIN sales_fulfilments f ON f.id = srl.fulfilment_id
         INNER JOIN sales_orders so ON so.id = f.so_id
         LEFT JOIN customers c ON c.id = so.customer_id
         INNER JOIN products p ON p.id = srl.product_id
         LEFT JOIN warehouses w ON w.id = f.warehouse_id
         WHERE srl.business_id = ?1
         ORDER BY srl.created_at DESC, r.document_number DESC, p.sku ASC",
    )?;
    struct LinkRow {
        return_doc_no: String,
        fulfilment_doc_no: String,
        customer_name: String,
        sku: String,
        product_name: String,
        warehouse_code: String,
        returned_qty_scaled: i64,
        restock_flag: i64,
        currency_code: String,
        returned_at_ms: i64,
        ret_id_b: Vec<u8>,
        prod_id_b: Vec<u8>,
    }
    let links: Vec<LinkRow> = stmt
        .query_map([business_id.as_bytes().as_slice()], |r| {
            Ok(LinkRow {
                return_doc_no: r.get(0)?,
                fulfilment_doc_no: r.get(1)?,
                customer_name: r.get(2)?,
                sku: r.get(3)?,
                product_name: r.get(4)?,
                warehouse_code: r.get(5)?,
                returned_qty_scaled: r.get(6)?,
                restock_flag: r.get(7)?,
                currency_code: r.get(8)?,
                returned_at_ms: r.get(9)?,
                ret_id_b: r.get(10)?,
                prod_id_b: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut lr_stmt = db.connection().prepare(
        "SELECT layer_id, qty_restored_scaled, unit_cost_minor
         FROM inventory_valuation_layer_returns
         WHERE business_id = ?1 AND return_id = ?2 AND product_id = ?3
         ORDER BY returned_at ASC, id ASC",
    )?;

    let mut out = Vec::with_capacity(links.len());
    for LinkRow {
        return_doc_no,
        fulfilment_doc_no,
        customer_name,
        sku,
        product_name,
        warehouse_code,
        returned_qty_scaled,
        restock_flag,
        currency_code,
        returned_at_ms,
        ret_id_b,
        prod_id_b,
    } in links
    {
        let restocked = restock_flag == 1;
        let mut layer_ids: Vec<String> = Vec::new();
        let mut restored_qty_scaled: i64 = 0;
        let mut restored_cost_i128: i128 = 0;

        if restocked {
            let restores = lr_stmt
                .query_map(
                    rusqlite::params![
                        business_id.as_bytes().as_slice(),
                        ret_id_b.as_slice(),
                        prod_id_b.as_slice()
                    ],
                    |r| {
                        let lid_b: Option<Vec<u8>> = r.get(0)?;
                        Ok((lid_b, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
                    },
                )?
                .collect::<Result<Vec<_>, _>>()?;
            for (lid_opt, qty, cost) in restores {
                if let Some(lid_b) = lid_opt {
                    layer_ids.push(id_str(&lid_b, 0)?);
                }
                restored_qty_scaled = restored_qty_scaled.saturating_add(qty);
                restored_cost_i128 += (i128::from(qty) * i128::from(cost) + (scale / 2)) / scale;
            }
        }

        let layer_id = if layer_ids.is_empty() {
            "None".to_owned()
        } else {
            layer_ids.join("; ")
        };

        out.push(FifoLayerReturnReportRow {
            return_doc_no,
            fulfilment_doc_no,
            customer_name,
            sku,
            product_name,
            layer_id,
            warehouse_code,
            returned_qty_scaled,
            restocked,
            restored_qty_scaled,
            restored_cost_minor: i64::try_from(restored_cost_i128).unwrap_or(0),
            currency_code,
            returned_at_ms,
        });
    }
    Ok(out)
}
