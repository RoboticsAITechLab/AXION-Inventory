//! Transactional inventory management, movement recording, history, and reconciliation.
//!
//! Policy neutrality:
//! - Does NOT calculate FIFO or Weighted Average valuation.
//! - Does NOT silently block or endorse negative stock beyond existing product rules.
//! - Never edits or deletes committed `stock_movements` rows.

use crate::{Database, StorageError};
use axion_domain::inventory::{
    StockStatus, validate_idempotency_key, validate_non_zero_delta, validate_optional_reason,
    validate_positive_quantity, validate_required_reason,
};
use axion_domain::{EntityId, MovementType, Quantity, UtcTimestamp};
use rusqlite::{OptionalExtension, Transaction, params};

/// Filter for inventory stock status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockStatusFilter {
    /// All active products.
    All,
    /// Available stock > reorder threshold (or > 0 if reorder is 0).
    InStock,
    /// Available stock > 0 and <= reorder threshold.
    LowStock,
    /// Available stock <= 0.
    OutOfStock,
}

/// Sort columns for inventory catalogue listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventorySortField {
    /// Sort by product name.
    Name,
    /// Sort by SKU.
    Sku,
    /// Sort by current on-hand quantity.
    OnHand,
    /// Sort by last movement timestamp.
    LastMovement,
}

/// Real database counts for the Inventory Overview screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryOverview {
    /// Total active (non-archived) products.
    pub total_active_products: i64,
    /// Products with `StockStatus::InStock`.
    pub in_stock_products: i64,
    /// Products with `StockStatus::LowStock`.
    pub low_stock_products: i64,
    /// Products with `StockStatus::OutOfStock`.
    pub out_of_stock_products: i64,
    /// Total committed rows in `stock_movements`.
    pub total_movements: i64,
    /// Total positive on-hand quantity across active products (scaled by 10,000).
    pub total_stock_quantity_scaled: i64,
    /// Total cost-basis inventory value in minor units (`on_hand * cost_price`).
    pub estimated_cost_value_minor: i64,
    /// Active warehouse count.
    pub warehouse_count: i64,
    /// Open (pending) stock verification session count.
    pub pending_verifications: i64,
}

/// Inventory catalogue row combining product metadata and materialized balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryItemRecord {
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product name.
    pub name: String,
    /// Normalized SKU.
    pub sku: String,
    /// Optional barcode string.
    pub barcode: Option<String>,
    /// Optional category name.
    pub category_name: Option<String>,
    /// Unit code (e.g., `PCS`, `KG`).
    pub unit_code: String,
    /// Current materialized stock (`qty * 10,000`).
    pub on_hand_scaled: i64,
    /// Product reorder threshold (`qty * 10,000`).
    pub reorder_level_scaled: i64,
    /// Derived status code (`IN_STOCK`, `LOW_STOCK`, `OUT_OF_STOCK`).
    pub stock_status: String,
    /// Timestamp of latest stock movement (UTC epoch ms), if any.
    pub last_movement_at: Option<i64>,
}

/// Paginated inventory listing.
#[derive(Debug, Clone)]
pub struct InventoryPage {
    /// Rows on the requested page.
    pub items: Vec<InventoryItemRecord>,
    /// Total matching active products.
    pub total_count: i64,
    /// 1-based page index.
    pub page: u32,
    /// Page size.
    pub page_size: u32,
}

/// Query parameters for database-side inventory search, filtering, sorting, and pagination.
#[derive(Debug, Clone)]
pub struct InventoryQuery<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Optional substring search across product name, SKU, or barcode.
    pub search: Option<&'a str>,
    /// Optional category filter.
    pub category_id: Option<EntityId>,
    /// Stock status filter.
    pub status: StockStatusFilter,
    /// Sort column.
    pub sort_by: InventorySortField,
    /// Ascending (`true`) or descending (`false`).
    pub ascending: bool,
    /// 1-based page index.
    pub page: u32,
    /// Page size (`1..=200`).
    pub page_size: u32,
}

