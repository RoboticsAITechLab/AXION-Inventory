using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Axion.Desktop.ViewModels;

/// <summary>
/// Describes a single form field with a concrete example and validation tip.
/// </summary>
public sealed record FieldGuideEntry(
    string FieldName,
    string Purpose,
    string Example,
    string RuleOrTip);

/// <summary>
/// Complete interactive guide topic for one AXION Inventory module.
/// </summary>
public sealed record GuideTopic(
    string ModuleName,
    string Summary,
    string[] QuickSteps,
    FieldGuideEntry[] Fields);

/// <summary>
/// Interactive Help, Learning Guide &amp; Field Reference ViewModel.
/// Works 100% offline with zero external dependencies.
/// </summary>
public sealed partial class HelpGuideViewModel : ObservableObject
{
    private readonly List<GuideTopic> _allTopics;

    public ObservableCollection<GuideTopic> FilteredTopics { get; } = [];
    public ObservableCollection<FieldGuideEntry> CurrentFields { get; } = [];
    public ObservableCollection<string> CurrentSteps { get; } = [];

    [ObservableProperty]
    private GuideTopic? _selectedTopic;

    [ObservableProperty]
    private string _searchQuery = "";

    public HelpGuideViewModel()
    {
        _allTopics = BuildGuides();
        ApplyFilter();
    }

    partial void OnSearchQueryChanged(string value) => ApplyFilter();

    partial void OnSelectedTopicChanged(GuideTopic? value)
    {
        CurrentSteps.Clear();
        CurrentFields.Clear();
        if (value is null)
        {
            return;
        }
        foreach (var step in value.QuickSteps)
        {
            CurrentSteps.Add(step);
        }
        foreach (var f in value.Fields)
        {
            CurrentFields.Add(f);
        }
    }

    private void ApplyFilter()
    {
        var q = SearchQuery.Trim();
        var matches = string.IsNullOrEmpty(q)
            ? _allTopics
            : _allTopics.Where(t =>
                t.ModuleName.Contains(q, StringComparison.OrdinalIgnoreCase)
                || t.Summary.Contains(q, StringComparison.OrdinalIgnoreCase)
                || t.Fields.Any(f =>
                    f.FieldName.Contains(q, StringComparison.OrdinalIgnoreCase)
                    || f.Example.Contains(q, StringComparison.OrdinalIgnoreCase)
                    || f.Purpose.Contains(q, StringComparison.OrdinalIgnoreCase))).ToList();

        FilteredTopics.Clear();
        foreach (var topic in matches)
        {
            FilteredTopics.Add(topic);
        }
        SelectedTopic = FilteredTopics.FirstOrDefault();
    }

