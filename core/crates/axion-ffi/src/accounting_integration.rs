//! FFI router for Batch 08.1 Automatic GL Posting & GST Summary / Reconciliation.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    Database, get_auto_post_gl, get_gst_summary, post_cogs_for_fulfilment_to_gl,
    post_purchase_invoice_to_gl, post_purchase_return_to_gl, post_sales_invoice_to_gl,
    post_sales_payment_to_gl, post_sales_return_to_gl, post_supplier_payment_to_gl,
    set_auto_post_gl,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum IntegrationCommand {
    PostSalesInvoiceToGl {
        invoice_id: String,
    },
    PostSalesPaymentToGl {
        payment_id: String,
    },
    PostPurchaseInvoiceToGl {
        purchase_invoice_id: String,
    },
    PostSupplierPaymentToGl {
        supplier_payment_id: String,
    },
    PostCogsForFulfilmentToGl {
        fulfilment_id: String,
    },
    PostSalesReturnToGl {
        return_id: String,
    },
    PostPurchaseReturnToGl {
        purchase_return_id: String,
    },
    GetGstSummary {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
    },
    GetAccountingSettings,
    SaveAccountingSettings {
        auto_post_gl: bool,
    },
}

#[derive(Serialize)]
struct AccountingSettingsDto {
    auto_post_gl: bool,
}

#[derive(Serialize)]
struct JournalDto {
    id: String,
    doc_number: String,
    entry_date_ms: i64,
    status: String,
    source_type: String,
    source_id: Option<String>,
    description: String,
    total_minor: i64,
    reverses_entry_id: Option<String>,
}

#[derive(Serialize)]
struct GstSummaryDto {
    from_ms: Option<i64>,
    to_ms: Option<i64>,
    outward_invoice_count: i64,
    outward_taxable_minor: i64,
    output_tax_minor: i64,
    inward_invoice_count: i64,
    inward_taxable_minor: i64,
    input_tax_minor: i64,
    net_tax_liability_minor: i64,
    gl_output_tax_minor: i64,
    gl_input_tax_minor: i64,
    is_reconciled: bool,
    basis_note: String,
}

fn parse_id(raw: &str, label: &str) -> Result<EntityId, String> {
    EntityId::parse_str(raw.trim()).map_err(|_| format!("Invalid {label}: '{raw}'"))
}

const INTEGRATION_OPS: &[&str] = &[
    "post_sales_invoice_to_gl",
    "post_sales_payment_to_gl",
    "post_purchase_invoice_to_gl",
    "post_supplier_payment_to_gl",
    "post_cogs_for_fulfilment_to_gl",
    "post_sales_return_to_gl",
    "post_purchase_return_to_gl",
    "get_gst_summary",
    "get_accounting_settings",
    "save_accounting_settings",
];

pub fn try_dispatch_accounting_integration(
    db: &mut Database,
    business_id: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    #[derive(Deserialize)]
    struct OpProbe {
        op: String,
    }
    let probe: OpProbe = serde_json::from_str(req_json).ok()?;
    if !INTEGRATION_OPS.contains(&probe.op.as_str()) {
        return None;
    }

    let cmd: IntegrationCommand = match serde_json::from_str(req_json) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid accounting integration command: {e}"),
            ));
        }
    };

    Some(match cmd {
        IntegrationCommand::PostSalesInvoiceToGl { invoice_id } => {
            let id = match parse_id(&invoice_id, "invoice_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_sales_invoice_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostSalesPaymentToGl { payment_id } => {
            let id = match parse_id(&payment_id, "payment_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_sales_payment_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostPurchaseInvoiceToGl {
            purchase_invoice_id,
        } => {
            let id = match parse_id(&purchase_invoice_id, "purchase_invoice_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_purchase_invoice_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostSupplierPaymentToGl {
            supplier_payment_id,
        } => {
            let id = match parse_id(&supplier_payment_id, "supplier_payment_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_supplier_payment_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostCogsForFulfilmentToGl { fulfilment_id } => {
            let id = match parse_id(&fulfilment_id, "fulfilment_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_cogs_for_fulfilment_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostSalesReturnToGl { return_id } => {
            let id = match parse_id(&return_id, "return_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_sales_return_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::PostPurchaseReturnToGl { purchase_return_id } => {
            let id = match parse_id(&purchase_return_id, "purchase_return_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match post_purchase_return_to_gl(db, business_id, id) {
                Ok(j) => ok_json(JournalDto {
                    id: j.id,
                    doc_number: j.doc_number,
                    entry_date_ms: j.entry_date_ms,
                    status: j.status,
                    source_type: j.source_type,
                    source_id: j.source_id,
                    description: j.description,
                    total_minor: j.total_minor,
                    reverses_entry_id: j.reverses_entry_id,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::GetGstSummary { from_ms, to_ms } => {
            match get_gst_summary(db, business_id, from_ms, to_ms) {
                Ok(r) => ok_json(GstSummaryDto {
                    from_ms: r.from_ms,
                    to_ms: r.to_ms,
                    outward_invoice_count: r.outward_invoice_count,
                    outward_taxable_minor: r.outward_taxable_minor,
                    output_tax_minor: r.output_tax_minor,
                    inward_invoice_count: r.inward_invoice_count,
                    inward_taxable_minor: r.inward_taxable_minor,
                    input_tax_minor: r.input_tax_minor,
                    net_tax_liability_minor: r.net_tax_liability_minor,
                    gl_output_tax_minor: r.gl_output_tax_minor,
                    gl_input_tax_minor: r.gl_input_tax_minor,
                    is_reconciled: r.is_reconciled,
                    basis_note: r.basis_note,
                }),
                Err(e) => map_storage_err(e),
            }
        }
        IntegrationCommand::GetAccountingSettings => match get_auto_post_gl(db, business_id) {
            Ok(enabled) => ok_json(AccountingSettingsDto {
                auto_post_gl: enabled,
            }),
            Err(e) => map_storage_err(e),
        },
        IntegrationCommand::SaveAccountingSettings { auto_post_gl } => {
            match set_auto_post_gl(db, business_id, auto_post_gl) {
                Ok(enabled) => ok_json(AccountingSettingsDto {
                    auto_post_gl: enabled,
                }),
                Err(e) => map_storage_err(e),
            }
        }
    })
}
