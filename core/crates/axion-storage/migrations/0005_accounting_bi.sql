-- ============================================================================
-- AXION Inventory — Migration v5: Double-Entry Accounting, Cash/Bank,
-- Bank Reconciliation, Financial Periods, Expenses, Valuation & Tax Mappings
--
-- Forward-only migration extending v1–v4 without altering historical migrations.
--
-- Conventions preserved:
--   * Entity IDs:   16-byte BLOB (UUIDv7)
--   * Money:        INTEGER minor currency units (NEVER float)
--   * Quantities:   INTEGER fixed-point scaled by 10,000
--   * Rates:        INTEGER basis points (100 bps = 1.00%)
--   * Timestamps:   INTEGER UTC Unix epoch milliseconds
-- ============================================================================

-- 1. Chart of Accounts (hierarchical)
CREATE TABLE accounts (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    code                    TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    name                    TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    description             TEXT,
    account_type            TEXT    NOT NULL CHECK (account_type IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    normal_balance          TEXT    NOT NULL CHECK (normal_balance IN ('DEBIT', 'CREDIT')),
    parent_id               BLOB    REFERENCES accounts(id),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    opening_balance_minor   INTEGER NOT NULL DEFAULT 0,
    is_system               INTEGER NOT NULL DEFAULT 0 CHECK (is_system IN (0, 1)),
    is_active               INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at              INTEGER NOT NULL,
    updated_at              INTEGER NOT NULL,
    deleted_at              INTEGER,
    UNIQUE (business_id, code)
) STRICT;

CREATE INDEX idx_accounts_business_type ON accounts (business_id, account_type, code);

-- 2. Financial / Accounting Periods
CREATE TABLE accounting_periods (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    start_date_ms   INTEGER NOT NULL,
    end_date_ms     INTEGER NOT NULL CHECK (end_date_ms >= start_date_ms),
    status          TEXT    NOT NULL CHECK (status IN ('OPEN', 'CLOSED', 'LOCKED')),
    closed_at       INTEGER,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    UNIQUE (business_id, name)
) STRICT;

CREATE INDEX idx_periods_business_dates ON accounting_periods (business_id, start_date_ms, end_date_ms);

-- 3. Double-Entry Journal Entries (posted entries are immutable)
CREATE TABLE journal_entries (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    period_id           BLOB    REFERENCES accounting_periods(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    entry_date_ms       INTEGER NOT NULL,
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'POSTED')),
    source_type         TEXT    NOT NULL DEFAULT 'MANUAL',
    source_id           TEXT,
    reverses_entry_id   BLOB    REFERENCES journal_entries(id),
    idempotency_key     TEXT,
    description         TEXT    NOT NULL CHECK (length(trim(description)) > 0),
    created_at          INTEGER NOT NULL,
    posted_at           INTEGER,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_journal_idempotency
    ON journal_entries (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX idx_journal_business_date ON journal_entries (business_id, entry_date_ms DESC, status);
CREATE INDEX idx_journal_source ON journal_entries (business_id, source_type, source_id);

CREATE TRIGGER trg_journal_entries_no_update_posted
BEFORE UPDATE ON journal_entries
WHEN OLD.status = 'POSTED'
BEGIN
    SELECT RAISE(ABORT, 'posted journal entries are immutable');
END;

CREATE TRIGGER trg_journal_entries_no_delete_posted
BEFORE DELETE ON journal_entries
WHEN OLD.status = 'POSTED'
BEGIN
    SELECT RAISE(ABORT, 'posted journal entries cannot be deleted');
END;

-- 4. Journal Lines (each line is strictly debit OR credit > 0)
CREATE TABLE journal_lines (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    entry_id        BLOB    NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    account_id      BLOB    NOT NULL REFERENCES accounts(id),
    debit_minor     INTEGER NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor    INTEGER NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    memo            TEXT,
    CHECK ((debit_minor > 0 AND credit_minor = 0) OR (credit_minor > 0 AND debit_minor = 0))
) STRICT;

CREATE INDEX idx_journal_lines_entry ON journal_lines (entry_id);
CREATE INDEX idx_journal_lines_account ON journal_lines (account_id);

CREATE TRIGGER trg_journal_lines_no_insert_posted
BEFORE INSERT ON journal_lines
WHEN (SELECT status FROM journal_entries WHERE id = NEW.entry_id) = 'POSTED'
BEGIN
    SELECT RAISE(ABORT, 'cannot add lines to a posted journal entry');
END;

CREATE TRIGGER trg_journal_lines_no_update_posted
BEFORE UPDATE ON journal_lines
WHEN (SELECT status FROM journal_entries WHERE id = OLD.entry_id) = 'POSTED'
BEGIN
    SELECT RAISE(ABORT, 'cannot modify lines of a posted journal entry');
END;

CREATE TRIGGER trg_journal_lines_no_delete_posted
BEFORE DELETE ON journal_lines
WHEN (SELECT status FROM journal_entries WHERE id = OLD.entry_id) = 'POSTED'
BEGIN
    SELECT RAISE(ABORT, 'cannot delete lines of a posted journal entry');
END;

-- 5. Cash & Bank Accounts
CREATE TABLE bank_accounts (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    account_id      BLOB    NOT NULL REFERENCES accounts(id),
    account_kind    TEXT    NOT NULL CHECK (account_kind IN ('CASH', 'BANK')),
    display_name    TEXT    NOT NULL CHECK (length(trim(display_name)) > 0),
    bank_name       TEXT,
    account_mask    TEXT,
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      INTEGER NOT NULL,
    UNIQUE (business_id, account_id)
) STRICT;

-- 6. Bank Reconciliation Statements & Lines
CREATE TABLE bank_statements (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    bank_account_id     BLOB    NOT NULL REFERENCES bank_accounts(id),
    statement_name      TEXT    NOT NULL CHECK (length(trim(statement_name)) > 0),
    imported_at         INTEGER NOT NULL,
    status              TEXT    NOT NULL CHECK (status IN ('OPEN', 'RECONCILED'))
) STRICT;

CREATE TABLE bank_statement_lines (
    id                          BLOB    PRIMARY KEY CHECK (length(id) = 16),
    statement_id                BLOB    NOT NULL REFERENCES bank_statements(id) ON DELETE CASCADE,
    bank_account_id             BLOB    NOT NULL REFERENCES bank_accounts(id),
    tx_date_ms                  INTEGER NOT NULL,
    description                 TEXT    NOT NULL,
    amount_minor                INTEGER NOT NULL,
    external_ref                TEXT,
    match_status                TEXT    NOT NULL CHECK (match_status IN ('UNMATCHED', 'MATCHED', 'IGNORED')),
    matched_journal_entry_id    BLOB    REFERENCES journal_entries(id),
    created_at                  INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX idx_bank_stmt_ext_ref
    ON bank_statement_lines (bank_account_id, external_ref)
    WHERE external_ref IS NOT NULL AND length(trim(external_ref)) > 0;

-- 7. Expense Categories & Expenses
CREATE TABLE expense_categories (
    id              BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id     BLOB    NOT NULL REFERENCES businesses(id),
    name            TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    account_id      BLOB    NOT NULL REFERENCES accounts(id),
    is_active       INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at      INTEGER NOT NULL,
    UNIQUE (business_id, name)
) STRICT;

CREATE TABLE expenses (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    category_id         BLOB    REFERENCES expense_categories(id),
    expense_account_id  BLOB    NOT NULL REFERENCES accounts(id),
    payment_account_id  BLOB    NOT NULL REFERENCES accounts(id),
    doc_number          TEXT    NOT NULL CHECK (length(trim(doc_number)) > 0),
    description         TEXT    NOT NULL CHECK (length(trim(description)) > 0),
    currency_code       TEXT    NOT NULL CHECK (length(currency_code) = 3),
    amount_minor        INTEGER NOT NULL CHECK (amount_minor > 0),
    tax_minor           INTEGER NOT NULL DEFAULT 0 CHECK (tax_minor >= 0),
    total_minor         INTEGER NOT NULL CHECK (total_minor > 0),
    expense_date_ms     INTEGER NOT NULL,
    status              TEXT    NOT NULL CHECK (status IN ('DRAFT', 'POSTED', 'CANCELLED')),
    journal_entry_id    BLOB    REFERENCES journal_entries(id),
    idempotency_key     TEXT,
    notes               TEXT,
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, doc_number)
) STRICT;

CREATE UNIQUE INDEX idx_expenses_idempotency
    ON expenses (business_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

-- 8. Inventory Valuation Layers (FIFO & WAC tracking linked to stock_movements)
CREATE TABLE inventory_valuation_layers (
    id                      BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id             BLOB    NOT NULL REFERENCES businesses(id),
    product_id              BLOB    NOT NULL REFERENCES products(id),
    movement_id             BLOB    REFERENCES stock_movements(id),
    qty_received_scaled     INTEGER NOT NULL CHECK (qty_received_scaled > 0),
    qty_remaining_scaled    INTEGER NOT NULL CHECK (qty_remaining_scaled >= 0),
    unit_cost_minor         INTEGER NOT NULL CHECK (unit_cost_minor >= 0),
    currency_code           TEXT    NOT NULL CHECK (length(currency_code) = 3),
    received_at             INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_valuation_layers_fifo
    ON inventory_valuation_layers (business_id, product_id, received_at ASC, id ASC);

-- 9. Configurable Tax Account Mappings (e.g. GST, CGST, SGST, IGST)
CREATE TABLE tax_account_mappings (
    id                  BLOB    PRIMARY KEY CHECK (length(id) = 16),
    business_id         BLOB    NOT NULL REFERENCES businesses(id),
    tax_code            TEXT    NOT NULL CHECK (length(trim(tax_code)) > 0),
    rate_bps            INTEGER NOT NULL DEFAULT 0 CHECK (rate_bps >= 0 AND rate_bps <= 10000),
    input_account_id    BLOB    NOT NULL REFERENCES accounts(id),
    output_account_id   BLOB    NOT NULL REFERENCES accounts(id),
    is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at          INTEGER NOT NULL,
    UNIQUE (business_id, tax_code)
) STRICT;
