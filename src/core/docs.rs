//! Branded printable documents: receipts, resident and owner statements,
//! move-out deposit statements and reconciliation reports.
use super::dates::*;
use super::ledger::{BankItem, OwnerStatement, StatementCategory};
use super::model::*;
use super::money::{Currency, Money};
use super::pdf::*;
use chrono::NaiveDate;

const LEFT: f32 = 54.0;
const RIGHT: f32 = PAGE_W - 54.0;
const BOTTOM: f32 = PAGE_H - 64.0;

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Right,
}

pub struct Col {
    pub title: &'static str,
    pub x: f32,
    pub width: f32,
    pub align: Align,
}

struct Doc<'a> {
    pdf: Pdf,
    y: f32,
    db: &'a Db,
    title: String,
    page: u32,
}

impl<'a> Doc<'a> {
    fn new(db: &'a Db, title: &str, meta: &[(String, String)]) -> Doc<'a> {
        let mut d = Doc { pdf: Pdf::new(title), y: 0.0, db, title: title.to_string(), page: 1 };
        d.header(meta);
        d
    }

    fn header(&mut self, meta: &[(String, String)]) {
        let s = &self.db.settings;
        self.pdf.rect(0.0, 0.0, PAGE_W, 5.0, ACCENT);
        // The firm's monogram: these are the firm's documents, not ours.
        let initials: String = s.company.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase();
        self.pdf.rect(LEFT, 42.0, 18.0, 18.0, INK);
        self.pdf.text_center(LEFT + 9.0, 54.5, 7.5, true, WHITE, &initials);
        self.pdf.text(LEFT + 26.0, 58.0, 15.0, true, INK, &s.company);
        let mut y = 74.0;
        for line in [s.address.as_str(), &[s.phone.as_str(), s.email.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join("  ·  ")] {
            if !line.is_empty() {
                self.pdf.text(LEFT + 26.0, y, 8.5, false, MUTED, line);
                y += 12.0;
            }
        }
        self.pdf.text_right(RIGHT, 58.0, 17.0, true, INK, &self.title.to_uppercase());
        let mut my = 76.0;
        for (k, v) in meta {
            self.pdf.text_right(RIGHT, my, 8.5, false, INK, v);
            self.pdf.text_right(RIGHT - text_width(v, 8.5, false) - 8.0, my, 8.5, false, MUTED, k);
            my += 12.0;
        }
        self.y = y.max(my) + 18.0;
        self.pdf.line(LEFT, self.y, RIGHT, self.y, 0.6, RULE);
        self.y += 24.0;
    }

    fn footer(&mut self) {
        let note = format!("{} · prepared with NextLease · page {}", self.db.settings.company, self.page);
        self.pdf.line(LEFT, PAGE_H - 44.0, RIGHT, PAGE_H - 44.0, 0.4, RULE);
        self.pdf.text(LEFT, PAGE_H - 30.0, 7.5, false, MUTED, &note);
    }

    fn ensure(&mut self, needed: f32) {
        if self.y + needed > BOTTOM {
            self.footer();
            self.pdf.new_page();
            self.page += 1;
            self.pdf.rect(0.0, 0.0, PAGE_W, 5.0, ACCENT);
            self.pdf.text(LEFT, 40.0, 9.0, true, INK, &self.db.settings.company);
            self.pdf.text_right(RIGHT, 40.0, 9.0, false, MUTED, &format!("{} (continued)", self.title));
            self.y = 66.0;
        }
    }

    fn label(&mut self, text: &str) {
        self.ensure(30.0);
        self.pdf.text(LEFT, self.y, 7.5, true, ACCENT, &text.to_uppercase());
        self.y += 14.0;
    }

    fn para(&mut self, text: &str, size: f32, color: Rgb) {
        for line in wrap(text, size, false, RIGHT - LEFT) {
            self.ensure(size + 6.0);
            self.pdf.text(LEFT, self.y, size, false, color, &line);
            self.y += size + 5.0;
        }
    }

    /// Two-column block of label/value pairs.
    fn facts(&mut self, x: f32, pairs: &[(&str, String)]) -> f32 {
        let mut y = self.y;
        for (k, v) in pairs {
            self.pdf.text(x, y, 8.5, false, MUTED, k);
            self.pdf.text(x + 92.0, y, 9.5, false, INK, &fit(v, 9.5, false, 160.0));
            y += 15.0;
        }
        y
    }

    fn table_head(&mut self, cols: &[Col]) {
        self.ensure(40.0);
        self.pdf.rect(LEFT, self.y - 12.0, RIGHT - LEFT, 18.0, TINT);
        for c in cols {
            match c.align {
                Align::Left => self.pdf.text(c.x + 4.0, self.y, 7.5, true, MUTED, &c.title.to_uppercase()),
                Align::Right => self.pdf.text_right(c.x + c.width - 4.0, self.y, 7.5, true, MUTED, &c.title.to_uppercase()),
            }
        }
        self.y += 20.0;
    }

    fn table_row(&mut self, cols: &[Col], cells: &[String], bold: bool) {
        if self.y + 16.0 > BOTTOM {
            self.ensure(400.0);
            self.table_head(cols);
        }
        for (c, v) in cols.iter().zip(cells) {
            let v = fit(v, 9.0, bold, c.width - 8.0);
            match c.align {
                Align::Left => self.pdf.text(c.x + 4.0, self.y, 9.0, bold, INK, &v),
                Align::Right => self.pdf.text_right(c.x + c.width - 4.0, self.y, 9.0, bold, INK, &v),
            }
        }
        self.pdf.line(LEFT, self.y + 6.0, RIGHT, self.y + 6.0, 0.3, RULE);
        self.y += 18.0;
    }

    /// Right-aligned summary line (label … amount).
    fn total(&mut self, label: &str, value: &str, strong: bool) {
        self.ensure(20.0);
        let size = if strong { 11.0 } else { 9.5 };
        self.pdf.text_right(RIGHT - 120.0, self.y, size, strong, if strong { INK } else { MUTED }, label);
        self.pdf.text_right(RIGHT, self.y, size, strong, INK, value);
        if strong {
            self.pdf.line(RIGHT - 300.0, self.y - 14.0, RIGHT, self.y - 14.0, 0.6, INK);
        }
        self.y += size + 8.0;
    }

    fn finish(mut self) -> Vec<u8> {
        self.footer();
        self.pdf.finish()
    }
}

fn cur(db: &Db) -> Currency {
    Currency::new(&db.settings.currency)
}

/// A receipt for money received.
pub fn receipt(db: &Db, payment_id: &str) -> Option<Vec<u8>> {
    let p = db.payments.iter().find(|p| p.id == payment_id)?;
    let lease = db.lease(&p.lease_id)?;
    let tenant = db.tenant(&lease.tenant_id);
    let c = cur(db);
    let number = p.receipt_no.map(|n| format!("R-{n:05}")).unwrap_or_else(|| "—".into());
    let mut d = Doc::new(db, "Receipt", &[("No.".into(), number), ("Date".into(), fmt_date(p.date))]);
    d.label("Received from");
    let y_left = d.facts(
        LEFT,
        &[
            ("Resident", tenant.map(|t| t.name.clone()).unwrap_or_default()),
            ("Unit", db.unit_label(&lease.unit_id)),
            ("Address", db.unit(&lease.unit_id).and_then(|u| db.property(&u.property_id)).map(|p| p.address.clone()).unwrap_or_default()),
        ],
    );
    let y_right = d.facts(
        330.0,
        &[
            ("Method", if p.method.is_empty() { "—".into() } else { p.method.clone() }),
            ("Reference", if p.memo.is_empty() { "—".into() } else { p.memo.clone() }),
            ("Applied to", if p.applies_to == AppliesTo::Deposit { "Security deposit".into() } else { "Rent & charges".into() }),
        ],
    );
    d.y = y_left.max(y_right) + 16.0;
    d.pdf.rect(LEFT, d.y, RIGHT - LEFT, 64.0, TINT);
    d.pdf.text(LEFT + 18.0, d.y + 26.0, 9.0, false, MUTED, "Amount received");
    d.pdf.text(LEFT + 18.0, d.y + 50.0, 24.0, true, INK, &c.fmt(p.amount));
    let bal = db.statement(&lease.id).iter().find(|r| r.id == p.id).map(|r| r.balance).unwrap_or_else(|| db.lease_balance(&lease.id));
    d.pdf.text_right(RIGHT - 18.0, d.y + 26.0, 9.0, false, MUTED, "Balance after this payment");
    d.pdf.text_right(RIGHT - 18.0, d.y + 50.0, 15.0, true, if bal.is_positive() { ACCENT } else { INK }, &c.fmt(bal));
    d.y += 96.0;
    d.para("Thank you. Please keep this receipt for your records.", 9.5, MUTED);
    d.y += 30.0;
    d.pdf.line(LEFT, d.y, LEFT + 200.0, d.y, 0.5, INK);
    d.pdf.text(LEFT, d.y + 12.0, 8.0, false, MUTED, &format!("Received by, for {}", db.settings.company));
    d.y += 20.0;
    Some(d.finish())
}

/// A resident's account statement with running balance.
pub fn resident_statement(db: &Db, lease_id: &str, today: NaiveDate) -> Option<Vec<u8>> {
    let lease = db.lease(lease_id)?;
    let c = cur(db);
    let mut d = Doc::new(db, "Statement", &[("Date".into(), fmt_date(today)), ("Account".into(), lease.id.chars().take(8).collect())]);
    let end = lease.end.map(fmt_date).unwrap_or_else(|| "Month-to-month".into());
    let y = d.facts(
        LEFT,
        &[
            ("Resident", db.tenant_name(&lease.tenant_id)),
            ("Unit", db.unit_label(&lease.unit_id)),
            ("Lease term", format!("{} – {end}", fmt_date(lease.start))),
        ],
    );
    let bal = db.lease_balance(lease_id);
    d.pdf.rect(330.0, d.y - 12.0, RIGHT - 330.0, 44.0, TINT);
    d.pdf.text(342.0, d.y + 4.0, 8.5, false, MUTED, "Balance due");
    d.pdf.text(342.0, d.y + 24.0, 16.0, true, if bal.is_positive() { ACCENT } else { INK }, &c.fmt(bal));
    d.y = y + 18.0;
    let cols = [
        Col { title: "Date", x: LEFT, width: 74.0, align: Align::Left },
        Col { title: "Description", x: LEFT + 74.0, width: 214.0, align: Align::Left },
        Col { title: "Charges", x: LEFT + 288.0, width: 70.0, align: Align::Right },
        Col { title: "Payments", x: LEFT + 358.0, width: 70.0, align: Align::Right },
        Col { title: "Balance", x: LEFT + 428.0, width: 76.0, align: Align::Right },
    ];
    d.table_head(&cols);
    for r in db.statement(lease_id) {
        d.table_row(
            &cols,
            &[
                fmt_date(r.date),
                r.description.clone(),
                r.charge.map(|m| c.fmt(m)).unwrap_or_default(),
                r.payment.map(|m| c.fmt(m)).unwrap_or_default(),
                c.fmt(r.balance),
            ],
            false,
        );
    }
    d.y += 8.0;
    d.total("Balance due", &c.fmt(bal), true);
    d.total("Security deposit held", &c.fmt(db.deposit_held(lease_id)), false);
    Some(d.finish())
}

/// The monthly owner statement: opening, activity, payout, closing.
pub fn owner_statement(db: &Db, st: &OwnerStatement) -> Option<Vec<u8>> {
    let owner = db.owner(&st.owner_id)?;
    let c = cur(db);
    let mut d = Doc::new(
        db,
        "Owner statement",
        &[("Period".into(), fmt_period(&st.period)), ("Prepared".into(), fmt_date(today()))],
    );
    let props: Vec<String> = db.properties.iter().filter(|p| p.owner_id.as_deref() == Some(owner.id.as_str())).map(|p| p.name.clone()).collect();
    let y = d.facts(
        LEFT,
        &[
            ("Owner", owner.name.clone()),
            ("Properties", if props.is_empty() { "—".into() } else { props.join(", ") }),
            ("Statement dates", format!("{} – {}", fmt_date(st.from), fmt_date(st.to))),
        ],
    );
    // Summary box.
    let bx = 330.0;
    let rows = [
        ("Opening balance", st.opening),
        ("Income collected", st.income),
        ("Expenses paid", st.expenses),
        ("Management fees", st.fees),
        ("Owner contributions", st.contributions + st.adjustments),
        ("Owner payouts", st.payouts),
    ];
    let top = d.y - 12.0;
    d.pdf.rect(bx, top, RIGHT - bx, 22.0 + rows.len() as f32 * 14.0 + 24.0, TINT);
    let mut sy = d.y + 4.0;
    for (k, v) in rows {
        d.pdf.text(bx + 12.0, sy, 8.5, false, MUTED, k);
        d.pdf.text_right(RIGHT - 12.0, sy, 9.0, false, INK, &c.fmt_acct(v));
        sy += 14.0;
    }
    d.pdf.line(bx + 12.0, sy - 6.0, RIGHT - 12.0, sy - 6.0, 0.6, INK);
    d.pdf.text(bx + 12.0, sy + 8.0, 10.0, true, INK, "Closing balance");
    d.pdf.text_right(RIGHT - 12.0, sy + 8.0, 10.5, true, INK, &c.fmt_acct(st.closing));
    d.y = y.max(sy + 30.0) + 10.0;

    let cols = [
        Col { title: "Date", x: LEFT, width: 70.0, align: Align::Left },
        Col { title: "Property", x: LEFT + 70.0, width: 110.0, align: Align::Left },
        Col { title: "Description", x: LEFT + 180.0, width: 244.0, align: Align::Left },
        Col { title: "Amount", x: LEFT + 424.0, width: 80.0, align: Align::Right },
    ];
    let sections = [
        ("Income", vec![StatementCategory::Income]),
        ("Expenses", vec![StatementCategory::Expense]),
        ("Fees, contributions and payouts", vec![StatementCategory::Fee, StatementCategory::Contribution, StatementCategory::Adjustment, StatementCategory::Payout]),
    ];
    for (name, cats) in sections {
        let lines: Vec<_> = st.lines.iter().filter(|l| cats.contains(&l.category)).collect();
        d.label(name);
        if lines.is_empty() {
            d.para("No activity this period.", 9.0, MUTED);
            d.y += 6.0;
            continue;
        }
        d.table_head(&cols);
        for l in &lines {
            d.table_row(&cols, &[fmt_date(l.date), l.property.clone(), l.description.clone(), c.fmt_acct(l.amount)], false);
        }
        let sum: Money = lines.iter().map(|l| l.amount).sum();
        d.table_row(&cols, &[String::new(), String::new(), format!("Total {}", name.to_lowercase()), c.fmt_acct(sum)], true);
        d.y += 10.0;
    }
    d.label("Balances");
    d.total("Closing balance", &c.fmt_acct(st.closing), false);
    d.total("Operating reserve held", &c.fmt_acct(-st.reserve), false);
    d.total("Available for distribution", &c.fmt_acct(st.available), true);
    d.y += 6.0;
    d.para(
        &format!(
            "Security deposits held in trust for residents: {}. Deposits are not owner income until applied at move-out.",
            c.fmt(st.deposits_held)
        ),
        8.5,
        MUTED,
    );
    Some(d.finish())
}

/// Itemized security deposit disposition and final account statement.
pub fn move_out_statement(db: &Db, move_out_id: &str) -> Option<Vec<u8>> {
    let mo = db.move_out(move_out_id)?;
    let lease = db.lease(&mo.lease_id)?;
    let tenant = db.tenant(&lease.tenant_id);
    let c = cur(db);
    let settled = mo.status == MoveOutStatus::Settled;
    let s = db.settlement_preview(&lease.id, &mo.deductions, settled);
    let mut d = Doc::new(
        db,
        "Deposit statement",
        &[("Move-out".into(), fmt_date(mo.date)), ("Issued".into(), fmt_date(mo.settled_on.unwrap_or_else(today)))],
    );
    d.facts(
        LEFT,
        &[
            ("Resident", tenant.map(|t| t.name.clone()).unwrap_or_default()),
            ("Former unit", db.unit_label(&lease.unit_id)),
            ("Forwarding address", if mo.forwarding_address.is_empty() { "—".into() } else { mo.forwarding_address.clone() }),
            ("Lease term", format!("{} – {}", fmt_date(lease.start), fmt_opt(lease.end))),
        ],
    );
    d.y += 70.0;
    d.label("Deductions from deposit");
    let cols = [
        Col { title: "Item", x: LEFT, width: 380.0, align: Align::Left },
        Col { title: "Amount", x: LEFT + 380.0, width: 124.0, align: Align::Right },
    ];
    d.table_head(&cols);
    if mo.deductions.is_empty() {
        d.table_row(&cols, &["No deductions".into(), c.fmt(Money::ZERO)], false);
    }
    for x in &mo.deductions {
        d.table_row(&cols, &[x.description.clone(), c.fmt(x.amount)], false);
    }
    d.y += 12.0;
    let (held, applied, refund, owed) = if settled {
        (mo.deposit_held, mo.deposit_applied, mo.refund, mo.balance_due)
    } else {
        (s.deposit_held, s.applied, s.refund, s.still_owed)
    };
    d.label("Settlement");
    d.total("Security deposit held", &c.fmt(held), false);
    if !settled {
        d.total("Unpaid rent and charges", &c.fmt(s.balance_before), false);
        d.total("Deductions", &c.fmt(s.deductions), false);
    }
    d.total("Deposit applied to account", &c.fmt(applied), false);
    if refund.is_positive() {
        d.total("Refund due to resident", &c.fmt(refund), true);
    } else {
        d.total("Balance owed by resident", &c.fmt(owed), true);
    }
    d.y += 10.0;
    d.para(
        if settled {
            "This statement itemizes how your security deposit was applied. Any refund shown has been issued to the forwarding address above."
        } else {
            "DRAFT: amounts may change until the move-out is settled."
        },
        9.0,
        MUTED,
    );
    d.y += 14.0;
    d.label("Final account activity");
    let cols = [
        Col { title: "Date", x: LEFT, width: 74.0, align: Align::Left },
        Col { title: "Description", x: LEFT + 74.0, width: 280.0, align: Align::Left },
        Col { title: "Amount", x: LEFT + 354.0, width: 70.0, align: Align::Right },
        Col { title: "Balance", x: LEFT + 424.0, width: 80.0, align: Align::Right },
    ];
    d.table_head(&cols);
    let rows = db.statement(&lease.id);
    let start = rows.len().saturating_sub(12);
    for r in &rows[start..] {
        let amt = r.charge.unwrap_or_default() - r.payment.unwrap_or_default();
        d.table_row(&cols, &[fmt_date(r.date), r.description.clone(), c.fmt(amt), c.fmt(r.balance)], false);
    }
    Some(d.finish())
}

pub fn reconciliation_report(db: &Db, rec_id: &str, items: &[BankItem]) -> Option<Vec<u8>> {
    let rec = db.reconciliations.iter().find(|r| r.id == rec_id)?;
    let acct = db.bank_account(&rec.bank_account_id)?;
    let c = cur(db);
    let mut d = Doc::new(
        db,
        "Bank reconciliation",
        &[("Statement".into(), fmt_date(rec.statement_date)), ("Completed".into(), fmt_date(rec.completed_on))],
    );
    let name = if acct.last4.is_empty() { acct.name.clone() } else { format!("{} ••{}", acct.name, acct.last4) };
    d.facts(LEFT, &[("Account", name), ("Institution", if acct.institution.is_empty() { "—".into() } else { acct.institution.clone() })]);
    d.y += 40.0;
    let cleared: Vec<&BankItem> = items.iter().filter(|i| i.cleared.as_deref() == Some(rec_id)).collect();
    let outstanding: Vec<&BankItem> = items.iter().filter(|i| i.cleared.is_none() && i.date <= rec.statement_date).collect();
    let cols = [
        Col { title: "Date", x: LEFT, width: 74.0, align: Align::Left },
        Col { title: "Description", x: LEFT + 74.0, width: 330.0, align: Align::Left },
        Col { title: "Amount", x: LEFT + 404.0, width: 100.0, align: Align::Right },
    ];
    for (title, list) in [("Cleared this reconciliation", &cleared), ("Outstanding (not yet on the bank statement)", &outstanding)] {
        d.label(title);
        d.table_head(&cols);
        if list.is_empty() {
            d.table_row(&cols, &[String::new(), "None".into(), String::new()], false);
        }
        for i in list.iter() {
            d.table_row(&cols, &[fmt_date(i.date), i.description.clone(), c.fmt(i.amount)], false);
        }
        d.y += 12.0;
    }
    let outstanding_sum: Money = outstanding.iter().map(|i| i.amount).sum();
    d.total("Statement ending balance", &c.fmt(rec.statement_balance), false);
    d.total("Outstanding items", &c.fmt(outstanding_sum), false);
    d.total("Adjusted bank balance", &c.fmt(rec.statement_balance + outstanding_sum), true);
    Some(d.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::seed;

    /// Writes every document from the sample portfolio for visual review:
    /// `NEXTLEASE_PDF_DIR=/tmp/pdfs cargo test --lib render_samples -- --ignored`
    #[test]
    #[ignore]
    fn render_samples() {
        let dir = std::path::PathBuf::from(std::env::var("NEXTLEASE_PDF_DIR").unwrap_or_else(|_| "target/pdf-samples".into()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = today();
        let db = seed::demo(t);
        let pay = db.payments.iter().rev().find(|p| p.receipt_no.is_some()).unwrap();
        std::fs::write(dir.join("receipt.pdf"), receipt(&db, &pay.id).unwrap()).unwrap();
        let lease = db.metrics(t, None).delinquent[0].0.clone();
        std::fs::write(dir.join("statement.pdf"), resident_statement(&db, &lease, t).unwrap()).unwrap();
        let p = crate::core::dates::add_months_period(&crate::core::dates::period_of(t), -1);
        let st = db.owner_statement(&db.owners[0].id, &p);
        std::fs::write(dir.join("owner.pdf"), owner_statement(&db, &st).unwrap()).unwrap();
        std::fs::write(dir.join("moveout.pdf"), move_out_statement(&db, &db.move_outs[0].id).unwrap()).unwrap();
        let acct = &db.bank_accounts[0].id;
        let items = db.bank_register(acct);
        std::fs::write(dir.join("recon.pdf"), reconciliation_report(&db, &db.reconciliations[0].id, &items).unwrap()).unwrap();
    }
}
