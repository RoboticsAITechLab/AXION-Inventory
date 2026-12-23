//! Integration tests for Phase 6 double-entry accounting, financial statements,
//! period locking, bank reconciliation, expenses, aging, and BI analytics.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::accounting::MS_PER_DAY;
use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    BankStatementLineInput, Database, JournalLineInput, archive_account, create_accounting_period,
    create_and_post_expense, create_and_post_journal, ensure_default_business, get_balance_sheet,
    get_bi_dashboard_summary, get_cash_flow_statement, get_general_ledger, get_profit_and_loss,
    get_trial_balance, import_bank_statement_lines, list_accounts, list_bank_accounts,
    list_bank_statement_lines, match_bank_statement_line, record_cash_bank_transfer,
    reverse_journal_entry, run_migrations, seed_default_accounts, set_accounting_period_status,
};

fn setup() -> (Database, EntityId) {
    let mut db = Database::open_in_memory().unwrap();
    run_migrations(&mut db).unwrap();
    let biz = ensure_default_business(&mut db, "AXION Test", "INR", "Asia/Kolkata").unwrap();
    let biz_id = biz.id;
    let first = seed_default_accounts(&mut db, biz_id, "INR").unwrap();
    assert!(first >= 10);
    // Repeated seeding is idempotent
    assert_eq!(seed_default_accounts(&mut db, biz_id, "INR").unwrap(), 0);
    (db, biz_id)
}

fn acct_id(db: &Database, biz_id: EntityId, code: &str) -> String {
    list_accounts(db, biz_id)
        .unwrap()
        .into_iter()
        .find(|a| a.code == code)
        .unwrap()
        .id
}

#[test]
fn double_entry_journal_immutability_idempotency_and_statements() {
    let (mut db, biz_id) = setup();
    let cash = acct_id(&db, biz_id, "1000");
    let equity = acct_id(&db, biz_id, "3000");
    let sales = acct_id(&db, biz_id, "4000");
    let rent = acct_id(&db, biz_id, "5200");
    let now = UtcTimestamp::now().epoch_millis();

    // Unbalanced journal must fail
    let bad = create_and_post_journal(
        &mut db,
        biz_id,
        now,
        "Bad entry",
        "MANUAL",
        None,
        None,
        &[
            JournalLineInput {
                account_id: cash.clone(),
                debit_minor: 1_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: equity.clone(),
                debit_minor: 0,
                credit_minor: 999,
                memo: None,
            },
        ],
    );
    assert!(bad.is_err());

    // Owner invests ₹10,000.00 (1_000_000 paise)
    let j1 = create_and_post_journal(
        &mut db,
        biz_id,
        now,
        "Owner capital",
        "MANUAL",
        None,
        Some("cap-1"),
        &[
            JournalLineInput {
                account_id: cash.clone(),
                debit_minor: 1_000_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: equity.clone(),
                debit_minor: 0,
                credit_minor: 1_000_000,
                memo: None,
            },
        ],
    )
    .unwrap();

    // Idempotent replay returns identical entry
    let j1_dup = create_and_post_journal(
        &mut db,
        biz_id,
        now,
        "Owner capital",
        "MANUAL",
        None,
        Some("cap-1"),
        &[
            JournalLineInput {
                account_id: cash.clone(),
                debit_minor: 1_000_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: equity.clone(),
                debit_minor: 0,
                credit_minor: 1_000_000,
                memo: None,
            },
        ],
    )
    .unwrap();
    assert_eq!(j1.id, j1_dup.id);

    // Trigger blocks mutation and deletion of posted journal
    let je_id = EntityId::parse_str(&j1.id).unwrap();
    assert!(
        db.connection()
            .execute(
                "UPDATE journal_entries SET description = 'tampered' WHERE id = ?1",
                [je_id.as_bytes().as_slice()],
            )
            .is_err()
    );
    assert!(
        db.connection()
            .execute(
                "DELETE FROM journal_entries WHERE id = ?1",
                [je_id.as_bytes().as_slice()],
            )
            .is_err()
    );

    // Cash sale ₹2,500.00
    create_and_post_journal(
        &mut db,
        biz_id,
        now,
        "Cash sale",
        "SALE",
        None,
        None,
        &[
            JournalLineInput {
                account_id: cash.clone(),
                debit_minor: 250_000,
                credit_minor: 0,
                memo: None,
            },
            JournalLineInput {
                account_id: sales,
                debit_minor: 0,
                credit_minor: 250_000,
                memo: None,
            },
        ],
    )
    .unwrap();

    // Expense with input tax: ₹500.00 + ₹90.00 GST = ₹590.00 paid from cash
    let exp = create_and_post_expense(
        &mut db,
        biz_id,
        EntityId::parse_str(&rent).unwrap(),
        EntityId::parse_str(&cash).unwrap(),
        "Monthly electricity",
        "INR",
        50_000,
        9_000,
        now,
        Some("exp-1"),
        None,
    )
    .unwrap();
    assert_eq!(exp.total_minor, 59_000);

    // Safe archive rejects account referenced by posted journal
    assert!(archive_account(&mut db, biz_id, EntityId::parse_str(&cash).unwrap()).is_err());

    // Trial Balance must balance exactly
    let tb = get_trial_balance(&db, biz_id, None).unwrap();
    assert!(tb.is_balanced);
    assert_eq!(tb.total_debit_minor, tb.total_credit_minor);

    // Profit & Loss: 250_000 revenue - 50_000 expense = 200_000 net profit
    let pnl = get_profit_and_loss(&db, biz_id, None, None).unwrap();
    assert_eq!(pnl.total_revenue_minor, 250_000);
    assert_eq!(pnl.total_expense_minor, 50_000);
    assert_eq!(pnl.net_profit_minor, 200_000);

    // Balance Sheet: Assets == Liabilities + Equity (incl. net profit)
    let bs = get_balance_sheet(&db, biz_id, None).unwrap();
    assert!(bs.is_balanced);
    assert_eq!(
        bs.total_assets_minor,
        bs.total_liabilities_minor + bs.total_equity_minor
    );

    // General Ledger running balance for Cash: 1_000_000 + 250_000 - 59_000 = 1_191_000
    let gl =
        get_general_ledger(&db, biz_id, EntityId::parse_str(&cash).unwrap(), None, None).unwrap();
    assert_eq!(gl.closing_balance_minor, 1_191_000);
    assert_eq!(gl.rows.len(), 3);

    // Cash flow statement
    let cf = get_cash_flow_statement(&db, biz_id, None, None).unwrap();
    assert_eq!(cf.net_cash_movement_minor, 1_191_000);

    // Reversal entry offsets cash sale
    let rev = reverse_journal_entry(&mut db, biz_id, je_id, now, "Correction test").unwrap();
    assert_eq!(rev.source_type, "REVERSAL");
    let tb_after = get_trial_balance(&db, biz_id, None).unwrap();
    assert!(tb_after.is_balanced);

    // BI summary returns live SQLite values
    let bi = get_bi_dashboard_summary(&db, biz_id, None, None).unwrap();
    assert_eq!(bi.total_expenses_minor, 59_000);
    assert_eq!(bi.posted_journal_count, 4);
}

