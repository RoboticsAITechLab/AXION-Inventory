//! Integration tests for Phase 8: AES-256-GCM encrypted backups, L1/L2 verification,
//! pre-restore safety backups, retention guards, diagnostics, and maintenance.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    Database, DatabaseConfig, create_managed_backup, decrypt_backup_bytes, delete_managed_backup,
    encrypt_backup_bytes, ensure_default_business, get_backup_schedule, get_storage_status,
    list_backup_manifests, list_maintenance_history, list_recovery_history,
    restore_managed_backup_to_path, run_database_diagnostics, run_database_optimize,
    run_migrations, run_wal_checkpoint, save_backup_schedule, verify_managed_backup,
};
use tempfile::tempdir;

#[test]
fn aes_gcm_encrypt_decrypt_rejects_wrong_password_and_tampering() {
    let data = b"AXION sensitive sqlite backup payload";
    let enc = encrypt_backup_bytes(data, "StrongBackupPass9!").unwrap();
    assert!(enc.starts_with(b"AXENC1"));
    assert_ne!(&enc[..], &data[..]);

    let dec = decrypt_backup_bytes(&enc, "StrongBackupPass9!").unwrap();
    assert_eq!(dec, data);

    // Wrong passphrase must fail
    assert!(decrypt_backup_bytes(&enc, "WrongBackupPass9!").is_err());

    // Flipping a byte in ciphertext must fail auth tag verification
    let mut tampered = enc.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xFF;
    assert!(decrypt_backup_bytes(&tampered, "StrongBackupPass9!").is_err());
}

#[test]
fn encrypted_backup_l2_verify_restore_diagnostics_and_retention_guard() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("axion_live.db");
    let backup_dir = dir.path().join("backups");
    let safety_dir = dir.path().join("safety");
    let restore_target = dir.path().join("recovered.db");

    let mut db = Database::open(&db_path, DatabaseConfig::default()).unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "AXION DR Test", "INR", "Asia/Kolkata").unwrap();
    let biz_id = biz.id;

    // Create encrypted backup
    let b1 = create_managed_backup(
        &mut db,
        biz_id,
        "FULL",
        &backup_dir,
        Some("RecoveryPass2026!"),
    )
    .unwrap();
    assert!(b1.is_encrypted);
    assert_eq!(b1.verification_status, "VERIFIED_L1");
    let b1_id = EntityId::parse_str(&b1.id).unwrap();

    // Level 2 isolated restore verification requires passphrase and passes
    assert!(verify_managed_backup(&mut db, biz_id, b1_id, true, None).is_err());
    let ver =
        verify_managed_backup(&mut db, biz_id, b1_id, true, Some("RecoveryPass2026!")).unwrap();
    assert_eq!(ver.status, "VERIFIED_L2");
    assert!(ver.checksum_ok);

    // Deleting the ONLY remaining valid backup must be blocked
    assert!(delete_managed_backup(&mut db, biz_id, b1_id).is_err());

    // Controlled restore creates a pre-restore safety backup and produces a valid recovered DB
    let rec = restore_managed_backup_to_path(
        &mut db,
        biz_id,
        b1_id,
        &restore_target,
        &safety_dir,
        Some("RecoveryPass2026!"),
        None,
    )
    .unwrap();
    assert_eq!(rec.status, "COMPLETED");
    assert!(restore_target.exists());
    assert!(rec.safety_backup_path.is_some());
    assert_eq!(list_recovery_history(&db, biz_id).unwrap().len(), 1);
    assert!(list_backup_manifests(&db, biz_id).unwrap().len() >= 2);

    // Now that a second backup exists, deleting b1 is permitted
    delete_managed_backup(&mut db, biz_id, b1_id).unwrap();

    // Schedule persistence
    let sched = save_backup_schedule(
        &mut db,
        biz_id,
        true,
        "WEEKLY",
        backup_dir.to_str().unwrap(),
        3,
        14,
        true,
    )
    .unwrap();
    assert!(sched.enabled);
    assert_eq!(sched.frequency, "WEEKLY");
    assert_eq!(
        get_backup_schedule(&mut db, biz_id, backup_dir.to_str().unwrap())
            .unwrap()
            .max_backups,
        14
    );

    // Diagnostics, WAL checkpoint, optimize & storage status
    let diag = run_database_diagnostics(&mut db, biz_id, Some(&db_path)).unwrap();
    assert_eq!(diag.overall_status, "Healthy");
    assert_eq!(diag.foreign_key_violations, 0);
    assert!(diag.db_size_bytes > 0);

    let cp = run_wal_checkpoint(&mut db, biz_id).unwrap();
    assert_eq!(cp.operation, "WAL_CHECKPOINT");
    let opt = run_database_optimize(&mut db, biz_id).unwrap();
    assert_eq!(opt.status, "OK");
    assert!(list_maintenance_history(&db, biz_id).unwrap().len() >= 3);

    let storage = get_storage_status(&db, biz_id, Some(&db_path)).unwrap();
    assert!(storage.backup_count >= 1);
    assert!(storage.db_size_bytes > 0);
}