/// Stored stock movement row joined with product identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockMovementView {
    /// Movement UUIDv7.
    pub id: EntityId,
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product name.
    pub product_name: String,
    /// Product SKU.
    pub sku: String,
    /// Unit code.
    pub unit_code: String,
    /// Movement type code.
    pub movement_type: String,
    /// Signed quantity change (`qty * 10,000`).
    pub quantity_delta_scaled: i64,
    /// Quantity before this movement (nullable for pre-v3 rows).
    pub previous_quantity_scaled: Option<i64>,
    /// Quantity after this movement (nullable for pre-v3 rows).
    pub resulting_quantity_scaled: Option<i64>,
    /// Source document type string.
    pub source_document_type: String,
    /// Reason / notes string.
    pub reason: Option<String>,
    /// UTC epoch milliseconds timestamp.
    pub created_at: i64,
    /// True if this movement was returned from an idempotency replay.
    pub was_idempotent_replay: bool,
}

/// Paginated movement history result.
#[derive(Debug, Clone)]
pub struct MovementPage {
    /// Movements on this page.
    pub items: Vec<StockMovementView>,
    /// Total matching movement rows.
    pub total_count: i64,
    /// 1-based page index.
    pub page: u32,
    /// Page size.
    pub page_size: u32,
}

/// Query parameters for movement history.
#[derive(Debug, Clone)]
pub struct MovementHistoryQuery<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Optional product filter.
    pub product_id: Option<EntityId>,
    /// Optional movement type code filter.
    pub movement_type: Option<&'a str>,
    /// Optional search across product name, SKU, or reason.
    pub search: Option<&'a str>,
    /// Optional inclusive start UTC epoch ms.
    pub from_timestamp_ms: Option<i64>,
    /// Optional inclusive end UTC epoch ms.
    pub to_timestamp_ms: Option<i64>,
    /// 1-based page index.
    pub page: u32,
    /// Page size (`1..=200`).
    pub page_size: u32,
}

/// Product stock detail snapshot with recent movements.
#[derive(Debug, Clone)]
pub struct ProductStockDetail {
    /// Current inventory row summary.
    pub item: InventoryItemRecord,
    /// Most recent stock movements (up to 20).
    pub recent_movements: Vec<StockMovementView>,
}

/// Single reconciliation discrepancy between `stock_balances` and `SUM(stock_movements)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconciliationDiscrepancy {
    /// Product UUIDv7.
    pub product_id: EntityId,
    /// Product SKU.
    pub sku: String,
    /// Product name.
    pub name: String,
    /// Stored balance in `stock_balances`.
    pub stored_balance_scaled: i64,
    /// Authoritative sum from `stock_movements`.
    pub ledger_balance_scaled: i64,
    /// `stored_balance_scaled - ledger_balance_scaled`.
    pub difference_scaled: i64,
}

/// Read-only reconciliation report (never modifies historical records).
#[derive(Debug, Clone)]
pub struct ReconciliationReport {
    /// Total products checked.
    pub products_checked: i64,
    /// List of discrepancies detected (`empty` means ledger and balances match 100%).
    pub discrepancies: Vec<ReconciliationDiscrepancy>,
}

/// Input payload for executing a manual inventory movement.
#[derive(Debug, Clone)]
pub struct InventoryMovementInput<'a> {
    /// Active business ID.
    pub business_id: EntityId,
    /// Target product ID.
    pub product_id: EntityId,
    /// Signed or unsigned fixed-point quantity depending on operation.
    pub quantity_scaled: i64,
    /// Reason / reference text.
    pub reason: Option<&'a str>,
    /// Optional idempotency key preventing duplicate submissions.
    pub idempotency_key: Option<&'a str>,
}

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

fn map_movement_row(row: &rusqlite::Row<'_>) -> Result<StockMovementView, rusqlite::Error> {
    Ok(StockMovementView {
        id: read_id(row.get(0)?)?,
        product_id: read_id(row.get(1)?)?,
        product_name: row.get(2)?,
        sku: row.get(3)?,
        unit_code: row.get(4)?,
        movement_type: row.get(5)?,
        quantity_delta_scaled: row.get(6)?,
        previous_quantity_scaled: row.get(7)?,
        resulting_quantity_scaled: row.get(8)?,
        source_document_type: row.get(9)?,
        reason: row.get(10)?,
        created_at: row.get(11)?,
        was_idempotent_replay: false,
    })
}

