//! CSV reports (open in Excel) and rent-roll import for firms moving in from
//! spreadsheets or another system.
use super::dates::*;
use super::ledger::{LeaseStatus, OwnerStatement};
use super::model::*;
use super::money::Money;
use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

/// UTF-8 with a BOM so Excel reads accents and currency signs correctly.
pub fn to_csv(rows: &[Vec<String>]) -> Vec<u8> {
    let mut w = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    for r in rows {
        let _ = w.write_record(r);
    }
    let mut out = "\u{feff}".as_bytes().to_vec();
    out.extend(w.into_inner().unwrap_or_default());
    out
}

fn row<I: IntoIterator<Item = S>, S: Into<String>>(cells: I) -> Vec<String> {
    cells.into_iter().map(Into::into).collect()
}

fn num_opt(v: Option<f64>) -> String {
    v.map(|x| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }).unwrap_or_default()
}

pub fn rent_roll(db: &Db, today: NaiveDate) -> Vec<Vec<String>> {
    let mut out = vec![row([
        "Property", "Unit", "Beds", "Baths", "SqFt", "Market rent", "Tenant", "Phone", "Email", "Lease start", "Lease end", "Rent",
        "Deposit held", "Balance", "Status",
    ])];
    for u in &db.units {
        let l = db.active_lease_for_unit(&u.id, today);
        let t = l.and_then(|l| db.tenant(&l.tenant_id));
        out.push(vec![
            db.property_name(&u.property_id),
            u.label.clone(),
            num_opt(u.beds),
            num_opt(u.baths),
            u.sqft.map(|s| s.to_string()).unwrap_or_default(),
            u.market_rent.plain(),
            t.map(|t| t.name.clone()).unwrap_or_default(),
            t.map(|t| t.phone.clone()).unwrap_or_default(),
            t.map(|t| t.email.clone()).unwrap_or_default(),
            l.map(|l| iso(l.start)).unwrap_or_default(),
            l.map(|l| l.end.map(iso).unwrap_or_else(|| "MTM".into())).unwrap_or_default(),
            l.map(|l| l.rent.plain()).unwrap_or_default(),
            l.map(|l| db.deposit_held(&l.id).plain()).unwrap_or_default(),
            l.map(|l| db.lease_balance(&l.id).plain()).unwrap_or_default(),
            if l.is_some() { "Leased".into() } else { format!("Vacant ({})", u.readiness.label()) },
        ]);
    }
    out
}

pub fn delinquency(db: &Db, today: NaiveDate) -> Vec<Vec<String>> {
    let mut out = vec![row(["Tenant", "Phone", "Email", "Unit", "Lease status", "Balance"])];
    for (lid, bal) in db.metrics(today, None).delinquent {
        let Some(l) = db.lease(&lid) else { continue };
        let t = db.tenant(&l.tenant_id);
        out.push(vec![
            t.map(|t| t.name.clone()).unwrap_or_default(),
            t.map(|t| t.phone.clone()).unwrap_or_default(),
            t.map(|t| t.email.clone()).unwrap_or_default(),
            db.unit_label(&l.unit_id),
            Db::lease_status(l, today).label().to_string(),
            bal.plain(),
        ]);
    }
    out
}

pub fn expirations(db: &Db, today: NaiveDate) -> Vec<Vec<String>> {
    let mut out = vec![row(["Tenant", "Unit", "Lease end", "Days left", "Rent"])];
    let mut leases: Vec<&Lease> = db
        .leases
        .iter()
        .filter(|l| Db::lease_status(l, today) == LeaseStatus::Active && l.end.is_some_and(|e| days_between(today, e) <= 120))
        .collect();
    leases.sort_by_key(|l| l.end);
    for l in leases {
        let end = l.end.unwrap_or(today);
        out.push(vec![db.tenant_name(&l.tenant_id), db.unit_label(&l.unit_id), iso(end), days_between(today, end).to_string(), l.rent.plain()]);
    }
    out
}

pub fn work_orders(db: &Db) -> Vec<Vec<String>> {
    let mut out = vec![row(["Opened", "Closed", "Issue", "Unit", "Priority", "Status", "Vendor", "Cost", "Notes"])];
    for w in &db.work_orders {
        out.push(vec![
            iso(w.opened),
            w.closed.map(iso).unwrap_or_default(),
            w.title.clone(),
            db.unit_label(&w.unit_id),
            w.priority.label().into(),
            w.status.label().into(),
            db.vendor_name(w.vendor_id.as_deref()),
            w.cost.map(|c| c.plain()).unwrap_or_default(),
            w.notes.clone(),
        ]);
    }
    out
}

