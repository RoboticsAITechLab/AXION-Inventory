# User Guide — AXION Inventory v1.0.0

## Implemented Modules
- **Settings:** Business Profile, Regional Preferences, Multi-Currency (USD, CAD, EUR, GBP, INR), Tax Profiles, and Cloud Readiness configuration.
- **Products:** Categories, brands, units, SKUs, barcodes, cost/sale pricing, reorder thresholds.
- **Inventory & Warehouses:** Stock-in, stock-out, adjustments, damaged/expired goods, multi-warehouse allocations, cost-preserving FIFO transfers, physical stock verification counts.
- **Suppliers & Supplier Product Catalogue:** Full extended supplier commercial profiles (email, website, tax ID, billing/shipping addresses, credit limit, lead time, payment terms), Activate/Deactivate/Archive, and `supplier_products` mappings with preferred-supplier exclusivity and GRN-only last purchase price.
- **Purchases:** Purchase requisitions, PO creation & validated lifecycle (`Mark Sent`, `Complete PO`, `Cancel PO`), partial/multiple GRNs with accepted/rejected quantities creating warehouse-owned FIFO layers, supplier returns, and 3-way invoice matching.
- **Sales & Multi-Line FIFO Returns:** Sales orders, fulfilment consuming warehouse FIFO layers, invoicing, payments, and multi-line sales returns with independent per-line `Restock` / `Non-Restocked` disposition and line-level detail inspection.
- **Accounting & Valuation:** Double-entry journal ledger, Chart of Accounts, financial statements, AP/AR aging, product-level FIFO/WAC valuation, FIFO cost-layer drill-down, and warehouse-level FIFO valuation breakdown.
- **Reports & CSV Exports:** Stock Summary, Low Stock, Out of Stock, Stock Movements, Adjustments, Warehouse Stock, Discrepancy, Valuation (FIFO/WAC), FIFO Transfers, FIFO Consumptions, FIFO Returns, Supplier Directory, PO Summary, Outstanding POs, GRN History, and Purchase Price History.
