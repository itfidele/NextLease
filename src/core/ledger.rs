//! Business rules: rent posting, balances, deposits, owner accounting,
//! bank reconciliation and move-out settlement.
use super::dates::*;
use super::model::*;
use super::money::Money;
use chrono::{Datelike, NaiveDate};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeaseStatus {
    Active,
    Future,
    Ended,
}

impl LeaseStatus {
    pub fn label(self) -> &'static str {
        match self {
            LeaseStatus::Active => "Active",
            LeaseStatus::Future => "Upcoming",
            LeaseStatus::Ended => "Past",
        }
    }
}

/// Optional property filter applied across lists and totals.
pub type Scope<'a> = Option<&'a str>;

#[derive(Clone, Debug)]
pub struct LedgerRow {
    pub id: Id,
    pub is_payment: bool,
    pub date: NaiveDate,
    pub description: String,
    pub charge: Option<Money>,
    pub payment: Option<Money>,
    pub balance: Money,
}

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    pub units: usize,
    pub occupied: usize,
    pub billed: Money,
    pub collected: Money,
    pub outstanding: Money,
    pub delinquent: Vec<(Id, Money)>,
    pub open_work_orders: Vec<Id>,
    pub urgent_work_orders: usize,
    pub expiring: Vec<Id>,
    pub potential: Money,
    pub leased_rent: Money,
    pub vacancy_loss: Money,
    pub make_ready: usize,
    pub deposits_held: Money,
    pub collections_trend: Vec<(String, Money, Money)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementCategory {
    Income,
    Expense,
    Fee,
    Contribution,
    Payout,
    Adjustment,
}

#[derive(Clone, Debug)]
pub struct StatementLine {
    pub date: NaiveDate,
    pub property: String,
    pub description: String,
    pub category: StatementCategory,
    pub amount: Money,
}

