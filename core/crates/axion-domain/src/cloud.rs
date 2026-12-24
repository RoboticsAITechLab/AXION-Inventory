//! Cloud-ready architecture contracts (Desktop-Only vs future Desktop + Cloud).
//!
//! Pure domain contracts defining tenant isolation, entity versioning, sync
//! envelopes, conflict resolution strategies, and idempotency metadata.
//! No network calls or cloud execution occur in Part 1.

use crate::DomainError;

/// Operating model for an AXION Inventory installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingMode {
    /// Local SQLite only, 100% offline, no cloud dependency.
    DesktopOnly,
    /// Configured for future optional cloud sync/backup (inactive until cloud phase).
    CloudReady,
}

impl OperatingMode {
    /// Canonical uppercase SQL string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DesktopOnly => "DESKTOP_ONLY",
            Self::CloudReady => "CLOUD_READY",
        }
    }

    /// Parses operating mode string.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "DESKTOP_ONLY" => Ok(Self::DesktopOnly),
            "CLOUD_READY" => Ok(Self::CloudReady),
            other => Err(DomainError::Validation {
                field: "operating_mode",
                message: format!("unsupported operating mode: {other}"),
            }),
        }
    }
}

/// Strategy contract for resolving future multi-device sync conflicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictStrategy {
    /// Preserve both versions and require explicit operator resolution.
    ManualReview,
    /// Server-authoritative version wins for reference data.
    ServerWins,
    /// Ledger entries are append-only and never overwritten.
    AppendOnlyMerge,
}

/// Synchronization metadata attached to future cloud-replicated entities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncEnvelopeMeta {
    /// Tenant / business UUID.
    pub tenant_id: String,
    /// Monotonic entity version.
    pub entity_version: i64,
    /// Originating device identifier.
    pub device_id: String,
    /// Idempotency key preventing duplicate cloud ingestion.
    pub idempotency_key: String,
    /// UTC epoch milliseconds when emitted.
    pub emitted_at_ms: i64,
    /// Conflict policy applicable to this entity class.
    pub conflict_strategy: ConflictStrategy,
}

/// Validates a future optional cloud endpoint URL (must use HTTPS when provided).
pub fn validate_cloud_endpoint(url: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(raw) = url.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if !raw.starts_with("https://") {
        return Err(DomainError::Validation {
            field: "sync_endpoint_url",
            message: "cloud sync endpoint must use HTTPS".to_string(),
        });
    }
    Ok(Some(raw.to_string()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn operating_mode_and_https_endpoint_validation() {
        assert_eq!(
            OperatingMode::parse("DESKTOP_ONLY").unwrap(),
            OperatingMode::DesktopOnly
        );
        assert_eq!(
            OperatingMode::parse("cloud_ready").unwrap(),
            OperatingMode::CloudReady
        );
        assert!(OperatingMode::parse("invalid").is_err());

        assert!(validate_cloud_endpoint(None).unwrap().is_none());
        assert!(validate_cloud_endpoint(Some("http://insecure.example")).is_err());
        assert_eq!(
            validate_cloud_endpoint(Some("https://api.example.com")).unwrap(),
            Some("https://api.example.com".to_string())
        );
    }
}
