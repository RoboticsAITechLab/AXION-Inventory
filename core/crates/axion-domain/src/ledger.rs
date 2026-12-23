//! Immutable stock movement ledger types.

use crate::DomainError;

/// Canonical stock movement types persisted in the immutable `stock_movements` ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MovementType {
    /// Initial opening stock balance.
    OpeningStock,
    /// Incoming stock from a finalized supplier purchase receipt.
    PurchaseReceipt,
    /// Outgoing stock deducted by a finalized sale.
    Sale,
    /// Incoming restocked item from a customer return.
    CustomerReturn,
    /// Outgoing item returned to a supplier.
    SupplierReturn,
    /// Manual compensating stock adjustment (positive or negative).
    StockAdjustment,
    /// Write-off due to damaged goods (negative delta).
    DamagedGoods,
    /// Write-off due to expired goods (negative delta).
    ExpiredGoods,
}

impl MovementType {
    /// Returns the stable database representation string.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::OpeningStock => "OPENING_STOCK",
            Self::PurchaseReceipt => "PURCHASE_RECEIPT",
            Self::Sale => "SALE",
            Self::CustomerReturn => "CUSTOMER_RETURN",
            Self::SupplierReturn => "SUPPLIER_RETURN",
            Self::StockAdjustment => "STOCK_ADJUSTMENT",
            Self::DamagedGoods => "DAMAGED_GOODS",
            Self::ExpiredGoods => "EXPIRED_GOODS",
        }
    }

    /// Parses a database movement type code.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "OPENING_STOCK" => Ok(Self::OpeningStock),
            "PURCHASE_RECEIPT" => Ok(Self::PurchaseReceipt),
            "SALE" => Ok(Self::Sale),
            "CUSTOMER_RETURN" => Ok(Self::CustomerReturn),
            "SUPPLIER_RETURN" => Ok(Self::SupplierReturn),
            "STOCK_ADJUSTMENT" => Ok(Self::StockAdjustment),
            "DAMAGED_GOODS" => Ok(Self::DamagedGoods),
            "EXPIRED_GOODS" => Ok(Self::ExpiredGoods),
            other => Err(DomainError::UnknownMovementType(other.to_owned())),
        }
    }
}