pub fn transactions(db: &Db) -> Vec<Vec<String>> {
    let mut rows: Vec<(NaiveDate, Vec<String>)> = Vec::new();
    let ctx = |lease_id: &str| -> (String, String, String) {
        let l = db.lease(lease_id);
        let u = l.and_then(|l| db.unit(&l.unit_id));
        (
            l.map(|l| db.tenant_name(&l.tenant_id)).unwrap_or_default(),
            u.map(|u| db.property_name(&u.property_id)).unwrap_or_default(),
            u.map(|u| u.label.clone()).unwrap_or_default(),
        )
    };
    for c in &db.charges {
        let (t, p, u) = ctx(&c.lease_id);
        rows.push((c.date, vec![iso(c.date), "Charge".into(), c.kind.label().into(), t, p, u, c.memo.clone(), c.amount.plain()]));
    }
    for x in &db.payments {
        let (t, p, u) = ctx(&x.lease_id);
        let kind = if x.amount.is_negative() { "Refund" } else { "Payment" };
        rows.push((x.date, vec![iso(x.date), kind.into(), x.method.clone(), t, p, u, x.memo.clone(), x.amount.plain()]));
    }
    rows.sort_by_key(|r| r.0);
    let mut out = vec![row(["Date", "Kind", "Type", "Tenant", "Property", "Unit", "Description", "Amount"])];
    out.extend(rows.into_iter().map(|r| r.1));
    out
}

/// Collections by property for the last six months.
pub fn income_by_property(db: &Db, today: NaiveDate) -> (Vec<String>, Vec<(String, Vec<Money>)>) {
    let cur = period_of(today);
    let months: Vec<String> = (0..6).map(|i| add_months_period(&cur, i - 5)).collect();
    let mut out = Vec::new();
    for p in &db.properties {
        let ids: Vec<&str> = db.leases.iter().filter(|l| db.lease_property_id(l) == Some(p.id.as_str())).map(|l| l.id.as_str()).collect();
        let vals = months
            .iter()
            .map(|m| {
                db.payments
                    .iter()
                    .filter(|x| ids.contains(&x.lease_id.as_str()) && period_of(x.date) == *m && x.applies_to == AppliesTo::Rent)
                    .map(|x| x.amount)
                    .sum()
            })
            .collect();
        out.push((p.name.clone(), vals));
    }
    (months, out)
}

pub fn income_csv(db: &Db, today: NaiveDate) -> Vec<Vec<String>> {
    let (months, data) = income_by_property(db, today);
    let mut head = vec!["Property".to_string()];
    head.extend(months.iter().cloned());
    head.push("Total".into());
    let mut out = vec![head];
    for (name, vals) in data {
        let mut r = vec![name];
        r.extend(vals.iter().map(|v| v.plain()));
        r.push(vals.iter().sum::<Money>().plain());
        out.push(r);
    }
    out
}

pub fn vendor_payments(db: &Db, year: i32) -> Vec<Vec<String>> {
    let mut out = vec![row(["Vendor", "Trade", "Phone", "Email", "Bills", &format!("Paid {year}")])];
    for v in &db.vendors {
        let bills = db.bills.iter().filter(|b| b.vendor_id == v.id).count();
        out.push(vec![v.name.clone(), v.trade.clone(), v.phone.clone(), v.email.clone(), bills.to_string(), db.vendor_paid_in_year(&v.id, year).plain()]);
    }
    out
}

pub fn deposits_held(db: &Db, today: NaiveDate) -> Vec<Vec<String>> {
    let mut out = vec![row(["Tenant", "Unit", "Lease status", "Deposit required", "Deposit held"])];
    for l in &db.leases {
        let held = db.deposit_held(&l.id);
        if held.is_zero() && l.deposit.is_zero() {
            continue;
        }
        out.push(vec![db.tenant_name(&l.tenant_id), db.unit_label(&l.unit_id), Db::lease_status(l, today).label().into(), l.deposit.plain(), held.plain()]);
    }
    out
}

