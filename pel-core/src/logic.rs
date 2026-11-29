//! Business rules ported from the PEL forms. Functions here are pure so they
//! can be golden-tested against the generated databases without a UI.

use chrono::{Duration, NaiveDate};

use crate::models::{ArCheque, ArInvoice, ArPayment, RefOrderLine};

/// Port of tUtil Round(x, 2).
pub fn round2(v: f64) -> f64 {
    (v * 100.0 + 0.5).floor() / 100.0
}

/// fmRefOrder.cpp: line subtotal displayed in the order grid.
pub fn line_subtotal(ordqty: i64, price: f64) -> f64 {
    ordqty as f64 * price
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OrderTotals {
    pub subtotal: f64,
    pub gstax: f64,
    pub total: f64,
}

/// fmRefOrder.cpp CalculateTotal().
pub fn order_totals(lines: &[RefOrderLine], gst_rate: f64, gst_enabled: bool) -> OrderTotals {
    let subtotal = lines.iter().map(|l| line_subtotal(l.ordqty, l.price)).sum();
    let subtotal = round2(subtotal);
    let gstax = if gst_enabled { round2(subtotal * gst_rate) } else { 0.0 };
    OrderTotals { subtotal, gstax, total: round2(subtotal + gstax) }
}

/// fmRefOrderAnalysis.cpp: discounted value used for YTD Ord/Shp aggregates.
pub fn discounted_amount(qty: i64, price: f64, disc1: i64, disc2: i64) -> f64 {
    qty as f64 * price
        * ((100.0 - disc1 as f64) / 100.0)
        * ((100.0 - disc2 as f64) / 100.0)
}

/// fmSalesOrder.cpp actSaveOrdItemExecute(). The legacy code uses the
/// "bulk discount" field as both the quantity threshold and the discount
/// value; that behavior is intentional and preserved here.
pub fn sales_line_sub(qty: i64, price: f64, voldisc: f64) -> f64 {
    let volqty = voldisc as i64;
    let disc = if qty >= volqty { voldisc - volqty as f64 } else { 0.0 };
    qty as f64 * price * (1.0 - disc)
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgingLine {
    pub inv1: String,
    pub inv2: String,
    pub invdate: String,
    pub duedate: String,
    pub current: f64,
    pub days1_30: f64,
    pub days31_60: f64,
    pub days61: f64,
    pub payment: f64,
    pub remark: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgingReport {
    pub customer: String,
    pub customer_name: String,
    pub lines: Vec<AgingLine>,
    pub current: f64,
    pub days1_30: f64,
    pub days31_60: f64,
    pub days61: f64,
    pub payments: f64,
    pub balance_forward: f64,
    pub net_ar: f64,
    pub cheques: Vec<ArCheque>,
    pub comments: Vec<String>,
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// fmARAging.cpp actFindExecute(): bucket unpaid invoices by due date as of
/// `as_of`, merge them chronologically with unpaid payments, then compute
/// balance forward and net A/R.
pub fn aging_report(
    customer: &str,
    customer_name: &str,
    invoices: &[ArInvoice],
    payments: &[ArPayment],
    cheques: &[ArCheque],
    comments: &[String],
    as_of: &str,
) -> AgingReport {
    let mut report = AgingReport {
        customer: customer.to_string(),
        customer_name: customer_name.to_string(),
        comments: comments.to_vec(),
        cheques: cheques.to_vec(),
        ..Default::default()
    };

    // Legacy queries compare the literal strings 'True' and 'False'.
    report.balance_forward = round2(invoices
        .iter()
        .filter(|i| i.cust == customer && i.balanced == "True")
        .map(|i| i.invamt)
        .sum::<f64>()
        - payments
            .iter()
            .filter(|p| p.cust == customer && p.balanced == "True")
            .map(|p| p.payamt)
            .sum::<f64>());

    let mut inv: Vec<&ArInvoice> = invoices
        .iter()
        .filter(|i| i.cust == customer && i.balanced == "False")
        .collect();
    let mut pay: Vec<&ArPayment> = payments
        .iter()
        .filter(|p| p.cust == customer && p.balanced == "False")
        .collect();
    inv.sort_by(|a, b| a.invdate.cmp(&b.invdate));
    pay.sort_by(|a, b| a.paydate.cmp(&b.paydate));

    let asof_date = parse_date(as_of);
    let mut ii = 0usize;
    let mut pi = 0usize;
    while ii < inv.len() || pi < pay.len() {
        let take_invoice = if pi >= pay.len() {
            true
        } else if ii >= inv.len() {
            false
        } else {
            inv[ii].invdate < pay[pi].paydate
        };
        if take_invoice {
            let i = inv[ii];
            let mut line = AgingLine {
                inv1: i.inv1.clone(),
                inv2: i.inv2.clone(),
                invdate: i.invdate.clone(),
                duedate: i.duedate.clone(),
                remark: i.remark.clone(),
                ..Default::default()
            };
            let bucket = match (parse_date(&i.duedate), asof_date) {
                (Some(due), Some(asof)) if due > asof => 0,
                (Some(due), Some(asof)) if due + Duration::days(30) > asof => 1,
                (Some(due), Some(asof)) if due + Duration::days(60) > asof => 2,
                (Some(_), Some(_)) => 3,
                // Invalid legacy dates still participate as "current",
                // matching the string comparisons in the C++ code path.
                _ => 0,
            };
            match bucket {
                0 => line.current = i.invamt,
                1 => line.days1_30 = i.invamt,
                2 => line.days31_60 = i.invamt,
                _ => line.days61 = i.invamt,
            }
            report.current += line.current;
            report.days1_30 += line.days1_30;
            report.days31_60 += line.days31_60;
            report.days61 += line.days61;
            report.lines.push(line);
            ii += 1;
        } else {
            let p = pay[pi];
            report.payments += p.payamt;
            report.lines.push(AgingLine {
                inv1: p.invnos.clone(),
                invdate: p.paydate.clone(),
                payment: p.payamt,
                remark: p.remark.clone(),
                ..Default::default()
            });
            pi += 1;
        }
    }

    report.net_ar = round2(
        report.balance_forward
            + report.current
            + report.days1_30
            + report.days31_60
            + report.days61
            - report.payments,
    );
    report
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HistoryLine {
    pub kind: &'static str,
    pub rowid: i64,
    pub amt1: f64,
    pub amt2: f64,
    pub cust: String,
    pub duedate: String,
    pub invnos: String,
    pub trndate: String,
    pub remark: String,
}

/// fmARHistory.cpp: UNION of invoice amounts and payment amounts ordered by
/// transaction date. The legacy SQL aliases invoice amount as AMT1 and
/// payment amount as AMT2 (both appear in the same AMT column in the UI).
pub fn ar_history(
    invoices: &[ArInvoice],
    payments: &[ArPayment],
    customer: &str,
    from: &str,
) -> Vec<HistoryLine> {
    let mut lines = Vec::new();
    for (idx, i) in invoices.iter().enumerate() {
        if i.cust == customer && (from.is_empty() || i.invdate.as_str() >= from) {
            lines.push(HistoryLine {
                kind: "invoice",
                rowid: idx as i64,
                amt1: i.invamt,
                amt2: 0.0,
                cust: i.cust.clone(),
                duedate: i.duedate.clone(),
                invnos: i.inv1.clone(),
                trndate: i.invdate.clone(),
                remark: i.remark.clone(),
            });
        }
    }
    for (idx, p) in payments.iter().enumerate() {
        if p.cust == customer && (from.is_empty() || p.paydate.as_str() >= from) {
            lines.push(HistoryLine {
                kind: "payment",
                rowid: idx as i64,
                amt1: 0.0,
                amt2: p.payamt,
                cust: p.cust.clone(),
                invnos: p.invnos.clone(),
                trndate: p.paydate.clone(),
                remark: p.remark.clone(),
                ..Default::default()
            });
        }
    }
    lines.sort_by(|a, b| a.trndate.cmp(&b.trndate));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_order_totals_match_legacy_rounding() {
        let lines = vec![
            RefOrderLine { ordqty: 3, price: 10.0, ..Default::default() },
            RefOrderLine { ordqty: 1, price: 5.555, ..Default::default() },
        ];
        let t = order_totals(&lines, 0.05, true);
        assert_eq!(t.subtotal, 35.56);
        assert_eq!(t.gstax, 1.78);
        assert_eq!(t.total, 37.34);
    }

    #[test]
    fn analysis_discounts_include_one_hundred_percent() {
        assert_eq!(discounted_amount(10, 5.0, 0, 0), 50.0);
        assert_eq!(discounted_amount(10, 5.0, 10, 0), 45.0);
        assert_eq!(discounted_amount(10, 5.0, 100, 0), 0.0);
    }

    #[test]
    fn sales_order_bulk_discount_uses_legacy_fields() {
        assert_eq!(sales_line_sub(2, 10.0, 5.0), 20.0); // qty < threshold
        assert_eq!(sales_line_sub(5, 10.0, 5.0), 50.0); // discount = 5 - 5 = 0 (legacy quirk)
    }

    #[test]
    fn aging_buckets_by_due_date() {
        let as_of = "2026-11-28";
        let invoices = vec![
            ArInvoice { inv1: "A".into(), cust: "C".into(), invdate: "2026-11-01".into(), duedate: "2026-12-01".into(), invamt: 100.0, balanced: "False".into(), ..Default::default() },
            ArInvoice { inv1: "B".into(), cust: "C".into(), invdate: "2026-10-01".into(), duedate: "2026-11-20".into(), invamt: 200.0, balanced: "False".into(), ..Default::default() },
            ArInvoice { inv1: "C".into(), cust: "C".into(), invdate: "2026-08-01".into(), duedate: "2026-09-30".into(), invamt: 300.0, balanced: "False".into(), ..Default::default() },
            ArInvoice { inv1: "D".into(), cust: "C".into(), invdate: "2026-06-01".into(), duedate: "2026-07-20".into(), invamt: 400.0, balanced: "False".into(), ..Default::default() },
            ArInvoice { inv1: "OLD".into(), cust: "C".into(), invdate: "2020-01-01".into(), duedate: "2020-01-01".into(), invamt: 1000.0, balanced: "True".into(), ..Default::default() },
        ];
        let payments = vec![
            ArPayment { cust: "C".into(), paydate: "2026-11-10".into(), payamt: 50.0, balanced: "False".into(), ..Default::default() },
        ];
        let r = aging_report("C", "Test", &invoices, &payments, &[], &[], as_of);
        assert_eq!(r.balance_forward, 1000.0);
        assert_eq!(r.current, 100.0);
        assert_eq!(r.days1_30, 200.0);
        assert_eq!(r.days31_60, 300.0);
        assert_eq!(r.days61, 400.0);
        assert_eq!(r.payments, 50.0);
        assert_eq!(r.net_ar, 1950.0);
    }
}