#[derive(Clone, Debug)]
pub struct OwnerStatement {
    pub owner_id: Id,
    pub period: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub opening: Money,
    pub lines: Vec<StatementLine>,
    pub income: Money,
    pub expenses: Money,
    pub fees: Money,
    pub contributions: Money,
    pub payouts: Money,
    pub adjustments: Money,
    pub closing: Money,
    pub reserve: Money,
    pub deposits_held: Money,
    pub available: Money,
    pub fee_rate_bps: u32,
    pub fee_due: Money,
    pub income_by_property: Vec<(String, Money)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BankItemKind {
    Receipt,
    BillPayment,
    OwnerEntry,
}

#[derive(Clone, Debug)]
pub struct BankItem {
    pub kind: BankItemKind,
    pub id: Id,
    pub date: NaiveDate,
    pub description: String,
    pub detail: String,
    pub amount: Money,
    pub cleared: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settlement {
    pub deposit_held: Money,
    pub balance_before: Money,
    pub deductions: Money,
    pub balance_with_deductions: Money,
    pub applied: Money,
    pub refund: Money,
    pub still_owed: Money,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillStatus {
    Open,
    Partial,
    Paid,
    Overdue,
}

impl BillStatus {
    pub fn label(self) -> &'static str {
        match self {
            BillStatus::Open => "Unpaid",
            BillStatus::Partial => "Part paid",
            BillStatus::Paid => "Paid",
            BillStatus::Overdue => "Overdue",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Resident,
    Unit,
    Property,
    Vendor,
    Owner,
    WorkOrder,
}

impl HitKind {
    pub fn label(self) -> &'static str {
        match self {
            HitKind::Resident => "Resident",
            HitKind::Unit => "Unit",
            HitKind::Property => "Property",
            HitKind::Vendor => "Vendor",
            HitKind::Owner => "Owner",
            HitKind::WorkOrder => "Work order",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub kind: HitKind,
    pub id: Id,
    pub title: String,
    pub subtitle: String,
}

impl Db {
    // ---------- lookups ----------
    pub fn property(&self, id: &str) -> Option<&Property> {
        self.properties.iter().find(|x| x.id == id)
    }
    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|x| x.id == id)
    }
    pub fn tenant(&self, id: &str) -> Option<&Tenant> {
        self.tenants.iter().find(|x| x.id == id)
    }
    pub fn lease(&self, id: &str) -> Option<&Lease> {
        self.leases.iter().find(|x| x.id == id)
    }
    pub fn vendor(&self, id: &str) -> Option<&Vendor> {
        self.vendors.iter().find(|x| x.id == id)
    }
    pub fn owner(&self, id: &str) -> Option<&Owner> {
        self.owners.iter().find(|x| x.id == id)
    }
    pub fn bill(&self, id: &str) -> Option<&Bill> {
        self.bills.iter().find(|x| x.id == id)
    }
    pub fn work_order(&self, id: &str) -> Option<&WorkOrder> {
        self.work_orders.iter().find(|x| x.id == id)
    }
    pub fn bank_account(&self, id: &str) -> Option<&BankAccount> {
        self.bank_accounts.iter().find(|x| x.id == id)
    }
    pub fn move_out(&self, id: &str) -> Option<&MoveOut> {
        self.move_outs.iter().find(|x| x.id == id)
    }
    pub fn move_out_for_lease(&self, lease_id: &str) -> Option<&MoveOut> {
        self.move_outs.iter().find(|m| m.lease_id == lease_id)
    }
    pub fn inspection(&self, id: &str) -> Option<&Inspection> {
        self.inspections.iter().find(|x| x.id == id)
    }

    pub fn default_bank_id(&self) -> Option<Id> {
        self.bank_accounts.first().map(|b| b.id.clone())
    }

    pub fn property_name(&self, id: &str) -> String {
        self.property(id).map(|p| p.name.clone()).unwrap_or_else(|| "—".into())
    }

    pub fn tenant_name(&self, id: &str) -> String {
        self.tenant(id).map(|t| t.name.clone()).unwrap_or_else(|| "—".into())
    }

    pub fn vendor_name(&self, id: Option<&str>) -> String {
        id.and_then(|id| self.vendor(id)).map(|v| v.name.clone()).unwrap_or_else(|| "—".into())
    }

    /// `Maple Court · 101`
    pub fn unit_label(&self, unit_id: &str) -> String {
        match self.unit(unit_id) {
            Some(u) => format!("{} · {}", self.property(&u.property_id).map(|p| p.name.as_str()).unwrap_or("?"), u.label),
            None => "—".into(),
        }
    }

    pub fn lease_label(&self, lease: &Lease) -> String {
        format!("{} — {}", self.tenant_name(&lease.tenant_id), self.unit_label(&lease.unit_id))
    }

    pub fn lease_property_id(&self, lease: &Lease) -> Option<&str> {
        self.unit(&lease.unit_id).map(|u| u.property_id.as_str())
    }

    pub fn unit_in_scope(&self, unit_id: &str, scope: Scope) -> bool {
        match scope {
            None => true,
            Some(p) => self.unit(unit_id).is_some_and(|u| u.property_id == p),
        }
    }

    pub fn lease_in_scope(&self, lease: &Lease, scope: Scope) -> bool {
        self.unit_in_scope(&lease.unit_id, scope)
    }

    // ---------- leases ----------
    pub fn lease_status(lease: &Lease, today: NaiveDate) -> LeaseStatus {
        if lease.start > today {
            LeaseStatus::Future
        } else if lease.end.is_some_and(|e| e < today) {
            LeaseStatus::Ended
        } else {
            LeaseStatus::Active
        }
    }

    pub fn active_lease_for_unit(&self, unit_id: &str, today: NaiveDate) -> Option<&Lease> {
        self.leases
            .iter()
            .find(|l| l.unit_id == unit_id && Db::lease_status(l, today) == LeaseStatus::Active)
    }

    pub fn leases_for_tenant(&self, tenant_id: &str) -> Vec<&Lease> {
        let mut v: Vec<&Lease> = self.leases.iter().filter(|l| l.tenant_id == tenant_id).collect();
        v.sort_by(|a, b| b.start.cmp(&a.start));
        v
    }

    pub fn leases_for_unit(&self, unit_id: &str) -> Vec<&Lease> {
        let mut v: Vec<&Lease> = self.leases.iter().filter(|l| l.unit_id == unit_id).collect();
        v.sort_by(|a, b| b.start.cmp(&a.start));
        v
    }

    /// Another lease on the same unit whose term overlaps.
    pub fn lease_conflict(
        &self,
        unit_id: &str,
        start: NaiveDate,
        end: Option<NaiveDate>,
        exclude: Option<&str>,
    ) -> Option<&Lease> {
        self.leases.iter().find(|l| {
            l.unit_id == unit_id
                && Some(l.id.as_str()) != exclude
                && l.end.is_none_or(|e| e >= start)
                && end.is_none_or(|e| l.start <= e)
        })
    }

    pub fn lease_balance(&self, lease_id: &str) -> Money {
        let charged: Money = self.charges.iter().filter(|c| c.lease_id == lease_id).map(|c| c.amount).sum();
        let paid: Money = self.payments.iter().filter(|p| p.lease_id == lease_id).map(|p| p.amount).sum();
        charged - paid
    }

    pub fn tenant_balance(&self, tenant_id: &str) -> Money {
        self.leases.iter().filter(|l| l.tenant_id == tenant_id).map(|l| self.lease_balance(&l.id)).sum()
    }

    /// Security deposit money on hand for a lease.
    pub fn deposit_held(&self, lease_id: &str) -> Money {
        let received: Money = self
            .payments
            .iter()
            .filter(|p| p.lease_id == lease_id && p.applies_to == AppliesTo::Deposit)
            .map(|p| p.amount)
            .sum();
        let applied: Money = self
            .charges
            .iter()
            .filter(|c| c.lease_id == lease_id && c.kind == ChargeKind::DepositApplied)
            .map(|c| c.amount.abs())
            .sum();
        received - applied
    }

    pub fn statement(&self, lease_id: &str) -> Vec<LedgerRow> {
        struct Tx<'a> {
            id: &'a str,
            is_payment: bool,
            date: NaiveDate,
            description: String,
            amount: Money,
        }
        let mut txs: Vec<Tx> = self
            .charges
            .iter()
            .filter(|c| c.lease_id == lease_id)
            .map(|c| Tx {
                id: &c.id,
                is_payment: false,
                date: c.date,
                description: if c.memo.is_empty() { c.kind.label().to_string() } else { c.memo.clone() },
                amount: c.amount,
            })
            .chain(self.payments.iter().filter(|p| p.lease_id == lease_id).map(|p| Tx {
                id: &p.id,
                is_payment: true,
                date: p.date,
                description: payment_description(p),
                amount: p.amount,
            }))
            .collect();
        txs.sort_by(|a, b| a.date.cmp(&b.date).then(a.is_payment.cmp(&b.is_payment)));
        let mut run = Money::ZERO;
        txs.into_iter()
            .map(|t| {
                if t.is_payment {
                    run -= t.amount;
                } else {
                    run += t.amount;
                }
                LedgerRow {
                    id: t.id.to_string(),
                    is_payment: t.is_payment,
                    date: t.date,
                    description: t.description,
                    charge: (!t.is_payment).then_some(t.amount),
                    payment: t.is_payment.then_some(t.amount),
                    balance: run,
                }
            })
            .collect()
    }

    /// Post monthly rent from each lease's billing start through this month
    /// (or the lease end). The first month is prorated by day.
    pub fn post_rent(&mut self, today: NaiveDate) -> usize {
        let cur = period_of(today);
        let rent_day = self.settings.rent_day.clamp(1, 28);
        let mut existing: HashSet<(Id, String)> = self
            .charges
            .iter()
            .filter(|c| c.kind == ChargeKind::Rent)
            .map(|c| (c.lease_id.clone(), c.period.clone()))
            .collect();
        let mut new = Vec::new();
        for l in &self.leases {
            if !l.rent.is_positive() {
                continue;
            }
            let start_p = period_of(l.start);
            let from_p = match l.bill_from {
                Some(b) if period_of(b) > start_p => period_of(b),
                _ => start_p.clone(),
            };
            let last = match l.end {
                Some(e) if period_of(e) < cur => period_of(e),
                _ => cur.clone(),
            };
            let mut p = from_p;
            let mut guard = 0;
            while p <= last && guard < 600 {
                guard += 1;
                if !existing.contains(&(l.id.clone(), p.clone())) {
                    let mut amount = l.rent;
                    let (y, m) = split_period(&p);
                    let mut date = NaiveDate::from_ymd_opt(y, m, rent_day).unwrap_or(l.start);
                    let mut memo = format!("Rent — {}", fmt_period(&p));
                    let start_day = l.start.day();
                    if p == start_p && start_day > 1 {
                        let dim = days_in_month(y, m);
                        let days = (dim - start_day + 1) as i64;
                        amount = l.rent.ratio(days, dim as i64);
                        date = l.start;
                        memo = format!("Prorated rent — {} ({days}/{dim} days)", fmt_period(&p));
                    }
                    existing.insert((l.id.clone(), p.clone()));
                    new.push(Charge {
                        id: new_id(),
                        lease_id: l.id.clone(),
                        kind: ChargeKind::Rent,
                        period: p.clone(),
                        date,
                        amount,
                        memo,
                    });
                }
                p = add_months_period(&p, 1);
            }
        }
        let n = new.len();
        self.charges.extend(new);
        n
    }

    pub fn late_fee_cutoff(&self, today: NaiveDate) -> NaiveDate {
        let day = (self.settings.rent_day.max(1) + self.settings.grace_days).min(28);
        NaiveDate::from_ymd_opt(today.year(), today.month(), day).unwrap_or(today)
    }

    pub fn late_fee_candidates(&self, today: NaiveDate) -> Vec<Id> {
        let p = period_of(today);
        if today <= self.late_fee_cutoff(today) || !self.settings.late_fee.is_positive() {
            return vec![];
        }
        self.leases
            .iter()
            .filter(|l| {
                Db::lease_status(l, today) == LeaseStatus::Active
                    && self.lease_balance(&l.id).is_positive()
                    && !self.charges.iter().any(|c| c.lease_id == l.id && c.kind == ChargeKind::Late && c.period == p)
            })
            .map(|l| l.id.clone())
            .collect()
    }

    pub fn assess_late_fees(&mut self, today: NaiveDate) -> usize {
        let list = self.late_fee_candidates(today);
        let p = period_of(today);
        for lease_id in &list {
            self.charges.push(Charge {
                id: new_id(),
                lease_id: lease_id.clone(),
                kind: ChargeKind::Late,
                period: p.clone(),
                date: today,
                amount: self.settings.late_fee,
                memo: format!("Late fee — {}", fmt_period(&p)),
            });
        }
        list.len()
    }

    /// Creates the lease (and the tenant when `new_tenant` is given), posts the
    /// deposit charge and any rent due.
    #[allow(clippy::too_many_arguments)]
    pub fn create_lease(
        &mut self,
        unit_id: &str,
        tenant_id: Option<&str>,
        new_tenant: Option<Tenant>,
        start: NaiveDate,
        end: Option<NaiveDate>,
        rent: Money,
        deposit: Money,
        occupants: String,
        today: NaiveDate,
    ) -> Result<Id, String> {
        if let Some(e) = end {
            if e < start {
                return Err("Lease end must be after the start.".into());
            }
        }
        if !rent.is_positive() {
            return Err("Monthly rent must be greater than zero.".into());
        }
        if let Some(clash) = self.lease_conflict(unit_id, start, end, None) {
            return Err(format!(
                "That unit already has a lease ({}) overlapping those dates.",
                self.tenant_name(&clash.tenant_id)
            ));
        }
        let tenant_id = match (tenant_id, new_tenant) {
            (_, Some(mut t)) => {
                if t.name.trim().is_empty() {
                    return Err("Enter the new resident's name.".into());
                }
                t.id = new_id();
                let id = t.id.clone();
                self.tenants.push(t);
                id
            }
            (Some(id), None) => id.to_string(),
            (None, None) => return Err("Choose a resident.".into()),
        };
        let lease = Lease {
            id: new_id(),
            unit_id: unit_id.to_string(),
            tenant_id,
            occupants,
            start,
            end,
            rent,
            deposit,
            bill_from: None,
            moved_out: None,
        };
        let id = lease.id.clone();
        if deposit.is_positive() {
            self.charges.push(Charge {
                id: new_id(),
                lease_id: id.clone(),
                kind: ChargeKind::Deposit,
                period: period_of(start),
                date: start,
                amount: deposit,
                memo: "Security deposit".into(),
            });
        }
        self.leases.push(lease);
        if let Some(u) = self.units.iter_mut().find(|u| u.id == unit_id) {
            u.readiness = Readiness::Ready;
        }
        self.post_rent(today);
        Ok(id)
    }

    /// Records money received and assigns the next receipt number.
    #[allow(clippy::too_many_arguments)]
    pub fn record_payment(
        &mut self,
        lease_id: &str,
        date: NaiveDate,
        amount: Money,
        method: String,
        memo: String,
        applies_to: AppliesTo,
        bank_account_id: Option<Id>,
    ) -> Result<Id, String> {
        if !amount.is_positive() {
            return Err("Amount must be greater than zero.".into());
        }
        if self.lease(lease_id).is_none() {
            return Err("Choose a lease.".into());
        }
        self.receipt_seq += 1;
        let p = Payment {
            id: new_id(),
            lease_id: lease_id.to_string(),
            date,
            amount,
            method,
            memo,
            applies_to,
            cash: true,
            bank_account_id: bank_account_id.or_else(|| self.default_bank_id()),
            cleared: None,
            receipt_no: Some(self.receipt_seq),
        };
        let id = p.id.clone();
        self.payments.push(p);
        Ok(id)
    }

    // ---------- dashboard ----------
    pub fn metrics(&self, today: NaiveDate, scope: Scope) -> Metrics {
        let p = period_of(today);
        let units: Vec<&Unit> = self.units.iter().filter(|u| scope.is_none_or(|s| u.property_id == s)).collect();
        let leases: Vec<&Lease> = self.leases.iter().filter(|l| self.lease_in_scope(l, scope)).collect();
        let lease_ids: HashSet<&str> = leases.iter().map(|l| l.id.as_str()).collect();
        let mut m = Metrics { units: units.len(), ..Default::default() };
        for u in &units {
            match self.active_lease_for_unit(&u.id, today) {
                Some(_) => m.occupied += 1,
                None => {
                    m.vacancy_loss += u.market_rent;
                    if u.readiness == Readiness::MakeReady {
                        m.make_ready += 1;
                    }
                }
            }
            m.potential += u.market_rent;
        }
        let is_rent_billing = |c: &Charge| !matches!(c.kind, ChargeKind::Deposit | ChargeKind::DepositApplied | ChargeKind::Opening);
        m.billed = self
            .charges
            .iter()
            .filter(|c| lease_ids.contains(c.lease_id.as_str()) && period_of(c.date) == p && is_rent_billing(c))
            .map(|c| c.amount)
            .sum();
        m.collected = self.collected_in(&lease_ids, &p);
        for i in (0..6).rev() {
            let mp = add_months_period(&p, -i);
            let billed: Money = self
                .charges
                .iter()
                .filter(|c| lease_ids.contains(c.lease_id.as_str()) && period_of(c.date) == mp && is_rent_billing(c))
                .map(|c| c.amount)
                .sum();
            m.collections_trend.push((mp.clone(), billed, self.collected_in(&lease_ids, &mp)));
        }
        let mut delinquent: Vec<(Id, Money)> = leases
            .iter()
            .map(|l| (l.id.clone(), self.lease_balance(&l.id)))
            .filter(|(_, b)| b.is_positive())
            .collect();
        delinquent.sort_by(|a, b| b.1.cmp(&a.1));
        m.outstanding = delinquent.iter().map(|(_, b)| *b).sum();
        m.delinquent = delinquent;
        let mut open: Vec<&WorkOrder> = self
            .work_orders
            .iter()
            .filter(|w| w.status != WoStatus::Completed && self.unit_in_scope(&w.unit_id, scope))
            .collect();
        open.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.opened.cmp(&b.opened)));
        m.urgent_work_orders = open.iter().filter(|w| w.priority >= Priority::High).count();
        m.open_work_orders = open.iter().map(|w| w.id.clone()).collect();
        let mut expiring: Vec<&&Lease> = leases
            .iter()
            .filter(|l| {
                Db::lease_status(l, today) == LeaseStatus::Active
                    && l.end.is_some_and(|e| days_between(today, e) <= 60)
            })
            .collect();
        expiring.sort_by_key(|l| l.end);
        m.expiring = expiring.iter().map(|l| l.id.clone()).collect();
        m.leased_rent = leases
            .iter()
            .filter(|l| Db::lease_status(l, today) == LeaseStatus::Active)
            .map(|l| l.rent)
            .sum();
        m.deposits_held = leases.iter().map(|l| self.deposit_held(&l.id)).sum();
        m
    }

