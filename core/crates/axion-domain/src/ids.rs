//! Locally generated UUIDv7 identifiers and UTC epoch millisecond timestamps.

use crate::DomainError;
use std::fmt;
use uuid::Uuid;

/// Time-ordered globally unique identifier (UUIDv7) generated locally offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(Uuid);

impl EntityId {
    /// Generates a new UUIDv7 using the local system clock and OS entropy.
    pub fn new_v7() -> Self {
        Self(Uuid::now_v7())
    }

    /// Wraps an existing raw 16-byte UUID representation.
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(Uuid::from_bytes(bytes))
    }

    /// Parses a 16-byte slice into an `EntityId`.
    pub fn from_slice(slice: &[u8]) -> Result<Self, DomainError> {
        let bytes: [u8; 16] = slice.try_into().map_err(|_| {
            DomainError::InvalidEntityId(format!("expected 16 bytes, got {}", slice.len()))
        })?;
        Ok(Self::from_bytes(bytes))
    }

    /// Parses a canonical hyphenated UUID string.
    pub fn parse_str(input: &str) -> Result<Self, DomainError> {
        let uuid =
            Uuid::parse_str(input).map_err(|e| DomainError::InvalidEntityId(e.to_string()))?;
        Ok(Self(uuid))
    }

    /// Returns the raw 16-byte UUID representation for compact SQLite `BLOB` storage.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        self.0.as_bytes()
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// UTC timestamp stored as Unix epoch milliseconds (`i64`).
///
/// Convert to the business timezone strictly at the presentation/reporting layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcTimestamp(i64);

impl UtcTimestamp {
    /// Creates a `UtcTimestamp` from Unix epoch milliseconds.
    pub const fn from_epoch_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// Captures the current system time in UTC epoch milliseconds.
    pub fn now() -> Self {
        let duration = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        Self(millis)
    }

    /// Returns the stored Unix epoch milliseconds.
    pub const fn epoch_millis(&self) -> i64 {
        self.0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn uuidv7_round_trips_bytes_and_string() {
        let id = EntityId::new_v7();
        let from_b = EntityId::from_slice(id.as_bytes()).unwrap();
        let from_s = EntityId::parse_str(&id.to_string()).unwrap();
        assert_eq!(id, from_b);
        assert_eq!(id, from_s);
    }

    #[test]
    fn rejects_invalid_entity_ids() {
        assert!(EntityId::from_slice(&[1, 2, 3]).is_err());
        assert!(EntityId::parse_str("not-a-uuid").is_err());
    }
}