#[test]
fn locked_period_blocks_posting_and_bank_reconciliation_matches() {
    let (mut db, biz_id) = setup();
    let cash = EntityId::parse_str(&acct_id(&db, biz_id, "1000")).unwrap();
    let bank = EntityId::parse_str(&acct_id(&db, biz_id, "1010")).unwrap();

    // Create a closed historical period (year 2015)
    let p_start = 1_420_070_400_000_i64;
    let p_end = p_start + 30 * MS_PER_DAY;
    let period = create_accounting_period(&mut db, biz_id, "Jan 2015", p_start, p_end).unwrap();
    let pid = EntityId::parse_str(&period.id).unwrap();
    set_accounting_period_status(&mut db, biz_id, pid, "LOCKED").unwrap();

    // Posting into locked period fails
    let blocked = record_cash_bank_transfer(
        &mut db,
        biz_id,
        cash,
        bank,
        10_000,
        p_start + MS_PER_DAY,
        "Blocked transfer",
        None,
    );
    assert!(blocked.is_err());

    // Transfer in open period succeeds
    let now = UtcTimestamp::now().epoch_millis();
    let je = record_cash_bank_transfer(
        &mut db,
        biz_id,
        cash,
        bank,
        25_000,
        now,
        "Deposit to bank",
        Some("trf-1"),
    )
    .unwrap();

    // Bank reconciliation import deduplicates external_ref and matches journal
    let bank_row = list_bank_accounts(&db, biz_id)
        .unwrap()
        .into_iter()
        .find(|b| b.account_kind == "BANK")
        .unwrap();
    let bank_acc_id = EntityId::parse_str(&bank_row.id).unwrap();
    let imported = import_bank_statement_lines(
        &mut db,
        biz_id,
        bank_acc_id,
        "March Statement",
        &[
            BankStatementLineInput {
                tx_date_ms: now,
                description: "Cash Deposit".to_string(),
                amount_minor: 25_000,
                external_ref: Some("BNK-REF-001".to_string()),
            },
            BankStatementLineInput {
                tx_date_ms: now,
                description: "Cash Deposit Duplicate".to_string(),
                amount_minor: 25_000,
                external_ref: Some("BNK-REF-001".to_string()),
            },
        ],
    )
    .unwrap();
    assert_eq!(imported, 1);

    let lines = list_bank_statement_lines(&db, bank_acc_id).unwrap();
    assert_eq!(lines.len(), 1);
    match_bank_statement_line(
        &mut db,
        EntityId::parse_str(&lines[0].id).unwrap(),
        EntityId::parse_str(&je.id).unwrap(),
    )
    .unwrap();

    let updated = list_bank_statement_lines(&db, bank_acc_id).unwrap();
    assert_eq!(updated[0].match_status, "MATCHED");
}