fn fetch_movement_by_id(
    tx: &Transaction<'_>,
    business_id: EntityId,
    movement_id: EntityId,
) -> Result<StockMovementView, StorageError> {
    let sql = "SELECT
            m.id, m.product_id, p.name, p.sku, u.code,
            m.movement_type, m.quantity_delta_scaled,
            m.previous_quantity_scaled, m.resulting_quantity_scaled,
            m.source_document_type, m.reason, m.created_at
         FROM stock_movements m
         INNER JOIN products p ON p.id = m.product_id
         INNER JOIN units u ON u.id = p.unit_id
         WHERE m.id = ?1 AND m.business_id = ?2";
    tx.query_row(
        sql,
        params![
            movement_id.as_bytes().as_slice(),
            business_id.as_bytes().as_slice(),
        ],
        map_movement_row,
    )
    .map_err(StorageError::Sqlite)
}

#[allow(clippy::too_many_arguments)]
fn execute_movement(
    db: &mut Database,
    business_id: EntityId,
    product_id: EntityId,
    movement_type: MovementType,
    signed_delta: Quantity,
    source_document_type: &str,
    reason: Option<String>,
    idempotency_key: Option<String>,
) -> Result<StockMovementView, StorageError> {
    db.with_write_tx(|tx| {
        // 1. Idempotency replay check before mutating state.
        if let Some(ref key) = idempotency_key {
            let existing_id: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT id FROM stock_movements WHERE business_id = ?1 AND idempotency_key = ?2",
                    params![business_id.as_bytes().as_slice(), key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id_bytes) = existing_id {
                let mut replay = fetch_movement_by_id(tx, business_id, read_id(id_bytes)?)?;
                replay.was_idempotent_replay = true;
                return Ok(replay);
            }
        }

        // 2. Verify product belongs to active business and is not archived.
        let active: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM products WHERE id = ?1 AND business_id = ?2 AND deleted_at IS NULL",
                params![product_id.as_bytes().as_slice(), business_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        if active.is_none() {
            return Err(StorageError::NotFound(
                "Product does not exist in the active business or is archived.".to_owned(),
            ));
        }

        // 3. Enforce single opening stock entry per product.
        if movement_type == MovementType::OpeningStock {
            let has_opening: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM stock_movements
                     WHERE business_id = ?1 AND product_id = ?2 AND movement_type = 'OPENING_STOCK'",
                    params![business_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .optional()?;
            if has_opening.is_some() {
                return Err(StorageError::Conflict(
                    "Opening stock has already been recorded for this product. Use Stock Adjustment or Stock-In instead."
                        .to_owned(),
                ));
            }
        }

        // 4. Read current balance and compute resulting balance with checked arithmetic.
        let prev_scaled: i64 = tx
            .query_row(
                "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
                params![business_id.as_bytes().as_slice(), product_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let resulting = Quantity::from_scaled(prev_scaled).checked_add(signed_delta)?;

        // 5. Insert immutable ledger movement.
        let movement_id = EntityId::new_v7();
        let now = UtcTimestamp::now().epoch_millis();
        tx.execute(
            "INSERT INTO stock_movements (
                id, business_id, product_id, movement_type, quantity_delta_scaled,
                previous_quantity_scaled, resulting_quantity_scaled,
                source_document_type, idempotency_key, reason, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                movement_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                movement_type.as_str(),
                signed_delta.scaled(),
                prev_scaled,
                resulting.scaled(),
                source_document_type,
                idempotency_key.as_deref(),
                reason.as_deref(),
                now,
            ],
        )?;

        // 6. Atomically update materialized stock_balances projection.
        tx.execute(
            "INSERT INTO stock_balances (business_id, product_id, on_hand_scaled, last_movement_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (business_id, product_id) DO UPDATE SET
                 on_hand_scaled = excluded.on_hand_scaled,
                 last_movement_id = excluded.last_movement_id,
                 updated_at = excluded.updated_at",
            params![
                business_id.as_bytes().as_slice(),
                product_id.as_bytes().as_slice(),
                resulting.scaled(),
                movement_id.as_bytes().as_slice(),
                now,
            ],
        )?;

        // 7. Write immutable audit log entry inside the same transaction.
        let audit_summary = format!(
            r#"{{"movement_type":"{}","delta":{},"prev":{},"next":{}}}"#,
            movement_type.as_str(),
            signed_delta.scaled(),
            prev_scaled,
            resulting.scaled()
        );
        tx.execute(
            "INSERT INTO audit_logs (id, business_id, action, entity_type, entity_id, summary_json, created_at)
             VALUES (?1, ?2, ?3, 'PRODUCT', ?4, ?5, ?6)",
            params![
                EntityId::new_v7().as_bytes().as_slice(),
                business_id.as_bytes().as_slice(),
                format!("INVENTORY_{}", movement_type.as_str()),
                product_id.as_bytes().as_slice(),
                audit_summary,
                now,
            ],
        )?;

        fetch_movement_by_id(tx, business_id, movement_id)
    })
}

/// Records opening stock for a product (prevents duplicates).
pub fn record_opening_stock(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let qty = validate_positive_quantity("quantity", Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_optional_reason(input.reason)?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::OpeningStock,
        qty,
        "OPENING_STOCK",
        reason,
        key,
    )
}

/// Records manual stock-in (requires positive quantity and reason/reference).
pub fn record_stock_in(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let qty = validate_positive_quantity("quantity", Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_required_reason(input.reason.unwrap_or(""))?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::StockAdjustment,
        qty,
        "MANUAL_STOCK_IN",
        Some(reason),
        key,
    )
}

/// Records manual stock-out (policy-neutral regarding negative stock).
pub fn record_stock_out(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let qty = validate_positive_quantity("quantity", Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_required_reason(input.reason.unwrap_or(""))?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    let neg = qty.checked_neg()?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::StockAdjustment,
        neg,
        "MANUAL_STOCK_OUT",
        Some(reason),
        key,
    )
}

/// Records a signed stock adjustment (non-zero delta, mandatory reason).
pub fn record_stock_adjustment(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let delta = validate_non_zero_delta(Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_required_reason(input.reason.unwrap_or(""))?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::StockAdjustment,
        delta,
        "STOCK_ADJUSTMENT",
        Some(reason),
        key,
    )
}

/// Records damaged goods as a stock-reducing movement (mandatory reason).
pub fn record_damaged_goods(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let qty = validate_positive_quantity("quantity", Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_required_reason(input.reason.unwrap_or(""))?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    let neg = qty.checked_neg()?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::DamagedGoods,
        neg,
        "DAMAGED_GOODS",
        Some(reason),
        key,
    )
}

/// Records expired goods as a stock-reducing movement (mandatory reason).
pub fn record_expired_goods(
    db: &mut Database,
    input: &InventoryMovementInput<'_>,
) -> Result<StockMovementView, StorageError> {
    let qty = validate_positive_quantity("quantity", Quantity::from_scaled(input.quantity_scaled))?;
    let reason = validate_required_reason(input.reason.unwrap_or(""))?;
    let key = validate_idempotency_key(input.idempotency_key)?;
    let neg = qty.checked_neg()?;
    execute_movement(
        db,
        input.business_id,
        input.product_id,
        MovementType::ExpiredGoods,
        neg,
        "EXPIRED_GOODS",
        Some(reason),
        key,
    )
}

/// Returns real database-backed inventory overview counts (no fabricated valuation).
pub fn get_inventory_overview(
    db: &Database,
    business_id: EntityId,
) -> Result<InventoryOverview, StorageError> {
    let (total, in_stock, low_stock, out_of_stock): (i64, i64, i64, i64) = db
        .connection()
        .query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN COALESCE(sb.on_hand_scaled, 0) > 0 AND (p.reorder_level_scaled = 0 OR COALESCE(sb.on_hand_scaled, 0) > p.reorder_level_scaled) THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN COALESCE(sb.on_hand_scaled, 0) > 0 AND p.reorder_level_scaled > 0 AND COALESCE(sb.on_hand_scaled, 0) <= p.reorder_level_scaled THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN COALESCE(sb.on_hand_scaled, 0) <= 0 THEN 1 ELSE 0 END), 0)
             FROM products p
             LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
             WHERE p.business_id = ?1 AND p.deleted_at IS NULL AND p.is_active = 1",
            [business_id.as_bytes().as_slice()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

    let total_movements: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM stock_movements WHERE business_id = ?1",
        [business_id.as_bytes().as_slice()],
        |r| r.get(0),
    )?;

    let (total_qty_scaled, total_value_minor): (i64, i64) = db.connection().query_row(
        "SELECT
            COALESCE(SUM(CASE WHEN COALESCE(sb.on_hand_scaled, 0) > 0 THEN sb.on_hand_scaled ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN COALESCE(sb.on_hand_scaled, 0) > 0 THEN (sb.on_hand_scaled * p.cost_price_minor + 5000) / 10000 ELSE 0 END), 0)
         FROM products p
         LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
         WHERE p.business_id = ?1 AND p.deleted_at IS NULL AND p.is_active = 1",
        [business_id.as_bytes().as_slice()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let warehouse_count: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM warehouses WHERE business_id = ?1 AND is_active = 1",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let pending_verifications: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM stock_verifications WHERE business_id = ?1 AND status = 'OPEN'",
            [business_id.as_bytes().as_slice()],
            |r| r.get(0),
        )
        .unwrap_or(0);

    Ok(InventoryOverview {
        total_active_products: total,
        in_stock_products: in_stock,
        low_stock_products: low_stock,
        out_of_stock_products: out_of_stock,
        total_movements,
        total_stock_quantity_scaled: total_qty_scaled,
        estimated_cost_value_minor: total_value_minor,
        warehouse_count,
        pending_verifications,
    })
}

/// Queries inventory catalogue with database-side search, filtering, sorting, and pagination.
pub fn list_inventory(
    db: &Database,
    query: &InventoryQuery<'_>,
) -> Result<InventoryPage, StorageError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, 200);
    let offset = i64::from(page - 1) * i64::from(page_size);

    let search_pattern = query
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let status_clause = match query.status {
        StockStatusFilter::All => "",
        StockStatusFilter::OutOfStock => "AND COALESCE(sb.on_hand_scaled, 0) <= 0",
        StockStatusFilter::LowStock => {
            "AND COALESCE(sb.on_hand_scaled, 0) > 0 AND p.reorder_level_scaled > 0 AND COALESCE(sb.on_hand_scaled, 0) <= p.reorder_level_scaled"
        }
        StockStatusFilter::InStock => {
            "AND COALESCE(sb.on_hand_scaled, 0) > 0 AND (p.reorder_level_scaled = 0 OR COALESCE(sb.on_hand_scaled, 0) > p.reorder_level_scaled)"
        }
    };

    let order_col = match query.sort_by {
        InventorySortField::Name => "p.name",
        InventorySortField::Sku => "p.sku",
        InventorySortField::OnHand => "COALESCE(sb.on_hand_scaled, 0)",
        InventorySortField::LastMovement => "COALESCE(sb.updated_at, 0)",
    };
    let order_dir = if query.ascending { "ASC" } else { "DESC" };

    let conditions = format!(
        "p.business_id = ?1 AND p.deleted_at IS NULL AND p.is_active = 1 {status_clause}
         AND (?2 IS NULL OR lower(p.name) LIKE ?2 OR lower(p.sku) LIKE ?2 OR lower(COALESCE(p.barcode, '')) LIKE ?2)
         AND (?3 IS NULL OR p.category_id = ?3)"
    );
    let cat_bytes = query.category_id.map(|c| *c.as_bytes());

    let count_sql = format!(
        "SELECT COUNT(*) FROM products p
         LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
         WHERE {conditions}"
    );
    let total_count: i64 = db.connection().query_row(
        &count_sql,
        params![
            query.business_id.as_bytes().as_slice(),
            search_pattern.as_deref(),
            cat_bytes,
        ],
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT
            p.id, p.name, p.sku, p.barcode, c.name, u.code,
            COALESCE(sb.on_hand_scaled, 0), p.reorder_level_scaled, sb.updated_at
         FROM products p
         INNER JOIN units u ON u.id = p.unit_id
         LEFT JOIN categories c ON c.id = p.category_id
         LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
         WHERE {conditions}
         ORDER BY {order_col} {order_dir}
         LIMIT ?4 OFFSET ?5"
    );

    let mut stmt = db.connection().prepare(&list_sql)?;
    let rows = stmt.query_map(
        params![
            query.business_id.as_bytes().as_slice(),
            search_pattern.as_deref(),
            cat_bytes,
            i64::from(page_size),
            offset,
        ],
        |row| {
            let on_hand: i64 = row.get(6)?;
            let reorder: i64 = row.get(7)?;
            let status = StockStatus::compute(
                Quantity::from_scaled(on_hand),
                Quantity::from_scaled(reorder),
            );
            Ok(InventoryItemRecord {
                product_id: read_id(row.get(0)?)?,
                name: row.get(1)?,
                sku: row.get(2)?,
                barcode: row.get(3)?,
                category_name: row.get(4)?,
                unit_code: row.get(5)?,
                on_hand_scaled: on_hand,
                reorder_level_scaled: reorder,
                stock_status: status.as_str().to_owned(),
                last_movement_at: row.get(8)?,
            })
        },
    )?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }

    Ok(InventoryPage {
        items,
        total_count,
        page,
        page_size,
    })
}