pub fn resident_statement(db: &Db, lease_id: &str) -> Vec<Vec<String>> {
    let mut out = vec![row(["Date", "Description", "Charge", "Payment", "Balance"])];
    for r in db.statement(lease_id) {
        out.push(vec![
            iso(r.date),
            r.description,
            r.charge.map(|m| m.plain()).unwrap_or_default(),
            r.payment.map(|m| m.plain()).unwrap_or_default(),
            r.balance.plain(),
        ]);
    }
    out
}

pub fn owner_statement(st: &OwnerStatement) -> Vec<Vec<String>> {
    let mut out = vec![row(["Date", "Property", "Category", "Description", "Amount"])];
    out.push(vec![iso(st.from), String::new(), "Opening".into(), "Opening balance".into(), st.opening.plain()]);
    for l in &st.lines {
        out.push(vec![iso(l.date), l.property.clone(), format!("{:?}", l.category), l.description.clone(), l.amount.plain()]);
    }
    out.push(vec![iso(st.to), String::new(), "Closing".into(), "Closing balance".into(), st.closing.plain()]);
    out
}

pub fn bank_register(db: &Db, account_id: &str) -> Vec<Vec<String>> {
    let mut out = vec![row(["Date", "Description", "Detail", "Amount", "Balance", "Cleared"])];
    let mut bal = db.bank_account(account_id).map(|a| a.opening_balance).unwrap_or_default();
    for i in db.bank_register(account_id) {
        bal += i.amount;
        out.push(vec![iso(i.date), i.description, i.detail, i.amount.plain(), bal.plain(), if i.cleared.is_some() { "Yes".into() } else { String::new() }]);
    }
    out
}

// ---------- import ----------

pub const TEMPLATE_HEADERS: [&str; 16] = [
    "Property", "Address", "Type", "Owner", "Unit", "Beds", "Baths", "SqFt", "Market rent", "Tenant", "Phone", "Email", "Lease start",
    "Lease end", "Rent", "Deposit held",
];

pub fn template() -> Vec<u8> {
    let mut head: Vec<String> = TEMPLATE_HEADERS.iter().map(|s| s.to_string()).collect();
    head.push("Balance owed".into());
    to_csv(&[
        head,
        row([
            "Maple Court", "1420 Maple Ave, Dayton OH", "Multifamily", "Rivera Holdings LLC", "101", "1", "1", "640", "875", "Jordan Ellis",
            "(937) 555-0110", "jordan@example.com", "2026-02-01", "2027-01-31", "850", "875", "0",
        ]),
        row(["Maple Court", "", "", "", "102", "2", "1", "860", "1095", "", "", "", "", "", "", "", ""]),
    ])
}

#[derive(Clone, Debug, Default)]
pub struct ImportRow {
    pub line: usize,
    pub property: String,
    pub address: String,
    pub kind: String,
    pub owner: String,
    pub unit: String,
    pub beds: Option<f64>,
    pub baths: Option<f64>,
    pub sqft: Option<u32>,
    pub market_rent: Money,
    pub tenant: String,
    pub phone: String,
    pub email: String,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub rent: Money,
    pub deposit: Money,
    pub balance: Money,
}

#[derive(Clone, Debug, Default)]
pub struct ImportPlan {
    pub rows: Vec<ImportRow>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub new_properties: usize,
    pub new_units: usize,
    pub new_owners: usize,
    pub leases: usize,
    pub monthly_rent: Money,
    pub deposits: Money,
    pub balances: Money,
    pub go_live: NaiveDate,
}

impl ImportPlan {
    pub fn ok(&self) -> bool {
        self.errors.is_empty() && !self.rows.is_empty()
    }
}

fn norm(h: &str) -> String {
    h.trim().trim_start_matches('\u{feff}').to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn column_for(header: &str) -> Option<&'static str> {
    Some(match norm(header).as_str() {
        "property" | "propertyname" | "building" | "community" => "property",
        "address" | "propertyaddress" | "street" => "address",
        "type" | "propertytype" => "type",
        "owner" | "ownername" => "owner",
        "unit" | "unitnumber" | "unitno" | "unitname" | "apt" | "apartment" => "unit",
        "beds" | "bedrooms" | "bed" | "br" => "beds",
        "baths" | "bathrooms" | "bath" | "ba" => "baths",
        "sqft" | "squarefeet" | "sf" | "size" => "sqft",
        "marketrent" | "askingrent" => "market",
        "tenant" | "tenantname" | "resident" | "residentname" | "name" => "tenant",
        "phone" | "tenantphone" | "phonenumber" => "phone",
        "email" | "tenantemail" | "emailaddress" => "email",
        "leasestart" | "start" | "startdate" | "movein" | "moveindate" => "start",
        "leaseend" | "end" | "enddate" | "leaseexpiration" | "expiration" => "end",
        "rent" | "monthlyrent" | "currentrent" | "leaserent" => "rent",
        "deposit" | "depositheld" | "securitydeposit" => "deposit",
        "balance" | "balanceowed" | "openingbalance" | "balancedue" | "pastdue" => "balance",
        _ => return None,
    })
}