    fn collected_in(&self, lease_ids: &HashSet<&str>, period: &str) -> Money {
        self.payments
            .iter()
            .filter(|x| {
                lease_ids.contains(x.lease_id.as_str())
                    && period_of(x.date) == period
                    && x.applies_to == AppliesTo::Rent
                    && x.amount.is_positive()
            })
            .map(|x| x.amount)
            .sum()
    }

    // ---------- vendors & bills ----------
    pub fn bill_paid(&self, bill_id: &str) -> Money {
        self.bill_payments.iter().filter(|p| p.bill_id == bill_id).map(|p| p.amount).sum()
    }

    pub fn bill_status(&self, bill: &Bill, today: NaiveDate) -> BillStatus {
        let paid = self.bill_paid(&bill.id);
        if paid >= bill.amount {
            BillStatus::Paid
        } else if bill.due < today {
            BillStatus::Overdue
        } else if paid.is_positive() {
            BillStatus::Partial
        } else {
            BillStatus::Open
        }
    }

    pub fn vendor_paid_in_year(&self, vendor_id: &str, year: i32) -> Money {
        self.bill_payments
            .iter()
            .filter(|p| p.date.year() == year && self.bill(&p.bill_id).is_some_and(|b| b.vendor_id == vendor_id))
            .map(|p| p.amount)
            .sum()
    }

