//! Atomic immutable stock movement ledger and projection maintenance.

use crate::StorageError;
use axion_domain::{EntityId, MovementType, Quantity, UtcTimestamp};
use rusqlite::{Transaction, params};

/// Parameters for appending a single immutable stock movement record.
#[derive(Debug, Clone)]
pub struct StockMovementEntry<'a> {
    /// Unique UUIDv7 movement ID.
    pub id: EntityId,
    /// Owning business ID.
    pub business_id: EntityId,
    /// Target product ID.
    pub product_id: EntityId,
    /// Canonical movement type.
    pub movement_type: MovementType,
    /// Signed fixed-point quantity delta (must be non-zero).
    pub quantity_delta: Quantity,
    /// Optional unit cost in minor currency units.
    pub unit_cost_minor: Option<i64>,
    /// Source document type (e.g., `"SALE"`, `"PURCHASE"`, `"ADJUSTMENT"`).
    pub source_document_type: &'a str,
    /// Optional source document UUIDv7.
    pub source_document_id: Option<EntityId>,
    /// Optional originating device UUIDv7.
    pub device_id: Option<EntityId>,
    /// Optional acting operator UUIDv7.
    pub actor_user_id: Option<EntityId>,
    /// Optional human-readable reason or note.
    pub reason: Option<&'a str>,
    /// UTC epoch milliseconds timestamp.
    pub created_at: UtcTimestamp,
}

/// Appends an immutable `stock_movements` row and updates `stock_balances`
/// atomically inside the caller's `BEGIN IMMEDIATE` transaction.
///
/// Returns the updated on-hand `Quantity`.
pub fn record_stock_movement(
    tx: &Transaction<'_>,
    entry: &StockMovementEntry<'_>,
) -> Result<Quantity, StorageError> {
    tx.execute(
        "INSERT INTO stock_movements (
            id, business_id, product_id, movement_type, quantity_delta_scaled,
            unit_cost_minor, source_document_type, source_document_id,
            device_id, actor_user_id, reason, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            entry.id.as_bytes().as_slice(),
            entry.business_id.as_bytes().as_slice(),
            entry.product_id.as_bytes().as_slice(),
            entry.movement_type.as_str(),
            entry.quantity_delta.scaled(),
            entry.unit_cost_minor,
            entry.source_document_type,
            entry.source_document_id.map(|id| *id.as_bytes()),
            entry.device_id.map(|id| *id.as_bytes()),
            entry.actor_user_id.map(|id| *id.as_bytes()),
            entry.reason,
            entry.created_at.epoch_millis(),
        ],
    )?;

    let current: i64 = tx
        .query_row(
            "SELECT on_hand_scaled FROM stock_balances WHERE business_id = ?1 AND product_id = ?2",
            params![
                entry.business_id.as_bytes().as_slice(),
                entry.product_id.as_bytes().as_slice(),
            ],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let updated = Quantity::from_scaled(current).checked_add(entry.quantity_delta)?;

    tx.execute(
        "INSERT INTO stock_balances (business_id, product_id, on_hand_scaled, last_movement_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (business_id, product_id) DO UPDATE SET
             on_hand_scaled = excluded.on_hand_scaled,
             last_movement_id = excluded.last_movement_id,
             updated_at = excluded.updated_at",
        params![
            entry.business_id.as_bytes().as_slice(),
            entry.product_id.as_bytes().as_slice(),
            updated.scaled(),
            entry.id.as_bytes().as_slice(),
            entry.created_at.epoch_millis(),
        ],
    )?;

    Ok(updated)
}

/// Computes the authoritative stock balance directly from `SUM(stock_movements)`
/// for reconciliation against `stock_balances`.
pub fn sum_ledger_balance(
    tx: &Transaction<'_>,
    business_id: EntityId,
    product_id: EntityId,
) -> Result<Quantity, StorageError> {
    let total: i64 = tx.query_row(
        "SELECT COALESCE(SUM(quantity_delta_scaled), 0)
         FROM stock_movements
         WHERE business_id = ?1 AND product_id = ?2",
        params![
            business_id.as_bytes().as_slice(),
            product_id.as_bytes().as_slice(),
        ],
        |row| row.get(0),
    )?;
    Ok(Quantity::from_scaled(total))
}