    private static List<GuideTopic> BuildGuides() =>
    [
        new(
            "Getting Started",
            "Recommended first-time setup order for a new shop or business.",
            [
                "1. Open Security & Users → Sign In & Setup → create your Owner account with a strong password (no default password exists).",
                "2. Open Products → add your Categories, Brands, Units (PCS, KG, LTR), and first products with SKU and prices.",
                "3. Open Inventory → record Opening Stock for each product so stock balances start accurately.",
                "4. Open Warehouses → add branch/godown locations if you store stock in more than one place.",
                "5. Start daily Purchases, Sales, and Accounting — and take an encrypted backup regularly in Data Protection."
            ],
            [
                new("Owner Username", "Unique login ID for the business owner", "owner or rahul.shop", "3–40 chars: letters, digits, ., _, -"),
                new("Strong Password", "Protects your account via Argon2id hash", "ShopPass9!", "Minimum 8 chars with at least 1 letter & 1 digit"),
                new("Local-First DB", "All business data stays on your PC in SQLite", "%LocalAppData%\\AXION\\data\\axion.db", "Works completely offline without internet")
            ]),
        new(
            "Products",
            "Manage your product catalogue, SKUs, barcodes, pricing, tax, and reorder levels.",
            [
                "Click New Product, fill Basic Information, Classification, Pricing, and Reorder Threshold.",
                "Barcode leading zeros (e.g. 00123456) are preserved safely as text — never converted to numbers.",
                "Archive discontinued products instead of deleting so historical invoices remain accurate."
            ],
            [
                new("Product Name", "Customer-facing item name", "Basmati Rice 5kg", "Required; keep clear for invoice printing"),
                new("SKU", "Unique internal stock code", "RICE-5KG-001", "Auto-uppercased; unique per business"),
                new("Barcode", "Scanner/EAN/UPC code (optional)", "0089012345678", "Preserves leading zeros; USB scanners work directly"),
                new("Purchase Cost", "Your buying cost per unit (active currency)", "420.00", "Stored as exact integer minor units (no floating point)"),
                new("Selling Price", "Customer sale price per unit (active currency)", "550.00", "Cannot be negative"),
                new("Tax Rate (%)", "Applicable tax percentage", "5 or 18", "Stored in basis points (100 bps = 1%)"),
                new("Reorder Level", "Alert threshold for low stock", "10 or 2.5000", "Supports up to 4 decimals (kg, ltr, m)")
            ]),
        new(
            "Inventory",
            "Track every stock movement in an immutable audit ledger — balances are never silently overwritten.",
            [
                "Select a product in Stock Levels to view details or record Opening Stock, Stock In, Stock Out, Adjustment, Damaged, or Expired.",
                "Always enter a clear reason or reference so every change is auditable.",
                "Use Reconcile to verify that stored balances match the sum of all ledger movements."
            ],
            [
                new("Quantity", "Units to add or deduct", "25 or 1.5000", "Supports fractional units (up to 4 decimals)"),
                new("Reason / Notes", "Why stock changed", "Damaged during delivery", "Mandatory for adjustments, damaged & expired"),
                new("Idempotency Key", "Prevents accidental double submit", "Auto-generated per action", "Retries never create duplicate stock entries")
            ]),
        new(
            "Warehouses & Stock Verification",
            "Manage multiple godowns/branches, transfer stock, and post physical cycle counts.",
            [
                "In Warehouses & Allocation, add extra locations (e.g. BR-1, GODOWN-2). MAIN is created automatically.",
                "Use Transfers to move stock between warehouses atomically without changing total business stock.",
                "In Stock Verification, open a New Count Session, record counted physical quantities, inspect Variance (Counted − Expected), and click Post Adjustments."
            ],
            [
                new("Warehouse Code", "Short unique location code", "BR-1 or GODOWN-A", "Uppercase short identifier"),
                new("Warehouse Name", "Readable name of store/godown", "Branch Store Andheri", "Shown on allocation & transfer lists"),
                new("Bin Location", "Optional shelf/rack label", "A-01 or RACK-3B", "Helps staff pick items faster"),
                new("Transfer Qty", "Amount to move between locations", "10 or 2.5", "Must be positive and available at source"),
                new("Counted Qty", "Actual physical count on shelf", "9.5000", "Variance is computed automatically against expected")
            ]),
        new(
            "Purchases & Sales",
            "Complete procurement (PO → GRN → Supplier Invoice) and sales (SO → Fulfilment → Invoice → Payment) workflows.",
            [
                "Purchases: Create Supplier → Create Purchase Order → Receive Goods (GRN) to increase stock → Register Supplier Invoice for 3-way match.",
                "Sales: Create Customer → Create Sales Order (reserves stock) → Fulfil Order (deducts stock) → Issue Invoice → Record Payment (Cash, UPI, Card, Bank).",
                "Issued invoices cannot be silently deleted — use Returns / Credit Notes for corrections."
            ],
            [
                new("Supplier / Customer Code", "Short party identifier", "SUP-001 / CUST-101", "Unique within your business"),
                new("Payment Terms (days)", "Credit days before due date", "15 or 30", "Used automatically for AR/AP Aging reports"),
                new("Invoice Due Date", "Date payment is expected", "2027-01-15", "Overdue invoices appear in Aging buckets"),
                new("Payment Method", "How money was paid/received", "UPI / Cash / Bank Transfer", "Supports partial and split payments")
            ]),
        new(
            "Accounting & BI",
            "Double-entry bookkeeping with immutable posted journals, Trial Balance, P&L, Balance Sheet, AR/AP Aging, Cash/Bank, and Expenses.",
            [
                "Default Chart of Accounts (1000 Cash, 1010 Bank, 1200 AR, 2000 AP, 3000 Equity, 4000 Sales, 5000–5400 Expenses) is seeded automatically.",
                "Post balanced manual journals (Debit == Credit) in Journal Entries. To fix a mistake, select the entry and click Reverse Selected.",
                "Lock finished financial months/years in Periods so nobody can accidentally post into closed books."
            ],
            [
                new("Account Code", "Numeric GL code (1xxx Asset, 2xxx Liability, 3xxx Equity, 4xxx Revenue, 5xxx Expense)", "5500", "Must be unique per business"),
                new("Account Name", "Descriptive ledger name", "Packaging Material", "Appears on Trial Balance, P&L & GL"),
                new("Account Type", "Top-level financial category", "EXPENSE", "Determines normal Debit/Credit balance"),
                new("Journal Amount", "Exact transaction amount in active currency", "2500.50", "Debit and Credit must match exactly"),
                new("Expense Tax", "Optional input tax paid (VAT / Sales Tax / GST)", "450.00 (or 0)", "Automatically debited to Input Tax Receivable (1400)"),
                new("Transfer Note", "Reference for Cash ↔ Bank move", "Cash deposit to HDFC", "Creates a balanced journal entry automatically")
            ]),
        new(
            "Security & Users",
            "Multi-user Argon2id authentication, 8 default roles + custom role editor, DPAPI encrypted sessions, approvals, and append-only audit log.",
            [
                "First time: go to Sign In & Setup → Initial Owner Setup → create your Owner account.",
                "Once an Owner exists, EVERY business operation is enforced by Rust RBAC permission checks (default-deny).",
                "In Roles & Permissions, select any role to toggle checkboxes and click Save Role Permissions — or type a new Code/Name and click Create Custom Role.",
                "Use Approvals to enforce separation of duties (a requester can never approve their own request)."
            ],
            [
                new("Username", "Unique login name (lowercase)", "cashier1 or amit.acc", "3–40 chars: letters, digits, ., _, -"),
                new("Role Code", "Custom role identifier", "AUDITOR or STORE_LEAD", "Uppercase unique code"),
                new("Role Display Name", "Friendly role title", "Internal Auditor", "Shown in user management & sessions"),
                new("Password", "Login secret hashed with Argon2id", "StaffPass2026!", "Min 8 chars, include at least 1 letter & 1 digit"),
                new("Session Storage", "Encrypted with Windows DPAPI", "session.dpapi (CurrentUser)", "Cleared automatically when you click Sign Out")
            ]),
        new(
            "Data Protection & Backup",
            "WAL-safe SQLite snapshots, AES-256-GCM + Argon2id encryption, L1/L2 verification, safety-backup restore, diagnostics & maintenance.",
            [
                "Open Backups, optionally enter an encryption passphrase (8+ chars), and click Create Backup.",
                "Click Verify L1 (quick checksum & structure) or Verify L2 (isolated decrypt + integrity_check + foreign_key_check).",
                "Before any restore in Recovery Center, AXION automatically creates a PRE_RESTORE safety backup of your live database.",
                "Use Diagnostics & Maintenance to run Integrity Checks, passive WAL Checkpoint, and Optimize."
            ],
            [
                new("Destination Folder", "Where backup files are saved", "D:\\AXION-Backups or USB drive", "Default: %LocalAppData%\\AXION\\backups"),
                new("Encryption Passphrase", "Optional AES-256-GCM backup password", "BackupKey#2026", "Min 8 chars — NEVER stored; keep it safe for recovery!"),
                new("Run Hour (UTC)", "Scheduled backup hour (0–23)", "2 (for 02:00 UTC)", "Schedule persists in SQLite backup_schedule"),
                new("Max Retained Backups", "Maximum backup count to keep", "30", "Sole valid backup is never deleted"),
                new("Restore Target Path", "Where recovered copy is written", "D:\\AXION-Backups\\recovered.db", "Restores safely to a file without overwriting live DB")
            ])
    ];
}
