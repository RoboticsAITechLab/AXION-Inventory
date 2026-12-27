//! Batch 08 Accounting & Finance E2E verification test:
//! CoA idempotency -> custom account -> duplicate guard -> balanced/unbalanced journals ->
//! reversal -> double-reversal block -> expense -> cash/bank transfer ->
//! Trial Balance / P&L / Balance Sheet equations -> period lock -> SQLite integrity.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    Database, JournalLineInput, create_account, create_accounting_period, create_and_post_expense,
    create_and_post_journal, ensure_default_business, get_balance_sheet, get_profit_and_loss,
    get_trial_balance, list_accounts, record_cash_bank_transfer, reverse_journal_entry,
    run_migrations, seed_default_accounts, set_accounting_period_status,
};

#[test]
fn batch08_accounting_cycle_equations_period_lock_and_integrity() {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "Finance E2E Corp", "USD", "UTC").unwrap();

    // 1. Default CoA seeding is idempotent
    let seeded = seed_default_accounts(&mut db, biz.id, "USD").unwrap();
    assert!(seeded >= 10);
    assert_eq!(seed_default_accounts(&mut db, biz.id, "USD").unwrap(), 0);

    // 2. Custom account creation & duplicate prevention
    let custom = create_account(
        &mut db,
        biz.id,
        "5890",
        "Packaging Supplies",
        "EXPENSE",
        None,
        "USD",
        0,
    )
    .unwrap();
    assert!(
        create_account(
            &mut db,
            biz.id,
            "5890",
            "Duplicate",
            "EXPENSE",
            None,
            "USD",
            0
        )
        .is_err()
    );

    let accounts = list_accounts(&db, biz.id).unwrap();
    let cash_str = accounts
        .iter()
        .find(|a| a.code == "1000")
        .unwrap()
        .id
        .clone();
    let bank_str = accounts
        .iter()
        .find(|a| a.code == "1010")
        .unwrap()
        .id
        .clone();
    let equity_str = accounts
        .iter()
        .find(|a| a.code == "3000")
        .unwrap()
        .id
        .clone();
    let sales_str = accounts
        .iter()
        .find(|a| a.code == "4000")
        .unwrap()
        .id
        .clone();
    let cash_id = EntityId::parse_str(&cash_str).unwrap();
    let bank_id = EntityId::parse_str(&bank_str).unwrap();
    let custom_id = EntityId::parse_str(&custom.id).unwrap();
    let now = UtcTimestamp::now().epoch_millis();

    // 3. Open period covering today
    let period = create_accounting_period(
        &mut db,
        biz.id,
        "FY2026-OPEN",
        now - 86_400_000 * 30,
        now + 86_400_000 * 30,
    )
    .unwrap();
    let period_id = EntityId::parse_str(&period.id).unwrap();

    // 4. Unbalanced journal MUST fail
    assert!(
        create_and_post_journal(
            &mut db,
            biz.id,
            now,
            "Unbalanced test",
            "MANUAL",
            None,
            Some("b8-unbal"),
            &[
                JournalLineInput {
                    account_id: cash_str.clone(),
                    debit_minor: 5_000,
                    credit_minor: 0,
                    memo: None,
                },
                JournalLineInput {
                    account_id: equity_str.clone(),
                    debit_minor: 0,
                    credit_minor: 4_000,
                    memo: None,
                },
            ],
        )
        .is_err()
    );

    // 5. Capital injection: Dr Cash $1,000 / Cr Equity $1,000
    let cap_j = create_and_post_journal(
        &mut db,
        biz.id,
        now,
        "Owner Capital",
        "MANUAL",
        None,
        Some("b8-cap"),
        &[
            JournalLineInput {
                account_id: cash_str.clone(),
                debit_minor: 100_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: equity_str,
                debit_minor: 0,
                credit_minor: 100_000,
                memo: None,
            },
        ],
    )
    .unwrap();

    // 6. Erroneous revenue journal + reversal + double-reversal block
    let rev_j = create_and_post_journal(
        &mut db,
        biz.id,
        now,
        "Erroneous Revenue",
        "MANUAL",
        None,
        Some("b8-err-rev"),
        &[
            JournalLineInput {
                account_id: cash_str,
                debit_minor: 5_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: sales_str,
                debit_minor: 0,
                credit_minor: 5_000,
                memo: None,
            },
        ],
    )
    .unwrap();
    let rev_j_id = EntityId::parse_str(&rev_j.id).unwrap();
    reverse_journal_entry(&mut db, biz.id, rev_j_id, now, "Entered twice").unwrap();
    assert!(reverse_journal_entry(&mut db, biz.id, rev_j_id, now, "Retry").is_err());
    assert_ne!(cap_j.id, rev_j.id);

    // 7. Expense posting ($120.00) & Cash->Bank transfer ($300.00)
    create_and_post_expense(
        &mut db,
        biz.id,
        custom_id,
        cash_id,
        "Shipping boxes",
        "USD",
        12_000,
        0,
        now,
        Some("RCPT-88"),
        Some("b8-exp-1"),
    )
    .unwrap();
    record_cash_bank_transfer(
        &mut db,
        biz.id,
        cash_id,
        bank_id,
        30_000,
        now,
        "Deposit to bank",
        Some("b8-xfer-1"),
    )
    .unwrap();

    // 8. Verify fundamental accounting equations
    let tb = get_trial_balance(&db, biz.id, Some(now + 86_400_000)).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);

    let pnl =
        get_profit_and_loss(&db, biz.id, Some(now - 86_400_000), Some(now + 86_400_000)).unwrap();
    assert_eq!(pnl.total_expense_minor, 12_000);
    assert_eq!(pnl.net_profit_minor, -12_000);

    let bs = get_balance_sheet(&db, biz.id, Some(now + 86_400_000)).unwrap();
    assert!(bs.is_balanced);
    assert_eq!(
        bs.total_assets_minor,
        bs.total_liabilities_minor + bs.total_equity_minor
    );

    // 9. Lock period -> further posting inside closed period MUST fail
    set_accounting_period_status(&mut db, biz.id, period_id, "LOCKED").unwrap();
    assert!(
        create_and_post_expense(
            &mut db,
            biz.id,
            custom_id,
            cash_id,
            "Blocked expense",
            "USD",
            1_000,
            0,
            now,
            None,
            Some("b8-exp-closed"),
        )
        .is_err()
    );

    // 10. SQLite integrity & FK check
    let integrity: String = db
        .connection()
        .query_row("PRAGMA integrity_check;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let fk_count: i64 = db
        .connection()
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check;", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_count, 0);
}