/// Reads a rent roll and checks it against existing records. Nothing is
/// changed until [`apply_import`].
pub fn parse_rent_roll(text: &str, db: &Db, go_live: NaiveDate) -> ImportPlan {
    let mut plan = ImportPlan { go_live, ..Default::default() };
    let mut rdr = csv::ReaderBuilder::new().flexible(true).trim(csv::Trim::All).from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers = match rdr.headers() {
        Ok(h) => h.clone(),
        Err(e) => {
            plan.errors.push(format!("Cannot read the file: {e}"));
            return plan;
        }
    };
    let map: HashMap<&str, usize> = headers.iter().enumerate().filter_map(|(i, h)| column_for(h).map(|c| (c, i))).collect();
    for needed in ["property", "unit"] {
        if !map.contains_key(needed) {
            plan.errors.push(format!("The file needs a \"{}\" column. Download the template to see the expected columns.", if needed == "property" { "Property" } else { "Unit" }));
        }
    }
    if !plan.errors.is_empty() {
        return plan;
    }
    let mut seen_units: HashMap<(String, String), usize> = HashMap::new();
    let mut new_props: Vec<String> = Vec::new();
    let mut new_owners: Vec<String> = Vec::new();
    for (i, rec) in rdr.records().enumerate() {
        let line = i + 2;
        let Ok(rec) = rec else {
            plan.errors.push(format!("Row {line}: cannot be read."));
            continue;
        };
        let get = |k: &str| map.get(k).and_then(|&ix| rec.get(ix)).unwrap_or("").trim().to_string();
        if rec.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let money_of = |k: &str, errors: &mut Vec<String>| -> Money {
            let v = get(k);
            if v.is_empty() {
                return Money::ZERO;
            }
            Money::parse(&v).unwrap_or_else(|| {
                errors.push(format!("Row {line}: \"{v}\" is not an amount."));
                Money::ZERO
            })
        };
        let date_of = |k: &str, errors: &mut Vec<String>| -> Option<NaiveDate> {
            let v = get(k);
            if v.is_empty() || v.eq_ignore_ascii_case("mtm") {
                return None;
            }
            let d = parse_date(&v);
            if d.is_none() {
                errors.push(format!("Row {line}: \"{v}\" is not a date."));
            }
            d
        };
        let mut r = ImportRow {
            line,
            property: get("property"),
            address: get("address"),
            kind: get("type"),
            owner: get("owner"),
            unit: get("unit"),
            beds: get("beds").parse().ok(),
            baths: get("baths").parse().ok(),
            sqft: get("sqft").replace(',', "").parse().ok(),
            tenant: get("tenant"),
            phone: get("phone"),
            email: get("email"),
            ..Default::default()
        };
        r.market_rent = money_of("market", &mut plan.errors);
        r.rent = money_of("rent", &mut plan.errors);
        r.deposit = money_of("deposit", &mut plan.errors);
        r.balance = money_of("balance", &mut plan.errors);
        r.start = date_of("start", &mut plan.errors);
        r.end = date_of("end", &mut plan.errors);
        if r.property.is_empty() || r.unit.is_empty() {
            plan.errors.push(format!("Row {line}: property and unit are required."));
            continue;
        }
        let key = (r.property.to_lowercase(), r.unit.to_lowercase());
        if let Some(prev) = seen_units.insert(key, line) {
            plan.errors.push(format!("Row {line}: unit {} at {} also appears on row {prev}.", r.unit, r.property));
        }
        let existing_prop = db.properties.iter().find(|p| p.name.eq_ignore_ascii_case(&r.property));
        if existing_prop.is_none() && !new_props.iter().any(|p| p.eq_ignore_ascii_case(&r.property)) {
            new_props.push(r.property.clone());
        }
        if !r.owner.is_empty()
            && !db.owners.iter().any(|o| o.name.eq_ignore_ascii_case(&r.owner))
            && !new_owners.iter().any(|o| o.eq_ignore_ascii_case(&r.owner))
        {
            new_owners.push(r.owner.clone());
        }
        let existing_unit =
            existing_prop.and_then(|p| db.units.iter().find(|u| u.property_id == p.id && u.label.eq_ignore_ascii_case(&r.unit)));
        if existing_unit.is_none() {
            plan.new_units += 1;
        }
        if r.market_rent.is_zero() && !r.rent.is_zero() {
            r.market_rent = r.rent;
        }
        if !r.tenant.is_empty() {
            if !r.rent.is_positive() {
                plan.errors.push(format!("Row {line}: {} needs a monthly rent.", r.tenant));
            }
            if r.start.is_none() {
                plan.warnings.push(format!("Row {line}: no lease start for {}; using {}.", r.tenant, fmt_date(go_live)));
            }
            if let (Some(s), Some(e)) = (r.start, r.end) {
                if e < s {
                    plan.errors.push(format!("Row {line}: lease end is before the start."));
                }
            }
            if let Some(u) = existing_unit {
                if db.lease_conflict(&u.id, r.start.unwrap_or(go_live), r.end, None).is_some() {
                    plan.errors.push(format!("Row {line}: {} {} already has an overlapping lease.", r.property, r.unit));
                }
            }
            if r.end.is_some_and(|e| e < go_live) {
                plan.warnings.push(format!("Row {line}: the lease for {} ended before go-live; it will be imported as past.", r.tenant));
            }
            plan.leases += 1;
            plan.monthly_rent += r.rent;
            plan.deposits += r.deposit;
            plan.balances += r.balance;
        } else if !r.balance.is_zero() || !r.deposit.is_zero() {
            plan.warnings.push(format!("Row {line}: balance or deposit without a tenant is ignored."));
        }
        plan.rows.push(r);
    }
    plan.new_properties = new_props.len();
    plan.new_owners = new_owners.len();
    if plan.rows.is_empty() && plan.errors.is_empty() {
        plan.errors.push("The file has no rows.".into());
    }
    plan
}