/// Fetches stock detail and recent 20 movements for a single product.
pub fn get_product_stock_detail(
    db: &Database,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<Option<ProductStockDetail>, StorageError> {
    let item = db
        .connection()
        .query_row(
            "SELECT
                p.id, p.name, p.sku, p.barcode, c.name, u.code,
                COALESCE(sb.on_hand_scaled, 0), p.reorder_level_scaled, sb.updated_at
             FROM products p
             INNER JOIN units u ON u.id = p.unit_id
             LEFT JOIN categories c ON c.id = p.category_id
             LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
             WHERE p.id = ?1 AND p.business_id = ?2",
            params![
                product_id.as_bytes().as_slice(),
                business_id.as_bytes().as_slice()
            ],
            |row| {
                let on_hand: i64 = row.get(6)?;
                let reorder: i64 = row.get(7)?;
                let status = StockStatus::compute(
                    Quantity::from_scaled(on_hand),
                    Quantity::from_scaled(reorder),
                );
                Ok(InventoryItemRecord {
                    product_id: read_id(row.get(0)?)?,
                    name: row.get(1)?,
                    sku: row.get(2)?,
                    barcode: row.get(3)?,
                    category_name: row.get(4)?,
                    unit_code: row.get(5)?,
                    on_hand_scaled: on_hand,
                    reorder_level_scaled: reorder,
                    stock_status: status.as_str().to_owned(),
                    last_movement_at: row.get(8)?,
                })
            },
        )
        .optional()?;

    let Some(item) = item else {
        return Ok(None);
    };

    let page = list_stock_movements(
        db,
        &MovementHistoryQuery {
            business_id,
            product_id: Some(product_id),
            movement_type: None,
            search: None,
            from_timestamp_ms: None,
            to_timestamp_ms: None,
            page: 1,
            page_size: 20,
        },
    )?;

    Ok(Some(ProductStockDetail {
        item,
        recent_movements: page.items,
    }))
}

/// Queries stock movement history with database-side filtering and pagination.
pub fn list_stock_movements(
    db: &Database,
    query: &MovementHistoryQuery<'_>,
) -> Result<MovementPage, StorageError> {
    let page = query.page.max(1);
    let page_size = query.page_size.clamp(1, 200);
    let offset = i64::from(page - 1) * i64::from(page_size);

    let search_pattern = query
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let prod_bytes = query.product_id.map(|p| *p.as_bytes());
    let mov_type = query.movement_type.map(str::trim).filter(|s| !s.is_empty());

    let conditions = "m.business_id = ?1
        AND (?2 IS NULL OR m.product_id = ?2)
        AND (?3 IS NULL OR m.movement_type = ?3)
        AND (?4 IS NULL OR lower(p.name) LIKE ?4 OR lower(p.sku) LIKE ?4 OR lower(COALESCE(m.reason, '')) LIKE ?4)
        AND (?5 IS NULL OR m.created_at >= ?5)
        AND (?6 IS NULL OR m.created_at <= ?6)";

    let count_sql = format!(
        "SELECT COUNT(*) FROM stock_movements m
         INNER JOIN products p ON p.id = m.product_id
         WHERE {conditions}"
    );
    let total_count: i64 = db.connection().query_row(
        &count_sql,
        params![
            query.business_id.as_bytes().as_slice(),
            prod_bytes,
            mov_type,
            search_pattern.as_deref(),
            query.from_timestamp_ms,
            query.to_timestamp_ms,
        ],
        |r| r.get(0),
    )?;

    let list_sql = format!(
        "SELECT
            m.id, m.product_id, p.name, p.sku, u.code,
            m.movement_type, m.quantity_delta_scaled,
            m.previous_quantity_scaled, m.resulting_quantity_scaled,
            m.source_document_type, m.reason, m.created_at
         FROM stock_movements m
         INNER JOIN products p ON p.id = m.product_id
         INNER JOIN units u ON u.id = p.unit_id
         WHERE {conditions}
         ORDER BY m.created_at DESC, m.rowid DESC
         LIMIT ?7 OFFSET ?8"
    );

    let mut stmt = db.connection().prepare(&list_sql)?;
    let rows = stmt.query_map(
        params![
            query.business_id.as_bytes().as_slice(),
            prod_bytes,
            mov_type,
            search_pattern.as_deref(),
            query.from_timestamp_ms,
            query.to_timestamp_ms,
            i64::from(page_size),
            offset,
        ],
        map_movement_row,
    )?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }

    Ok(MovementPage {
        items,
        total_count,
        page,
        page_size,
    })
}

