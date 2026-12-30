//! FFI router for Supplier Payments, Multi-Invoice Allocations, Reversals, Payables,
//! Draft PO Line-Item Editing & Warehouse-Scoped Partial GRN Receiving.

use crate::{STATUS_BAD_REQUEST, err_json, map_storage_err, ok_json};
use axion_domain::EntityId;
use axion_storage::{
    Database, PoLineInput, SupplierAllocationInput, allocate_supplier_payment, get_auto_post_gl,
    list_supplier_payables, list_supplier_payment_allocations, list_supplier_payments,
    post_supplier_payment_to_gl, receive_po_goods_to_warehouse, record_supplier_payment,
    reverse_supplier_payment, update_draft_purchase_order_lines,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct AllocationJson {
    purchase_invoice_id: String,
    amount_minor: i64,
}

#[derive(Deserialize)]
struct PoLineJson {
    product_id: String,
    ordered_scaled: i64,
    unit_cost_minor: i64,
    #[serde(default)]
    discount_bps: i64,
    #[serde(default)]
    tax_rate_bps: i64,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum SupplierPaymentCommand {
    UpdateDraftPurchaseOrder {
        po_id: String,
        #[serde(default)]
        shipping_minor: i64,
        notes: Option<String>,
        lines: Vec<PoLineJson>,
    },
    ReceivePoGoodsToWarehouse {
        po_id: String,
        po_item_id: String,
        warehouse_id: String,
        product_id: String,
        accepted_scaled: i64,
        #[serde(default)]
        rejected_scaled: i64,
        unit_cost_minor: i64,
        delivery_ref: Option<String>,
        idempotency_key: Option<String>,
    },
    RecordSupplierPayment {
        supplier_id: String,
        payment_date_ms: Option<i64>,
        method: String,
        currency_code: String,
        amount_minor: i64,
        reference_no: Option<String>,
        notes: Option<String>,
        idempotency_key: Option<String>,
        #[serde(default)]
        allocations: Vec<AllocationJson>,
    },
    AllocateSupplierPayment {
        payment_id: String,
        allocations: Vec<AllocationJson>,
    },
    ReverseSupplierPayment {
        payment_id: String,
        reason: String,
    },
    ListSupplierPayments {
        supplier_id: Option<String>,
    },
    ListSupplierPaymentAllocations {
        payment_id: Option<String>,
        purchase_invoice_id: Option<String>,
    },
    ListSupplierPayables,
}

#[derive(Serialize)]
struct PaymentCreatedDto {
    id: String,
    doc_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_post_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_journal_doc_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gl_error: Option<String>,
}

#[derive(Serialize)]
struct SupplierPaymentDto {
    id: String,
    doc_number: String,
    supplier_id: String,
    supplier_name: String,
    payment_date_ms: i64,
    method: String,
    currency_code: String,
    amount_minor: i64,
    allocated_minor: i64,
    unallocated_minor: i64,
    reference_no: Option<String>,
    notes: Option<String>,
    status: String,
    reversed_at_ms: Option<i64>,
    reversal_reason: Option<String>,
    created_at: i64,
}

#[derive(Serialize)]
struct AllocationDto {
    id: String,
    payment_id: String,
    payment_doc_number: String,
    purchase_invoice_id: String,
    invoice_doc_number: String,
    supplier_invoice_no: String,
    amount_minor: i64,
    status: String,
    created_at: i64,
    reversed_at_ms: Option<i64>,
}

#[derive(Serialize)]
struct PayableDto {
    supplier_id: String,
    supplier_code: Option<String>,
    supplier_name: String,
    invoice_count: i64,
    open_invoice_count: i64,
    total_invoiced_minor: i64,
    total_paid_minor: i64,
    outstanding_minor: i64,
    unallocated_payments_minor: i64,
    net_payable_minor: i64,
}

fn parse_id(raw: &str, label: &str) -> Result<EntityId, String> {
    EntityId::parse_str(raw.trim()).map_err(|_| format!("Invalid {label}: '{raw}'"))
}

const SUP_PAY_OPS: &[&str] = &[
    "update_draft_purchase_order",
    "receive_po_goods_to_warehouse",
    "record_supplier_payment",
    "allocate_supplier_payment",
    "reverse_supplier_payment",
    "list_supplier_payments",
    "list_supplier_payment_allocations",
    "list_supplier_payables",
];

pub fn try_dispatch_supplier_payments(
    db: &mut Database,
    business_id: EntityId,
    req_json: &str,
) -> Option<(i32, String)> {
    #[derive(Deserialize)]
    struct OpProbe {
        op: String,
    }
    let probe: OpProbe = serde_json::from_str(req_json).ok()?;
    if !SUP_PAY_OPS.contains(&probe.op.as_str()) {
        return None;
    }

    let cmd: SupplierPaymentCommand = match serde_json::from_str(req_json) {
        Ok(c) => c,
        Err(e) => {
            return Some(err_json(
                STATUS_BAD_REQUEST,
                "BAD_REQUEST",
                format!("Invalid supplier payment command: {e}"),
            ));
        }
    };

    Some(match cmd {
        SupplierPaymentCommand::UpdateDraftPurchaseOrder {
            po_id,
            shipping_minor,
            notes,
            lines,
        } => {
            let pid = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let mut parsed = Vec::with_capacity(lines.len());
            for l in lines {
                let prod_id = match parse_id(&l.product_id, "product_id") {
                    Ok(v) => v,
                    Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
                };
                parsed.push(PoLineInput {
                    product_id: prod_id,
                    ordered_scaled: l.ordered_scaled,
                    unit_cost_minor: l.unit_cost_minor,
                    discount_bps: l.discount_bps,
                    tax_rate_bps: l.tax_rate_bps,
                });
            }
            match update_draft_purchase_order_lines(
                db,
                business_id,
                pid,
                shipping_minor,
                notes.as_deref(),
                &parsed,
            ) {
                Ok(total_minor) => ok_json(total_minor),
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::ReceivePoGoodsToWarehouse {
            po_id,
            po_item_id,
            warehouse_id,
            product_id,
            accepted_scaled,
            rejected_scaled,
            unit_cost_minor,
            delivery_ref,
            idempotency_key,
        } => {
            let pid = match parse_id(&po_id, "po_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let item_id = match parse_id(&po_item_id, "po_item_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let wh_id = match parse_id(&warehouse_id, "warehouse_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let prod_id = match parse_id(&product_id, "product_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match receive_po_goods_to_warehouse(
                db,
                business_id,
                pid,
                item_id,
                prod_id,
                accepted_scaled,
                rejected_scaled,
                unit_cost_minor,
                delivery_ref.as_deref(),
                idempotency_key.as_deref(),
                Some(wh_id),
            ) {
                Ok(grn_no) => ok_json(&grn_no),
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::RecordSupplierPayment {
            supplier_id,
            payment_date_ms,
            method,
            currency_code,
            amount_minor,
            reference_no,
            notes,
            idempotency_key,
            allocations,
        } => {
            let sid = match parse_id(&supplier_id, "supplier_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let mut parsed = Vec::with_capacity(allocations.len());
            for a in allocations {
                let inv_id = match parse_id(&a.purchase_invoice_id, "purchase_invoice_id") {
                    Ok(v) => v,
                    Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
                };
                parsed.push(SupplierAllocationInput {
                    purchase_invoice_id: inv_id,
                    amount_minor: a.amount_minor,
                });
            }
            match record_supplier_payment(
                db,
                business_id,
                sid,
                payment_date_ms,
                &method,
                &currency_code,
                amount_minor,
                reference_no.as_deref(),
                notes.as_deref(),
                idempotency_key.as_deref(),
                &parsed,
            ) {
                Ok((id, doc_number)) => {
                    let (gl_post_status, gl_journal_doc_number, gl_error) =
                        match get_auto_post_gl(db, business_id) {
                            Ok(true) => match post_supplier_payment_to_gl(db, business_id, id) {
                                Ok(je) => (Some("POSTED".to_string()), Some(je.doc_number), None),
                                Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                            },
                            Ok(false) => (Some("SKIPPED".to_string()), None, None),
                            Err(e) => (Some("FAILED".to_string()), None, Some(e.to_string())),
                        };
                    ok_json(&PaymentCreatedDto {
                        id: id.to_string(),
                        doc_number,
                        gl_post_status,
                        gl_journal_doc_number,
                        gl_error,
                    })
                }
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::AllocateSupplierPayment {
            payment_id,
            allocations,
        } => {
            let pay_id = match parse_id(&payment_id, "payment_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let mut parsed = Vec::with_capacity(allocations.len());
            for a in allocations {
                let inv_id = match parse_id(&a.purchase_invoice_id, "purchase_invoice_id") {
                    Ok(v) => v,
                    Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
                };
                parsed.push(SupplierAllocationInput {
                    purchase_invoice_id: inv_id,
                    amount_minor: a.amount_minor,
                });
            }
            match allocate_supplier_payment(db, business_id, pay_id, &parsed) {
                Ok(allocated_minor) => ok_json(allocated_minor),
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::ReverseSupplierPayment { payment_id, reason } => {
            let pay_id = match parse_id(&payment_id, "payment_id") {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match reverse_supplier_payment(db, business_id, pay_id, &reason) {
                Ok(doc_no) => ok_json(&doc_no),
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::ListSupplierPayments { supplier_id } => {
            let sid = match supplier_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "supplier_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match list_supplier_payments(db, business_id, sid) {
                Ok(rows) => {
                    let dtos: Vec<SupplierPaymentDto> = rows
                        .into_iter()
                        .map(|r| SupplierPaymentDto {
                            id: r.id.to_string(),
                            doc_number: r.doc_number,
                            supplier_id: r.supplier_id.to_string(),
                            supplier_name: r.supplier_name,
                            payment_date_ms: r.payment_date_ms,
                            method: r.method,
                            currency_code: r.currency_code,
                            amount_minor: r.amount_minor,
                            allocated_minor: r.allocated_minor,
                            unallocated_minor: r.unallocated_minor,
                            reference_no: r.reference_no,
                            notes: r.notes,
                            status: r.status,
                            reversed_at_ms: r.reversed_at_ms,
                            reversal_reason: r.reversal_reason,
                            created_at: r.created_at,
                        })
                        .collect();
                    ok_json(&dtos)
                }
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::ListSupplierPaymentAllocations {
            payment_id,
            purchase_invoice_id,
        } => {
            let pay_id = match payment_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "payment_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            let inv_id = match purchase_invoice_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| parse_id(s, "purchase_invoice_id"))
                .transpose()
            {
                Ok(v) => v,
                Err(e) => return Some(err_json(STATUS_BAD_REQUEST, "BAD_REQUEST", e)),
            };
            match list_supplier_payment_allocations(db, business_id, pay_id, inv_id) {
                Ok(rows) => {
                    let dtos: Vec<AllocationDto> = rows
                        .into_iter()
                        .map(|r| AllocationDto {
                            id: r.id.to_string(),
                            payment_id: r.payment_id.to_string(),
                            payment_doc_number: r.payment_doc_number,
                            purchase_invoice_id: r.purchase_invoice_id.to_string(),
                            invoice_doc_number: r.invoice_doc_number,
                            supplier_invoice_no: r.supplier_invoice_no,
                            amount_minor: r.amount_minor,
                            status: r.status,
                            created_at: r.created_at,
                            reversed_at_ms: r.reversed_at_ms,
                        })
                        .collect();
                    ok_json(&dtos)
                }
                Err(e) => map_storage_err(e),
            }
        }
        SupplierPaymentCommand::ListSupplierPayables => {
            match list_supplier_payables(db, business_id) {
                Ok(rows) => {
                    let dtos: Vec<PayableDto> = rows
                        .into_iter()
                        .map(|r| PayableDto {
                            supplier_id: r.supplier_id.to_string(),
                            supplier_code: r.supplier_code,
                            supplier_name: r.supplier_name,
                            invoice_count: r.invoice_count,
                            open_invoice_count: r.open_invoice_count,
                            total_invoiced_minor: r.total_invoiced_minor,
                            total_paid_minor: r.total_paid_minor,
                            outstanding_minor: r.outstanding_minor,
                            unallocated_payments_minor: r.unallocated_payments_minor,
                            net_payable_minor: r.net_payable_minor,
                        })
                        .collect();
                    ok_json(&dtos)
                }
                Err(e) => map_storage_err(e),
            }
        }
    })
}
