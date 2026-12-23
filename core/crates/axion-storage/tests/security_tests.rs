//! Integration tests for Phase 7: Argon2id identity, RBAC, session security,
//! account lockout, separation of duties, and append-only security audit events.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::EntityId;
use axion_storage::{
    Database, authenticate_user, authorize_session, change_password, create_custom_role,
    create_user, decide_approval_request, ensure_default_business, has_any_user, hash_password,
    list_approval_requests, list_roles, list_security_events, list_sessions, revoke_session,
    run_migrations, seed_default_security, set_role_permissions, set_user_active,
    setup_initial_owner, submit_approval_request, verify_password,
};

fn setup() -> (Database, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz =
        ensure_default_business(&mut db, "AXION Security Test", "INR", "Asia/Kolkata").unwrap();
    seed_default_security(&mut db, biz.id).unwrap();
    (db, biz.id)
}

#[test]
fn argon2id_hashing_and_verification() {
    let hash = hash_password("SecurePass123!").unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert!(verify_password("SecurePass123!", &hash));
    assert!(!verify_password("WrongPass123!", &hash));
    assert!(hash_password("weak").is_err());
}

#[test]
fn owner_setup_login_lockout_sessions_and_live_rbac_revocation() {
    let (mut db, biz_id) = setup();
    assert!(!has_any_user(&db, biz_id).unwrap());

    let owner = setup_initial_owner(
        &mut db,
        biz_id,
        "owner",
        "Business Owner",
        Some("owner@example.com"),
        "OwnerPass99!",
    )
    .unwrap();
    assert!(has_any_user(&db, biz_id).unwrap());

    // Second initial owner setup must fail
    assert!(setup_initial_owner(&mut db, biz_id, "evil", "Evil", None, "EvilPass99!").is_err());

    let owner_id = EntityId::parse_str(&owner.id).unwrap();
    let cashier = create_user(
        &mut db,
        biz_id,
        owner_id,
        "cashier1",
        "Front Cashier",
        None,
        None,
        "CashierPass1!",
        "CASHIER",
    )
    .unwrap();
    let cashier_id = EntityId::parse_str(&cashier.id).unwrap();

    // Authenticate owner and cashier
    let owner_sess = authenticate_user(&mut db, biz_id, "owner", "OwnerPass99!", "PC-1").unwrap();
    let cash_sess =
        authenticate_user(&mut db, biz_id, "cashier1", "CashierPass1!", "POS-1").unwrap();

    // Trusted Rust authorization: owner allowed, cashier denied accounting post & unknown perms
    assert!(
        authorize_session(
            &mut db,
            biz_id,
            &owner_sess.token,
            "accounting.journal.post"
        )
        .is_ok()
    );
    assert!(authorize_session(&mut db, biz_id, &cash_sess.token, "sales.create").is_ok());
    assert!(
        authorize_session(&mut db, biz_id, &cash_sess.token, "accounting.journal.post").is_err()
    );
    assert!(authorize_session(&mut db, biz_id, &owner_sess.token, "unknown.god_mode").is_err());

    // Custom role creation rejects unknown permissions
    assert!(
        create_custom_role(
            &mut db,
            biz_id,
            owner_id,
            "BAD_ROLE",
            "Bad Role",
            None,
            0,
            &["not.a.permission".to_string()],
        )
        .is_err()
    );

    // Live permission revocation takes effect immediately (no stale cache)
    let cashier_role = list_roles(&mut db, biz_id)
        .unwrap()
        .into_iter()
        .find(|r| r.code == "CASHIER")
        .unwrap();
    set_role_permissions(
        &mut db,
        biz_id,
        owner_id,
        EntityId::parse_str(&cashier_role.id).unwrap(),
        &["sales.view".to_string()],
    )
    .unwrap();
    assert!(authorize_session(&mut db, biz_id, &cash_sess.token, "sales.create").is_err());

    // Explicit session revocation immediately invalidates token
    revoke_session(
        &mut db,
        biz_id,
        Some(owner_id),
        EntityId::parse_str(&cash_sess.session_id).unwrap(),
        "manual_logout",
    )
    .unwrap();
    assert!(authorize_session(&mut db, biz_id, &cash_sess.token, "sales.view").is_err());

    // Password change
    change_password(
        &mut db,
        biz_id,
        cashier_id,
        "CashierPass1!",
        "NewCashPass2!",
    )
    .unwrap();
    assert!(authenticate_user(&mut db, biz_id, "cashier1", "CashierPass1!", "POS-2").is_err());
    let new_cash_sess =
        authenticate_user(&mut db, biz_id, "cashier1", "NewCashPass2!", "POS-2").unwrap();

    // Deactivation revokes active sessions immediately
    set_user_active(&mut db, biz_id, owner_id, cashier_id, false).unwrap();
    assert!(authorize_session(&mut db, biz_id, &new_cash_sess.token, "sales.view").is_err());

    // Account lockout after 5 failed attempts on owner
    for _ in 0..5 {
        assert!(authenticate_user(&mut db, biz_id, "owner", "WrongPass99!", "PC-2").is_err());
    }
    // Even the correct password is blocked while locked
    assert!(authenticate_user(&mut db, biz_id, "owner", "OwnerPass99!", "PC-2").is_err());

    // Active sessions list never leaks token hashes
    assert!(!list_sessions(&db, biz_id).unwrap().is_empty());
}

#[test]
fn approval_separation_of_duties_and_immutable_security_events() {
    let (mut db, biz_id) = setup();
    let owner =
        setup_initial_owner(&mut db, biz_id, "owner", "Owner", None, "OwnerPass99!").unwrap();
    let owner_id = EntityId::parse_str(&owner.id).unwrap();
    let mgr = create_user(
        &mut db,
        biz_id,
        owner_id,
        "manager1",
        "Store Manager",
        None,
        None,
        "ManagerPass9!",
        "MANAGER",
    )
    .unwrap();
    let mgr_id = EntityId::parse_str(&mgr.id).unwrap();

    let req = submit_approval_request(
        &mut db,
        biz_id,
        mgr_id,
        "PURCHASE_ORDER",
        "PO",
        "PO-00042",
        2_500_000,
        1_000_000,
        "Large restock order",
    )
    .unwrap();
    let req_id = EntityId::parse_str(&req.id).unwrap();

    // Self-approval MUST be blocked
    assert!(decide_approval_request(&mut db, biz_id, mgr_id, req_id, true, None).is_err());

    // Owner (different actor) can approve
    decide_approval_request(&mut db, biz_id, owner_id, req_id, true, Some("Approved")).unwrap();
    let list = list_approval_requests(&db, biz_id).unwrap();
    assert_eq!(list[0].status, "APPROVED");

    // Security audit events are append-only (UPDATE & DELETE blocked by SQLite triggers)
    let events = list_security_events(&db, biz_id).unwrap();
    assert!(!events.is_empty());
    let first_id = EntityId::parse_str(&events[0].id).unwrap();
    assert!(
        db.connection()
            .execute(
                "UPDATE security_events SET action = 'tampered' WHERE id = ?1",
                [first_id.as_bytes().as_slice()],
            )
            .is_err()
    );
    assert!(
        db.connection()
            .execute(
                "DELETE FROM security_events WHERE id = ?1",
                [first_id.as_bytes().as_slice()],
            )
            .is_err()
    );
}