/// Read-only reconciliation comparing stored `stock_balances` against `SUM(stock_movements)`.
/// Never modifies historical records.
pub fn reconcile_inventory(
    db: &Database,
    business_id: EntityId,
) -> Result<ReconciliationReport, StorageError> {
    let products_checked: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM products WHERE business_id = ?1",
        [business_id.as_bytes().as_slice()],
        |r| r.get(0),
    )?;

    let mut stmt = db.connection().prepare(
        "SELECT
            p.id, p.sku, p.name,
            COALESCE(sb.on_hand_scaled, 0) AS stored_bal,
            COALESCE(SUM(m.quantity_delta_scaled), 0) AS ledger_bal
         FROM products p
         LEFT JOIN stock_balances sb ON sb.business_id = p.business_id AND sb.product_id = p.id
         LEFT JOIN stock_movements m ON m.business_id = p.business_id AND m.product_id = p.id
         WHERE p.business_id = ?1
         GROUP BY p.id
         HAVING stored_bal != ledger_bal",
    )?;

    let rows = stmt.query_map([business_id.as_bytes().as_slice()], |row| {
        let stored: i64 = row.get(3)?;
        let ledger: i64 = row.get(4)?;
        Ok(ReconciliationDiscrepancy {
            product_id: read_id(row.get(0)?)?,
            sku: row.get(1)?,
            name: row.get(2)?,
            stored_balance_scaled: stored,
            ledger_balance_scaled: ledger,
            difference_scaled: stored.saturating_sub(ledger),
        })
    })?;

    let mut discrepancies = Vec::new();
    for row in rows {
        discrepancies.push(row?);
    }

    Ok(ReconciliationReport {
        products_checked,
        discrepancies,
    })
}