    pub fn vendor_open_bills(&self, vendor_id: &str) -> Money {
        self.bills
            .iter()
            .filter(|b| b.vendor_id == vendor_id)
            .map(|b| (b.amount - self.bill_paid(&b.id)).max(Money::ZERO))
            .sum()
    }

    pub fn pay_bill(
        &mut self,
        bill_id: &str,
        date: NaiveDate,
        amount: Money,
        method: String,
        reference: String,
        bank_account_id: Option<Id>,
    ) -> Result<Id, String> {
        let bill = self.bill(bill_id).ok_or("Bill not found.")?;
        let remaining = bill.amount - self.bill_paid(bill_id);
        if !amount.is_positive() {
            return Err("Amount must be greater than zero.".into());
        }
        if amount > remaining {
            return Err(format!("Only {} remains unpaid on this bill.", remaining.plain()));
        }
        let p = BillPayment {
            id: new_id(),
            bill_id: bill_id.to_string(),
            date,
            amount,
            method,
            reference,
            bank_account_id: bank_account_id.or_else(|| self.default_bank_id()),
            cleared: None,
        };
        let id = p.id.clone();
        self.bill_payments.push(p);
        Ok(id)
    }

    // ---------- owners ----------
    pub fn owner_property_ids(&self, owner_id: &str) -> HashSet<Id> {
        self.properties
            .iter()
            .filter(|p| p.owner_id.as_deref() == Some(owner_id))
            .map(|p| p.id.clone())
            .collect()
    }

    pub fn owner_fee_bps(&self, owner_id: &str) -> u32 {
        self.owner(owner_id).and_then(|o| o.mgmt_fee_bps).unwrap_or(self.settings.mgmt_fee_bps)
    }

    /// Every cash event that changes an owner's balance, oldest first.
    pub fn owner_events(&self, owner_id: &str) -> Vec<StatementLine> {
        let props = self.owner_property_ids(owner_id);
        let lease_prop: HashMap<&str, &str> = self
            .leases
            .iter()
            .filter_map(|l| self.lease_property_id(l).map(|p| (l.id.as_str(), p)))
            .filter(|(_, p)| props.contains(*p))
            .collect();
        let mut out = Vec::new();
        for p in &self.payments {
            if p.applies_to != AppliesTo::Rent {
                continue;
            }
            if let Some(prop) = lease_prop.get(p.lease_id.as_str()) {
                let lease = self.lease(&p.lease_id);
                let who = lease.map(|l| self.tenant_name(&l.tenant_id)).unwrap_or_default();
                let unit = lease.and_then(|l| self.unit(&l.unit_id)).map(|u| u.label.clone()).unwrap_or_default();
                let description = if p.amount.is_negative() {
                    format!("Refund to {who} (unit {unit})")
                } else {
                    format!("Rent & charges — {who} (unit {unit})")
                };
                out.push(StatementLine {
                    date: p.date,
                    property: self.property_name(prop),
                    description,
                    category: StatementCategory::Income,
                    amount: p.amount,
                });
            }
        }
        for c in &self.charges {
            if c.kind != ChargeKind::DepositApplied {
                continue;
            }
            if let Some(prop) = lease_prop.get(c.lease_id.as_str()) {
                let who = self.lease(&c.lease_id).map(|l| self.tenant_name(&l.tenant_id)).unwrap_or_default();
                out.push(StatementLine {
                    date: c.date,
                    property: self.property_name(prop),
                    description: format!("Security deposit applied — {who}"),
                    category: StatementCategory::Income,
                    amount: c.amount.abs(),
                });
            }
        }
        for bp in &self.bill_payments {
            let Some(bill) = self.bill(&bp.bill_id) else { continue };
            if !props.contains(&bill.property_id) {
                continue;
            }
            let mut description = self.vendor_name(Some(&bill.vendor_id));
            if !bill.memo.is_empty() {
                description.push_str(" — ");
                description.push_str(&bill.memo);
            }
            if !bill.invoice_no.is_empty() {
                description.push_str(&format!(" (inv. {})", bill.invoice_no));
            }
            out.push(StatementLine {
                date: bp.date,
                property: self.property_name(&bill.property_id),
                description,
                category: StatementCategory::Expense,
                amount: -bp.amount,
            });
        }
        for e in self.owner_entries.iter().filter(|e| e.owner_id == owner_id) {
            let (category, amount) = match e.kind {
                OwnerEntryKind::Contribution => (StatementCategory::Contribution, e.amount),
                OwnerEntryKind::Payout => (StatementCategory::Payout, -e.amount),
                OwnerEntryKind::ManagementFee => (StatementCategory::Fee, -e.amount),
                OwnerEntryKind::Adjustment => (StatementCategory::Adjustment, e.amount),
            };
            let mut description = e.kind.label().to_string();
            if !e.memo.is_empty() {
                description = format!("{description} — {}", e.memo);
            }
            out.push(StatementLine { date: e.date, property: String::new(), description, category, amount });
        }
        out.sort_by(|a, b| a.date.cmp(&b.date));
        out
    }