/// Posts the import: properties, units, owners, residents, leases, deposits
/// held and opening balances. Rent posts from the go-live month.
pub fn apply_import(plan: &ImportPlan, db: &mut Db) -> Result<usize, String> {
    if !plan.ok() {
        return Err("Fix the errors before importing.".into());
    }
    let go_live = NaiveDate::from_ymd_opt(plan.go_live.year(), plan.go_live.month(), 1).unwrap_or(plan.go_live);
    let opening_day = add_days(go_live, -1);
    let mut leases = 0;
    for r in &plan.rows {
        let owner_id = if r.owner.is_empty() {
            None
        } else if let Some(o) = db.owners.iter().find(|o| o.name.eq_ignore_ascii_case(&r.owner)) {
            Some(o.id.clone())
        } else {
            let o = Owner { id: new_id(), name: r.owner.clone(), ..Default::default() };
            let id = o.id.clone();
            db.owners.push(o);
            Some(id)
        };
        let prop_id = match db.properties.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&r.property)) {
            Some(p) => {
                if p.address.is_empty() {
                    p.address = r.address.clone();
                }
                if p.owner_id.is_none() {
                    p.owner_id = owner_id.clone();
                }
                p.id.clone()
            }
            None => {
                let p = Property {
                    id: new_id(),
                    name: r.property.clone(),
                    address: r.address.clone(),
                    kind: if r.kind.is_empty() { "Multifamily".into() } else { r.kind.clone() },
                    owner_id: owner_id.clone(),
                };
                let id = p.id.clone();
                db.properties.push(p);
                id
            }
        };
        let unit_id = match db.units.iter_mut().find(|u| u.property_id == prop_id && u.label.eq_ignore_ascii_case(&r.unit)) {
            Some(u) => {
                if u.market_rent.is_zero() {
                    u.market_rent = r.market_rent;
                }
                u.id.clone()
            }
            None => {
                let u = Unit {
                    id: new_id(),
                    property_id: prop_id.clone(),
                    label: r.unit.clone(),
                    beds: r.beds,
                    baths: r.baths,
                    sqft: r.sqft,
                    market_rent: r.market_rent,
                    readiness: Readiness::Ready,
                };
                let id = u.id.clone();
                db.units.push(u);
                id
            }
        };
        if r.tenant.is_empty() {
            continue;
        }
        let t = Tenant { id: new_id(), name: r.tenant.clone(), phone: r.phone.clone(), email: r.email.clone(), ..Default::default() };
        let tenant_id = t.id.clone();
        db.tenants.push(t);
        let start = r.start.unwrap_or(go_live);
        let lease = Lease {
            id: new_id(),
            unit_id,
            tenant_id,
            occupants: String::new(),
            start,
            end: r.end,
            rent: r.rent,
            deposit: r.deposit,
            bill_from: Some(go_live),
            moved_out: None,
        };
        let lid = lease.id.clone();
        db.leases.push(lease);
        leases += 1;
        let opening = opening_day.max(start);
        if r.deposit.is_positive() {
            db.charges.push(Charge {
                id: new_id(),
                lease_id: lid.clone(),
                kind: ChargeKind::Deposit,
                period: period_of(opening),
                date: opening,
                amount: r.deposit,
                memo: "Security deposit (imported)".into(),
            });
            db.payments.push(Payment {
                id: new_id(),
                lease_id: lid.clone(),
                date: opening,
                amount: r.deposit,
                method: "Opening balance".into(),
                memo: "Deposit held at import".into(),
                applies_to: AppliesTo::Deposit,
                cash: false,
                bank_account_id: None,
                cleared: None,
                receipt_no: None,
            });
        }
        if !r.balance.is_zero() {
            db.charges.push(Charge {
                id: new_id(),
                lease_id: lid,
                kind: ChargeKind::Opening,
                period: period_of(opening),
                date: opening,
                amount: r.balance,
                memo: "Opening balance (imported)".into(),
            });
        }
    }
    Ok(leases)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn imports_a_rent_roll_with_opening_balances() {
        let csv = "Property,Unit,Bedrooms,Market Rent,Resident,Move-in,Lease End,Monthly Rent,Security Deposit,Balance Due,Owner\n\
                   Elm Flats,1,2,\"1,200\",Ana Ruiz,1/15/2025,2026-12-31,1150,1150,200.50,Ruiz Family Trust\n\
                   Elm Flats,2,2,1200,,,,,,,\n\
                   Birch House,A,3,1800,Bo Chen,2026-03-01,,1750,0,0,\n";
        let mut db = Db::default();
        let plan = parse_rent_roll(csv, &db, d("2026-12-01"));
        assert!(plan.ok(), "{:?}", plan.errors);
        assert_eq!(plan.new_properties, 2);
        assert_eq!(plan.new_units, 3);
        assert_eq!(plan.leases, 2);
        assert_eq!(plan.new_owners, 1);
        assert_eq!(plan.monthly_rent, Money(290000));
        assert_eq!(plan.balances, Money(20050));
        assert_eq!(apply_import(&plan, &mut db).unwrap(), 2);
        db.post_rent(d("2026-12-05"));
        let ana = db.leases.iter().find(|l| db.tenant_name(&l.tenant_id) == "Ana Ruiz").unwrap();
        // Opening 200.50 + December rent only (billing starts at go-live).
        assert_eq!(db.lease_balance(&ana.id), Money(20050 + 115000));
        assert_eq!(db.deposit_held(&ana.id), Money(115000));
        assert!(db.bank_register("none").is_empty());
        assert_eq!(db.properties.iter().find(|p| p.name == "Elm Flats").unwrap().owner_id, Some(db.owners[0].id.clone()));
        // Importing again flags the overlap instead of double-booking.
        let again = parse_rent_roll(csv, &db, d("2026-12-01"));
        assert!(!again.ok());
    }

    #[test]
    fn reports_missing_columns_and_bad_values() {
        let plan = parse_rent_roll("Name,Rent\nAna,100\n", &Db::default(), d("2026-12-01"));
        assert!(!plan.ok());
        let plan = parse_rent_roll("Property,Unit,Tenant,Rent\nA,1,Ana,abc\nA,1,,\n", &Db::default(), d("2026-12-01"));
        assert!(plan.errors.iter().any(|e| e.contains("not an amount")));
        assert!(plan.errors.iter().any(|e| e.contains("also appears")));
    }

    #[test]
    fn csv_has_bom_and_quotes() {
        let bytes = to_csv(&[row(["a,b", "c\"d"])]);
        let s = String::from_utf8(bytes).unwrap();
        assert!(s.starts_with('\u{feff}'));
        assert!(s.contains("\"a,b\",\"c\"\"d\""));
    }
}