    pub fn owner_balance(&self, owner_id: &str, as_of: NaiveDate) -> Money {
        self.owner_events(owner_id).iter().filter(|e| e.date <= as_of).map(|e| e.amount).sum()
    }

    pub fn owner_deposits_held(&self, owner_id: &str) -> Money {
        let props = self.owner_property_ids(owner_id);
        self.leases
            .iter()
            .filter(|l| self.lease_property_id(l).is_some_and(|p| props.contains(p)))
            .map(|l| self.deposit_held(&l.id))
            .sum()
    }

    pub fn owner_statement(&self, owner_id: &str, period: &str) -> OwnerStatement {
        let from = period_start(period);
        let to = period_end(period);
        let events = self.owner_events(owner_id);
        let opening: Money = events.iter().filter(|e| e.date < from).map(|e| e.amount).sum();
        let lines: Vec<StatementLine> = events.into_iter().filter(|e| e.date >= from && e.date <= to).collect();
        let total = |cat: StatementCategory| -> Money { lines.iter().filter(|l| l.category == cat).map(|l| l.amount).sum() };
        let income = total(StatementCategory::Income);
        let expenses = total(StatementCategory::Expense);
        let fees = total(StatementCategory::Fee);
        let contributions = total(StatementCategory::Contribution);
        let payouts = total(StatementCategory::Payout);
        let adjustments = total(StatementCategory::Adjustment);
        let closing = opening + lines.iter().map(|l| l.amount).sum::<Money>();
        let owner = self.owner(owner_id);
        let reserve = owner.map(|o| o.reserve).unwrap_or_default();
        let fee_rate_bps = self.owner_fee_bps(owner_id);
        let fee_posted: Money = self
            .owner_entries
            .iter()
            .filter(|e| e.owner_id == owner_id && e.kind == OwnerEntryKind::ManagementFee && e.period.as_deref() == Some(period))
            .map(|e| e.amount)
            .sum();
        let fee_due = (income.max(Money::ZERO).bps(fee_rate_bps) - fee_posted).max(Money::ZERO);
        let mut by_prop: Vec<(String, Money)> = Vec::new();
        for l in lines.iter().filter(|l| l.category == StatementCategory::Income) {
            match by_prop.iter_mut().find(|(p, _)| *p == l.property) {
                Some((_, m)) => *m += l.amount,
                None => by_prop.push((l.property.clone(), l.amount)),
            }
        }
        OwnerStatement {
            owner_id: owner_id.to_string(),
            period: period.to_string(),
            from,
            to,
            opening,
            income,
            expenses,
            fees,
            contributions,
            payouts,
            adjustments,
            closing,
            reserve,
            deposits_held: self.owner_deposits_held(owner_id),
            available: (closing - reserve).max(Money::ZERO),
            fee_rate_bps,
            fee_due,
            income_by_property: by_prop,
            lines,
        }
    }

    // ---------- banking ----------
    fn in_account(&self, account_id: &str, assigned: &Option<Id>) -> bool {
        match assigned {
            Some(a) => a == account_id,
            None => self.default_bank_id().as_deref() == Some(account_id),
        }
    }

    /// Every deposit and withdrawal for a bank account, oldest first.
    pub fn bank_register(&self, account_id: &str) -> Vec<BankItem> {
        let mut out = Vec::new();
        for p in self.payments.iter().filter(|p| p.cash && self.in_account(account_id, &p.bank_account_id)) {
            let lease = self.lease(&p.lease_id);
            let who = lease.map(|l| self.tenant_name(&l.tenant_id)).unwrap_or_default();
            let unit = lease.map(|l| self.unit_label(&l.unit_id)).unwrap_or_default();
            let description = match (p.amount.is_negative(), p.applies_to) {
                (true, _) => format!("Refund — {who}"),
                (false, AppliesTo::Deposit) => format!("Deposit received — {who}"),
                (false, AppliesTo::Rent) => format!("Rent received — {who}"),
            };
            out.push(BankItem {
                kind: BankItemKind::Receipt,
                id: p.id.clone(),
                date: p.date,
                description,
                detail: [unit, p.method.clone(), p.memo.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                amount: p.amount,
                cleared: p.cleared.clone(),
            });
        }
        for bp in self.bill_payments.iter().filter(|b| self.in_account(account_id, &b.bank_account_id)) {
            let bill = self.bill(&bp.bill_id);
            out.push(BankItem {
                kind: BankItemKind::BillPayment,
                id: bp.id.clone(),
                date: bp.date,
                description: format!("Paid {}", self.vendor_name(bill.map(|b| b.vendor_id.as_str()))),
                detail: [
                    bill.map(|b| self.property_name(&b.property_id)).unwrap_or_default(),
                    bp.method.clone(),
                    bp.reference.clone(),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
                amount: -bp.amount,
                cleared: bp.cleared.clone(),
            });
        }
        for e in self.owner_entries.iter().filter(|e| self.in_account(account_id, &e.bank_account_id)) {
            let amount = match e.kind {
                OwnerEntryKind::Contribution => e.amount,
                OwnerEntryKind::Payout | OwnerEntryKind::ManagementFee => -e.amount,
                OwnerEntryKind::Adjustment => continue,
            };
            let owner = self.owner(&e.owner_id).map(|o| o.name.clone()).unwrap_or_default();
            out.push(BankItem {
                kind: BankItemKind::OwnerEntry,
                id: e.id.clone(),
                date: e.date,
                description: format!("{} — {owner}", e.kind.label()),
                detail: [e.method.clone(), e.memo.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                amount,
                cleared: e.cleared.clone(),
            });
        }
        out.sort_by(|a, b| a.date.cmp(&b.date));
        out
    }

    pub fn bank_balance(&self, account_id: &str) -> Money {
        let opening = self.bank_account(account_id).map(|a| a.opening_balance).unwrap_or_default();
        opening + self.bank_register(account_id).iter().map(|i| i.amount).sum::<Money>()
    }

    pub fn bank_cleared_balance(&self, account_id: &str) -> Money {
        let opening = self.bank_account(account_id).map(|a| a.opening_balance).unwrap_or_default();
        opening + self.bank_register(account_id).iter().filter(|i| i.cleared.is_some()).map(|i| i.amount).sum::<Money>()
    }

    pub fn last_reconciliation(&self, account_id: &str) -> Option<&Reconciliation> {
        self.reconciliations
            .iter()
            .filter(|r| r.bank_account_id == account_id)
            .max_by_key(|r| (r.statement_date, r.completed_on))
    }

    /// Marks the selected register items cleared. Fails unless the cleared
    /// balance equals the bank statement.
    pub fn reconcile(
        &mut self,
        account_id: &str,
        statement_date: NaiveDate,
        statement_balance: Money,
        selected: &HashSet<(BankItemKind, Id)>,
        today: NaiveDate,
    ) -> Result<Id, String> {
        let register = self.bank_register(account_id);
        let picked: Vec<&BankItem> = register
            .iter()
            .filter(|i| i.cleared.is_none() && selected.contains(&(i.kind, i.id.clone())))
            .collect();
        if picked.iter().any(|i| i.date > statement_date) {
            return Err("Items dated after the statement date cannot be cleared.".into());
        }
        let cleared = self.bank_cleared_balance(account_id) + picked.iter().map(|i| i.amount).sum::<Money>();
        if cleared != statement_balance {
            return Err(format!(
                "Cleared balance {} does not match the statement {}.",
                cleared.plain(),
                statement_balance.plain()
            ));
        }
        let rec = Reconciliation {
            id: new_id(),
            bank_account_id: account_id.to_string(),
            statement_date,
            statement_balance,
            completed_on: today,
            cleared_count: picked.len() as u32,
        };
        let rid = rec.id.clone();
        let keys: HashSet<(BankItemKind, Id)> = picked.iter().map(|i| (i.kind, i.id.clone())).collect();
        for p in self.payments.iter_mut() {
            if keys.contains(&(BankItemKind::Receipt, p.id.clone())) {
                p.cleared = Some(rid.clone());
            }
        }
        for p in self.bill_payments.iter_mut() {
            if keys.contains(&(BankItemKind::BillPayment, p.id.clone())) {
                p.cleared = Some(rid.clone());
            }
        }
        for e in self.owner_entries.iter_mut() {
            if keys.contains(&(BankItemKind::OwnerEntry, e.id.clone())) {
                e.cleared = Some(rid.clone());
            }
        }
        self.reconciliations.push(rec);
        Ok(rid)
    }

    /// Reopens a reconciliation so its items can be cleared again.
    pub fn undo_reconciliation(&mut self, rec_id: &str) {
        let clear = |c: &mut Option<Id>| {
            if c.as_deref() == Some(rec_id) {
                *c = None;
            }
        };
        self.payments.iter_mut().for_each(|p| clear(&mut p.cleared));
        self.bill_payments.iter_mut().for_each(|p| clear(&mut p.cleared));
        self.owner_entries.iter_mut().for_each(|p| clear(&mut p.cleared));
        self.reconciliations.retain(|r| r.id != rec_id);
    }

    // ---------- move-out ----------
    pub fn settlement_preview(&self, lease_id: &str, deductions: &[Deduction], already_settled: bool) -> Settlement {
        let held = self.deposit_held(lease_id);
        let balance_before = self.lease_balance(lease_id);
        let deductions: Money = if already_settled { Money::ZERO } else { deductions.iter().map(|d| d.amount).sum() };
        let with = balance_before + deductions;
        let applied = held.max(Money::ZERO);
        let after = with - applied;
        Settlement {
            deposit_held: held,
            balance_before,
            deductions,
            balance_with_deductions: with,
            applied,
            refund: if after.is_negative() { -after } else { Money::ZERO },
            still_owed: after.max(Money::ZERO),
        }
    }

    /// Posts deductions, applies the deposit and issues the refund.
    pub fn settle_move_out(&mut self, move_out_id: &str, today: NaiveDate, method: String) -> Result<Settlement, String> {
        let mo = self.move_out(move_out_id).cloned().ok_or("Move-out not found.")?;
        if mo.status == MoveOutStatus::Settled {
            return Err("This move-out is already settled.".into());
        }
        let s = self.settlement_preview(&mo.lease_id, &mo.deductions, false);
        let period = period_of(today);
        for d in mo.deductions.iter().filter(|d| !d.amount.is_zero()) {
            self.charges.push(Charge {
                id: new_id(),
                lease_id: mo.lease_id.clone(),
                kind: ChargeKind::from_key(&d.kind),
                period: period.clone(),
                date: today,
                amount: d.amount,
                memo: format!("Move-out: {}", d.description),
            });
        }
        if s.applied.is_positive() {
            self.charges.push(Charge {
                id: new_id(),
                lease_id: mo.lease_id.clone(),
                kind: ChargeKind::DepositApplied,
                period: period.clone(),
                date: today,
                amount: -s.applied,
                memo: "Security deposit applied at move-out".into(),
            });
        }
        let mut refund_id = None;
        if s.refund.is_positive() {
            let p = Payment {
                id: new_id(),
                lease_id: mo.lease_id.clone(),
                date: today,
                amount: -s.refund,
                method,
                memo: "Security deposit refund".into(),
                applies_to: AppliesTo::Rent,
                cash: true,
                bank_account_id: self.default_bank_id(),
                cleared: None,
                receipt_no: None,
            };
            refund_id = Some(p.id.clone());
            self.payments.push(p);
        }
        if let Some(m) = self.move_outs.iter_mut().find(|m| m.id == move_out_id) {
            m.status = MoveOutStatus::Settled;
            m.settled_on = Some(today);
            m.deposit_held = s.deposit_held;
            m.deposit_applied = s.applied;
            m.refund = s.refund;
            m.balance_due = s.still_owed;
            m.refund_payment_id = refund_id;
        }
        Ok(s)
    }

    /// Starts (or updates) the move-out: ends the lease and flags the unit for make-ready.
    pub fn begin_move_out(&mut self, lease_id: &str, date: NaiveDate, notice: Option<NaiveDate>, forwarding: String) -> Result<Id, String> {
        let lease = self.lease(lease_id).cloned().ok_or("Lease not found.")?;
        if date < lease.start {
            return Err("Move-out cannot be before the lease start.".into());
        }
        if let Some(l) = self.leases.iter_mut().find(|l| l.id == lease_id) {
            l.end = Some(date);
            l.moved_out = Some(date);
        }
        if let Some(u) = self.units.iter_mut().find(|u| u.id == lease.unit_id) {
            u.readiness = Readiness::MakeReady;
        }
        if !forwarding.trim().is_empty() {
            if let Some(t) = self.tenants.iter_mut().find(|t| t.id == lease.tenant_id) {
                t.forwarding_address = forwarding.clone();
            }
        }
        if let Some(m) = self.move_outs.iter_mut().find(|m| m.lease_id == lease_id) {
            m.date = date;
            m.notice_date = notice;
            m.forwarding_address = forwarding;
            return Ok(m.id.clone());
        }
        let m = MoveOut {
            id: new_id(),
            lease_id: lease_id.to_string(),
            date,
            notice_date: notice,
            forwarding_address: forwarding,
            inspection_id: None,
            deductions: vec![],
            status: MoveOutStatus::InProgress,
            settled_on: None,
            deposit_held: Money::ZERO,
            deposit_applied: Money::ZERO,
            refund: Money::ZERO,
            balance_due: Money::ZERO,
            refund_payment_id: None,
        };
        let id = m.id.clone();
        self.move_outs.push(m);
        Ok(id)
    }

    pub fn open_turnover_work(&self, unit_id: &str) -> usize {
        self.work_orders
            .iter()
            .filter(|w| w.unit_id == unit_id && w.turnover && w.status != WoStatus::Completed)
            .count()
    }

    // ---------- deletes with integrity rules ----------
    pub fn delete_property(&mut self, id: &str) -> Result<(), String> {
        if self.units.iter().any(|u| u.property_id == id) {
            return Err("Delete its units first.".into());
        }
        if self.bills.iter().any(|b| b.property_id == id) {
            return Err("This property has vendor bills, so it can't be deleted.".into());
        }
        self.properties.retain(|p| p.id != id);
        Ok(())
    }

    pub fn delete_unit(&mut self, id: &str) -> Result<(), String> {
        if self.leases.iter().any(|l| l.unit_id == id) {
            return Err("This unit has lease history, so it can't be deleted.".into());
        }
        self.units.retain(|u| u.id != id);
        self.work_orders.retain(|w| w.unit_id != id);
        self.inspections.retain(|i| i.unit_id != id);
        Ok(())
    }

    pub fn delete_lease(&mut self, id: &str) {
        self.leases.retain(|l| l.id != id);
        self.charges.retain(|c| c.lease_id != id);
        self.payments.retain(|p| p.lease_id != id);
        self.move_outs.retain(|m| m.lease_id != id);
    }

    pub fn delete_vendor(&mut self, id: &str) -> Result<(), String> {
        if self.bills.iter().any(|b| b.vendor_id == id) {
            return Err("This vendor has bills on record, so it can't be deleted.".into());
        }
        self.vendors.retain(|v| v.id != id);
        for w in self.work_orders.iter_mut() {
            if w.vendor_id.as_deref() == Some(id) {
                w.vendor_id = None;
            }
        }
        Ok(())
    }

    pub fn delete_owner(&mut self, id: &str) -> Result<(), String> {
        if self.owner_entries.iter().any(|e| e.owner_id == id) {
            return Err("This owner has payouts or fees on record, so it can't be deleted.".into());
        }
        self.owners.retain(|o| o.id != id);
        for p in self.properties.iter_mut() {
            if p.owner_id.as_deref() == Some(id) {
                p.owner_id = None;
            }
        }
        Ok(())
    }

    pub fn delete_bill(&mut self, id: &str) -> Result<(), String> {
        if self.bill_payments.iter().any(|p| p.bill_id == id && p.cleared.is_some()) {
            return Err("A payment on this bill is reconciled, so it can't be deleted.".into());
        }
        self.bills.retain(|b| b.id != id);
        self.bill_payments.retain(|p| p.bill_id != id);
        Ok(())
    }

    // ---------- search ----------
    pub fn search(&self, query: &str, today: NaiveDate, limit: usize) -> Vec<SearchHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let has = |s: &str| s.to_lowercase().contains(&q);
        let mut hits = Vec::new();
        for t in &self.tenants {
            if has(&t.name) || has(&t.email) || has(&t.phone) {
                let lease = self.leases_for_tenant(&t.id).into_iter().next();
                let subtitle = match lease {
                    Some(l) => format!("{} · {}", self.unit_label(&l.unit_id), Db::lease_status(l, today).label()),
                    None => t.email.clone(),
                };
                hits.push(SearchHit { kind: HitKind::Resident, id: t.id.clone(), title: t.name.clone(), subtitle });
            }
        }
        for u in &self.units {
            let label = self.unit_label(&u.id);
            if has(&label) || has(&format!("unit {}", u.label)) {
                let subtitle = match self.active_lease_for_unit(&u.id, today) {
                    Some(l) => format!("Leased to {}", self.tenant_name(&l.tenant_id)),
                    None => format!("Vacant · {}", u.readiness.label()),
                };
                hits.push(SearchHit { kind: HitKind::Unit, id: u.id.clone(), title: label, subtitle });
            }
        }
        for p in &self.properties {
            if has(&p.name) || has(&p.address) {
                hits.push(SearchHit { kind: HitKind::Property, id: p.id.clone(), title: p.name.clone(), subtitle: p.address.clone() });
            }
        }
        for o in &self.owners {
            if has(&o.name) || has(&o.email) {
                hits.push(SearchHit { kind: HitKind::Owner, id: o.id.clone(), title: o.name.clone(), subtitle: "Owner".into() });
            }
        }
        for v in &self.vendors {
            if has(&v.name) || has(&v.trade) || has(&v.phone) {
                hits.push(SearchHit { kind: HitKind::Vendor, id: v.id.clone(), title: v.name.clone(), subtitle: v.trade.clone() });
            }
        }
        for w in &self.work_orders {
            if has(&w.title) {
                hits.push(SearchHit {
                    kind: HitKind::WorkOrder,
                    id: w.id.clone(),
                    title: w.title.clone(),
                    subtitle: format!("{} · {}", self.unit_label(&w.unit_id), w.status.label()),
                });
            }
        }
        // Names that start with the query rank first.
        hits.sort_by_key(|h| !h.title.to_lowercase().starts_with(&q));
        hits.truncate(limit);
        hits
    }
}

pub fn payment_description(p: &Payment) -> String {
    let mut s = if p.amount.is_negative() {
        "Refund".to_string()
    } else if p.applies_to == AppliesTo::Deposit {
        "Deposit payment".to_string()
    } else {
        "Payment".to_string()
    };
    if !p.method.is_empty() {
        s.push_str(" · ");
        s.push_str(&p.method);
    }
    if !p.memo.is_empty() {
        s.push_str(" — ");
        s.push_str(&p.memo);
    }
    if let Some(n) = p.receipt_no {
        s.push_str(&format!(" (receipt #{n})"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn base() -> (Db, Id) {
        let mut db = Db::default();
        let owner = Owner { id: "o1".into(), name: "Rivera Holdings".into(), reserve: Money(50000), ..Default::default() };
        db.owners.push(owner);
        db.properties.push(Property { id: "p1".into(), name: "Maple".into(), owner_id: Some("o1".into()), ..Default::default() });
        db.units.push(Unit { id: "u1".into(), property_id: "p1".into(), label: "101".into(), market_rent: Money(100000), ..Default::default() });
        db.bank_accounts.push(BankAccount {
            id: "b1".into(),
            name: "Operating".into(),
            institution: String::new(),
            last4: String::new(),
            opening_balance: Money(1_000_00),
            opening_date: d("2026-01-01"),
        });
        let lid = db
            .create_lease(
                "u1",
                None,
                Some(Tenant { name: "Ana".into(), ..Default::default() }),
                d("2026-03-15"),
                Some(d("2027-03-14")),
                Money(93000),
                Money(93000),
                String::new(),
                d("2026-05-10"),
            )
            .unwrap();
        (db, lid)
    }

    #[test]
    fn rent_posts_with_first_month_prorated() {
        let (db, lid) = base();
        let rent: Vec<&Charge> = db.charges.iter().filter(|c| c.lease_id == lid && c.kind == ChargeKind::Rent).collect();
        assert_eq!(rent.len(), 3); // Mar (prorated), Apr, May
        let march = rent.iter().find(|c| c.period == "2026-03").unwrap();
        assert_eq!(march.amount, Money(93000).ratio(17, 31));
        assert_eq!(march.date, d("2026-03-15"));
        assert!(rent.iter().any(|c| c.period == "2026-05" && c.amount == Money(93000) && c.date == d("2026-05-01")));
        let mut db2 = db.clone();
        assert_eq!(db2.post_rent(d("2026-05-20")), 0, "posting is idempotent");
    }

    #[test]
    fn overlapping_leases_are_blocked() {
        let (mut db, _) = base();
        let err = db
            .create_lease("u1", None, Some(Tenant { name: "Bo".into(), ..Default::default() }), d("2026-06-01"), None, Money(1), Money::ZERO, String::new(), d("2026-05-10"))
            .unwrap_err();
        assert!(err.contains("overlapping"));
        assert!(db.lease_conflict("u1", d("2027-03-15"), None, None).is_none());
    }

    #[test]
    fn late_fees_only_after_grace_and_once_per_month() {
        let (mut db, _) = base();
        assert!(db.late_fee_candidates(d("2026-05-06")).is_empty(), "within grace");
        assert_eq!(db.assess_late_fees(d("2026-05-07")), 1);
        assert_eq!(db.assess_late_fees(d("2026-05-08")), 0);
    }

    #[test]
    fn owner_statement_balances_and_fee() {
        let (mut db, lid) = base();
        db.record_payment(&lid, d("2026-05-02"), Money(93000), "ACH".into(), String::new(), AppliesTo::Rent, None).unwrap();
        db.record_payment(&lid, d("2026-03-15"), Money(93000), "Check".into(), String::new(), AppliesTo::Deposit, None).unwrap();
        db.vendors.push(Vendor { id: "v1".into(), name: "Plumb Co".into(), ..Default::default() });
        db.bills.push(Bill {
            id: "bill1".into(),
            vendor_id: "v1".into(),
            property_id: "p1".into(),
            unit_id: None,
            work_order_id: None,
            date: d("2026-05-03"),
            due: d("2026-05-20"),
            amount: Money(20000),
            memo: "Leak".into(),
            invoice_no: "77".into(),
        });
        db.pay_bill("bill1", d("2026-05-05"), Money(20000), "Check".into(), "1001".into(), None).unwrap();
        let st = db.owner_statement("o1", "2026-05");
        assert_eq!(st.opening, Money::ZERO);
        assert_eq!(st.income, Money(93000));
        assert_eq!(st.expenses, Money(-20000));
        assert_eq!(st.fee_due, Money(7440)); // 8% of 930.00
        assert_eq!(st.closing, Money(73000));
        assert_eq!(st.deposits_held, Money(93000));
        assert_eq!(st.available, Money(23000)); // after 500.00 reserve
        db.owner_entries.push(OwnerEntry {
            id: "fee".into(),
            owner_id: "o1".into(),
            kind: OwnerEntryKind::ManagementFee,
            date: d("2026-05-31"),
            amount: st.fee_due,
            memo: String::new(),
            period: Some("2026-05".into()),
            method: String::new(),
            bank_account_id: None,
            cleared: None,
        });
        let st = db.owner_statement("o1", "2026-05");
        assert_eq!(st.fee_due, Money::ZERO);
        assert_eq!(st.closing, Money(73000 - 7440));
        let june = db.owner_statement("o1", "2026-06");
        assert_eq!(june.opening, st.closing);
    }

    #[test]
    fn reconciliation_requires_exact_match() {
        let (mut db, lid) = base();
        db.record_payment(&lid, d("2026-05-02"), Money(93000), "ACH".into(), String::new(), AppliesTo::Rent, None).unwrap();
        db.record_payment(&lid, d("2026-05-28"), Money(1000), "ACH".into(), String::new(), AppliesTo::Rent, None).unwrap();
        let reg = db.bank_register("b1");
        assert_eq!(reg.len(), 2);
        let first: HashSet<(BankItemKind, Id)> = [(reg[0].kind, reg[0].id.clone())].into();
        assert!(db.reconcile("b1", d("2026-05-31"), Money(100), &first, d("2026-06-02")).is_err());
        let rid = db.reconcile("b1", d("2026-05-31"), Money(1_000_00 + 93000), &first, d("2026-06-02")).unwrap();
        assert_eq!(db.bank_cleared_balance("b1"), Money(193000));
        assert_eq!(db.bank_balance("b1"), Money(194000));
        db.undo_reconciliation(&rid);
        assert_eq!(db.bank_cleared_balance("b1"), Money(1_000_00));
    }

    #[test]
    fn move_out_applies_deposit_and_refunds_the_rest() {
        let (mut db, lid) = base();
        db.record_payment(&lid, d("2026-03-15"), Money(93000), "Check".into(), String::new(), AppliesTo::Deposit, None).unwrap();
        let owed = db.lease_balance(&lid);
        db.record_payment(&lid, d("2026-05-02"), owed - Money(20000), "ACH".into(), String::new(), AppliesTo::Rent, None).unwrap();
        assert_eq!(db.lease_balance(&lid), Money(20000));
        let mid = db.begin_move_out(&lid, d("2026-05-31"), None, "1 New St".into()).unwrap();
        assert_eq!(db.unit("u1").unwrap().readiness, Readiness::MakeReady);
        db.move_outs[0].deductions.push(Deduction { description: "Carpet cleaning".into(), amount: Money(15000), kind: "cleaning".into() });
        let s = db.settle_move_out(&mid, d("2026-06-05"), "Check".into()).unwrap();
        assert_eq!(s.applied, Money(93000));
        assert_eq!(s.refund, Money(93000 - 35000));
        assert_eq!(db.lease_balance(&lid), Money::ZERO);
        assert_eq!(db.deposit_held(&lid), Money::ZERO);
        // The owner keeps what the deposit covered: 200 rent + 150 cleaning.
        let june = db.owner_statement("o1", "2026-06");
        assert_eq!(june.income, Money(35000));
        assert!(db.settle_move_out(&mid, d("2026-06-05"), "Check".into()).is_err());
    }

    #[test]
    fn search_finds_residents_and_units() {
        let (db, _) = base();
        let hits = db.search("ana", d("2026-05-10"), 10);
        assert_eq!(hits[0].kind, HitKind::Resident);
        assert!(db.search("101", d("2026-05-10"), 10).iter().any(|h| h.kind == HitKind::Unit));
    }
}
