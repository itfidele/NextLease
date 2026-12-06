//! The sample portfolio behind "Explore the demo".
use super::dates::*;
use super::ledger::BankItemKind;
use super::model::*;
use super::money::Money;
use chrono::NaiveDate;
use std::collections::HashSet;

fn at(period: &str, day: u32) -> NaiveDate {
    let (y, m) = split_period(period);
    NaiveDate::from_ymd_opt(y, m, day.min(days_in_month(y, m))).unwrap()
}

pub fn demo(today: NaiveDate) -> Db {
    let mut d = Db { onboarded: true, demo: true, ..Default::default() };
    d.settings.company = "Gem City Property Group".into();
    d.settings.address = "220 E Third St, Suite 400, Dayton, OH 45402".into();
    d.settings.phone = "(937) 555-0100".into();
    d.settings.email = "office@gemcitypg.example".into();
    let cur = period_of(today);

    d.bank_accounts.push(BankAccount {
        id: new_id(),
        name: "Operating".into(),
        institution: "First Valley Bank".into(),
        last4: "4821".into(),
        opening_balance: Money(1_200_000),
        opening_date: at(&add_months_period(&cur, -16), 1),
    });
    let bank = d.bank_accounts[0].id.clone();

    let rivera = Owner {
        id: new_id(),
        name: "Rivera Holdings LLC".into(),
        email: "accounts@riveraholdings.example".into(),
        phone: "(937) 555-0140".into(),
        address: "18 Brown St, Dayton, OH 45402".into(),
        mgmt_fee_bps: None,
        reserve: Money(100_000),
        notes: String::new(),
    };
    let kettering = Owner {
        id: new_id(),
        name: "Kettering Family Trust".into(),
        email: "trustee@ketteringtrust.example".into(),
        phone: "(937) 555-0141".into(),
        address: "4410 Far Hills Ave, Kettering, OH 45429".into(),
        mgmt_fee_bps: Some(700),
        reserve: Money(150_000),
        notes: "Prefers payouts by ACH on the 10th.".into(),
    };
    let (rivera_id, kettering_id) = (rivera.id.clone(), kettering.id.clone());
    d.owners.extend([rivera, kettering]);

    let mut prop = |name: &str, address: &str, kind: &str, owner: &str| -> Id {
        let p = Property { id: new_id(), name: name.into(), address: address.into(), kind: kind.into(), owner_id: Some(owner.into()) };
        let id = p.id.clone();
        d.properties.push(p);
        id
    };
    let maple = prop("Maple Court Apartments", "1420 Maple Ave, Dayton, OH", "Multifamily", &rivera_id);
    let river = prop("Riverside Townhomes", "88 River Rd, Kettering, OH", "Townhomes", &kettering_id);
    let oak = prop("Oak Street Duplex", "512 Oak St, Dayton, OH", "Duplex", &rivera_id);

    let mut unit = |p: &str, label: &str, beds: f64, baths: f64, sqft: u32, rent: i64| -> Id {
        let u = Unit {
            id: new_id(),
            property_id: p.into(),
            label: label.into(),
            beds: Some(beds),
            baths: Some(baths),
            sqft: Some(sqft),
            market_rent: Money(rent * 100),
            readiness: Readiness::Ready,
        };
        let id = u.id.clone();
        d.units.push(u);
        id
    };
    let mu: Vec<Id> = ["101", "102", "103", "201", "202", "203"]
        .iter()
        .enumerate()
        .map(|(i, l)| if i % 3 == 2 { unit(&maple, l, 2.0, 1.0, 860, 1095) } else { unit(&maple, l, 1.0, 1.0, 640, 875) })
        .collect();
    let ru: Vec<Id> = ["A", "B", "C", "D"].iter().map(|l| unit(&river, l, 3.0, 2.5, 1480, 1650)).collect();
    let ou: Vec<Id> = ["Upper", "Lower"].iter().map(|l| unit(&oak, l, 2.0, 1.0, 950, 1025)).collect();

    let names = [
        "Jordan Ellis", "Priya Natarajan", "Marcus Webb", "Elena Sokolova", "Darnell Hughes", "Hannah Kim", "Luis Ortega",
        "Grace Whitfield", "Samir Haddad", "Tasha Monroe",
    ];
    let units = [&mu[0], &mu[1], &mu[2], &mu[3], &mu[5], &ru[0], &ru[1], &ru[3], &ou[0], &ou[1]];
    let start_offsets = [-11, -8, -14, -5, -2, -10, -13, -7, -12, -3];
    let end_offsets = [1, 4, 1, 7, 10, 2, 1, 5, 0, 9];
    let occupants = ["", "Arjun Natarajan", "", "", "Kiara Hughes, Malik Hughes", "", "Rosa Ortega", "", "", ""];
    for (i, n) in names.iter().enumerate() {
        let t = Tenant {
            id: new_id(),
            name: (*n).into(),
            phone: format!("(937) 555-01{:02}", 10 + i),
            email: format!("{}@example.com", n.to_lowercase().replace(' ', ".")),
            ..Default::default()
        };
        let sp = add_months_period(&cur, start_offsets[i]);
        let start = at(&sp, if i == 4 { 15 } else { 1 });
        let end = add_days(at(&add_months_period(&cur, end_offsets[i] + 1), 1), -1);
        let market = d.unit(units[i]).unwrap().market_rent;
        d.leases.push(Lease {
            id: new_id(),
            unit_id: units[i].clone(),
            tenant_id: t.id.clone(),
            occupants: occupants[i].into(),
            start,
            end: Some(end),
            rent: market - if i % 4 == 0 { Money(2500) } else { Money::ZERO },
            deposit: market,
            bill_from: None,
            moved_out: None,
        });
        d.tenants.push(t);
    }
    // A former resident of 202 who moved out at the end of two months ago.
    let owen = Tenant {
        id: new_id(),
        name: "Owen Patel".into(),
        phone: "(937) 555-0131".into(),
        email: "owen.patel@example.com".into(),
        forwarding_address: "77 Linden Ave, Columbus, OH 43203".into(),
        ..Default::default()
    };
    let moved = add_days(at(&add_months_period(&cur, -1), 1), -1);
    let owen_lease = Lease {
        id: new_id(),
        unit_id: mu[4].clone(),
        tenant_id: owen.id.clone(),
        occupants: String::new(),
        start: at(&add_months_period(&cur, -15), 1),
        end: Some(moved),
        rent: Money(85000),
        deposit: Money(87500),
        bill_from: None,
        moved_out: Some(moved),
    };
    let owen_lease_id = owen_lease.id.clone();
    d.tenants.push(owen);
    d.leases.push(owen_lease);

    d.post_rent(today);
    for l in d.leases.clone() {
        d.charges.push(Charge {
            id: new_id(),
            lease_id: l.id.clone(),
            kind: ChargeKind::Deposit,
            period: period_of(l.start),
            date: l.start,
            amount: l.deposit,
            memo: "Security deposit".into(),
        });
    }
    let methods = ["ACH", "Check", "Zelle", "ACH", "Money order"];
    let leases = d.leases.clone();
    for (i, l) in leases.iter().enumerate() {
        let mut charges: Vec<Charge> = d.charges.iter().filter(|c| c.lease_id == l.id).cloned().collect();
        charges.sort_by_key(|c| c.date);
        for c in charges {
            let (amount, applies_to, method, memo, date) = if c.kind == ChargeKind::Deposit {
                (c.amount, AppliesTo::Deposit, "Check", "Deposit", c.date)
            } else {
                if (i == 2 && c.period == cur) || (i == 8 && (c.period == cur || c.period == add_months_period(&cur, -1))) {
                    continue;
                }
                let amount = if i == 6 && c.period == cur { Money(c.amount.0 / 2) } else { c.amount };
                (amount, AppliesTo::Rent, methods[i % 5], "", add_days(c.date, ((i * 3) % 5) as i64).min(today))
            };
            d.receipt_seq += 1;
            d.payments.push(Payment {
                id: new_id(),
                lease_id: l.id.clone(),
                date,
                amount,
                method: method.into(),
                memo: memo.into(),
                applies_to,
                cash: true,
                bank_account_id: Some(bank.clone()),
                cleared: None,
                receipt_no: Some(d.receipt_seq),
            });
        }
    }

    let vendors: Vec<Id> = [
        ("Buckeye Plumbing & Drain", "Plumbing", "(937) 555-0180", "dispatch@buckeyeplumbing.example"),
        ("Miami Valley HVAC", "HVAC", "(937) 555-0181", "service@mvhvac.example"),
        ("Dayton Handyman Co.", "General", "(937) 555-0182", "jobs@daytonhandyman.example"),
        ("Bright Spark Electric", "Electrical", "(937) 555-0183", ""),
        ("GreenEdge Lawn & Snow", "Grounds", "(937) 555-0184", "billing@greenedge.example"),
    ]
    .iter()
    .map(|(name, trade, phone, email)| {
        let v = Vendor { id: new_id(), name: (*name).into(), trade: (*trade).into(), phone: (*phone).into(), email: (*email).into(), notes: String::new() };
        let id = v.id.clone();
        d.vendors.push(v);
        id
    })
    .collect();

    let mut wo = |title: &str, unit: &Id, priority: Priority, status: WoStatus, vendor: &Id, days_ago: i64, cost: Option<i64>, notes: &str, turnover: bool| {
        let w = WorkOrder {
            id: new_id(),
            title: title.into(),
            unit_id: unit.clone(),
            priority,
            status,
            vendor_id: Some(vendor.clone()),
            opened: add_days(today, -days_ago),
            closed: (status == WoStatus::Completed).then(|| add_days(today, -(days_ago - 3).max(0))),
            cost: cost.map(|c| Money(c * 100)),
            notes: notes.into(),
            turnover,
        };
        let id = w.id.clone();
        d.work_orders.push(w);
        id
    };
    wo("No heat — furnace not igniting", &ru[1], Priority::Urgent, WoStatus::InProgress, &vendors[1], 1, None, "Tenant has a space heater; tech on site tomorrow AM", false);
    wo("Kitchen sink leaking under cabinet", &mu[2], Priority::High, WoStatus::Open, &vendors[0], 3, None, "", false);
    wo("Bathroom exhaust fan noisy", &mu[0], Priority::Low, WoStatus::Waiting, &vendors[2], 12, None, "Replacement motor ordered", false);
    wo("Turnover: paint + carpet clean", &mu[4], Priority::Normal, WoStatus::Open, &vendors[2], 6, None, "Make-ready after Owen Patel moved out", true);
    let w1 = wo("GFCI outlet tripping", &ou[0], Priority::Normal, WoStatus::Completed, &vendors[3], 30, Some(165), "", false);
    let w2 = wo("Water heater replacement", &ru[3], Priority::High, WoStatus::Completed, &vendors[0], 60, Some(1380), "50 gal gas, permit pulled", false);
    let w3 = wo("Garbage disposal jammed", &mu[3], Priority::Normal, WoStatus::Completed, &vendors[2], 20, Some(95), "", false);

    let wos = d.work_orders.clone();
    for (wid, inv) in [(w1, "BSE-2207"), (w2, "BPD-11873"), (w3, "DHC-0419")] {
        let w = wos.iter().find(|w| w.id == wid).unwrap();
        let closed = w.closed.unwrap();
        let prop_id = d.unit(&w.unit_id).unwrap().property_id.clone();
        let bill = Bill {
            id: new_id(),
            vendor_id: w.vendor_id.clone().unwrap(),
            property_id: prop_id,
            unit_id: Some(w.unit_id.clone()),
            work_order_id: Some(w.id.clone()),
            date: closed,
            due: add_days(closed, 30),
            amount: w.cost.unwrap(),
            memo: w.title.clone(),
            invoice_no: inv.into(),
        };
        let paid_on = add_days(closed, 6);
        if paid_on <= today {
            d.bill_payments.push(BillPayment {
                id: new_id(),
                bill_id: bill.id.clone(),
                date: paid_on,
                amount: bill.amount,
                method: "Check".into(),
                reference: format!("{}", 2040 + d.bill_payments.len()),
                bank_account_id: Some(bank.clone()),
                cleared: None,
            });
        }
        d.bills.push(bill);
    }
    // Monthly grounds contract on Riverside, paid for prior months; this month's is open.
    for back in (0..=3).rev() {
        let p = add_months_period(&cur, -back);
        let bill = Bill {
            id: new_id(),
            vendor_id: vendors[4].clone(),
            property_id: river.clone(),
            unit_id: None,
            work_order_id: None,
            date: at(&p, 1),
            due: at(&p, 20),
            amount: Money(24000),
            memo: format!("Grounds maintenance — {}", fmt_period(&p)),
            invoice_no: format!("GE-{}", p.replace('-', "")),
        };
        if back > 0 {
            d.bill_payments.push(BillPayment {
                id: new_id(),
                bill_id: bill.id.clone(),
                date: at(&p, 15),
                amount: bill.amount,
                method: "ACH".into(),
                reference: String::new(),
                bank_account_id: Some(bank.clone()),
                cleared: None,
            });
        }
        d.bills.push(bill);
    }

    // Owen Patel's move-out: inspection, deductions, deposit applied, refund.
    let insp = Inspection {
        id: new_id(),
        unit_id: mu[4].clone(),
        lease_id: Some(owen_lease_id.clone()),
        kind: InspectionKind::MoveOut,
        date: moved,
        items: INSPECTION_AREAS
            .iter()
            .map(|a| InspectionItem {
                area: (*a).into(),
                condition: match *a {
                    "Floors & carpet" => Condition::Damaged,
                    "Walls, paint & doors" => Condition::Fair,
                    _ => Condition::Good,
                },
                notes: match *a {
                    "Floors & carpet" => "Pet stains in bedroom carpet".into(),
                    "Walls, paint & doors" => "Nail holes and scuffs in living room".into(),
                    _ => String::new(),
                },
            })
            .collect(),
        notes: "Two keys and one fob returned.".into(),
    };
    let insp_id = insp.id.clone();
    d.inspections.push(insp);
    d.move_outs.push(MoveOut {
        id: new_id(),
        lease_id: owen_lease_id.clone(),
        date: moved,
        notice_date: Some(add_days(moved, -45)),
        forwarding_address: "77 Linden Ave, Columbus, OH 43203".into(),
        inspection_id: Some(insp_id),
        deductions: vec![
            Deduction { description: "Carpet deep clean — bedroom".into(), amount: Money(17500), kind: "cleaning".into() },
            Deduction { description: "Patch and paint living room wall".into(), amount: Money(6000), kind: "damage".into() },
        ],
        status: MoveOutStatus::InProgress,
        settled_on: None,
        deposit_held: Money::ZERO,
        deposit_applied: Money::ZERO,
        refund: Money::ZERO,
        balance_due: Money::ZERO,
        refund_payment_id: None,
    });
    let mo_id = d.move_outs[0].id.clone();
    let settle_day = add_days(moved, 12).min(today);
    let _ = d.settle_move_out(&mo_id, settle_day, "Check".into());
    if let Some(u) = d.units.iter_mut().find(|u| u.id == mu[4]) {
        u.readiness = Readiness::MakeReady;
    }

    // Close every past month for each owner: post the fee, then pay out.
    for back in (1..=15).rev() {
        let p = add_months_period(&cur, -back);
        for owner in [&rivera_id, &kettering_id] {
            let st = d.owner_statement(owner, &p);
            if st.fee_due.is_positive() {
                d.owner_entries.push(OwnerEntry {
                    id: new_id(),
                    owner_id: owner.clone(),
                    kind: OwnerEntryKind::ManagementFee,
                    date: period_end(&p),
                    amount: st.fee_due,
                    memo: format!("{} of collections", pct(d.owner_fee_bps(owner))),
                    period: Some(p.clone()),
                    method: "Transfer".into(),
                    bank_account_id: Some(bank.clone()),
                    cleared: None,
                });
            }
            let st = d.owner_statement(owner, &p);
            if st.available.is_positive() {
                d.owner_entries.push(OwnerEntry {
                    id: new_id(),
                    owner_id: owner.clone(),
                    kind: OwnerEntryKind::Payout,
                    date: period_end(&p),
                    amount: st.available,
                    memo: format!("Distribution — {}", fmt_period(&p)),
                    period: Some(p.clone()),
                    method: "ACH".into(),
                    bank_account_id: Some(bank.clone()),
                    cleared: None,
                });
            }
        }
    }

    // Reconciled through the end of two months ago.
    let through = period_end(&add_months_period(&cur, -2));
    let items = d.bank_register(&bank);
    let picked: HashSet<(BankItemKind, Id)> = items.iter().filter(|i| i.date <= through).map(|i| (i.kind, i.id.clone())).collect();
    let balance = d.bank_account(&bank).unwrap().opening_balance + items.iter().filter(|i| i.date <= through).map(|i| i.amount).sum::<Money>();
    let _ = d.reconcile(&bank, through, balance, &picked, add_days(through, 6).min(today));
    d
}

pub fn pct(bps: u32) -> String {
    let s = format!("{:.2}", bps as f64 / 100.0);
    format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_portfolio_is_consistent() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let d = demo(today);
        assert_eq!(d.units.len(), 12);
        assert_eq!(d.leases.len(), 11);
        assert!(d.reconciliations.len() == 1);
        let m = d.metrics(today, None);
        assert_eq!(m.occupied, 10);
        assert!(m.outstanding.is_positive());
        // Every closed month leaves each owner at their reserve or below.
        let p = add_months_period(&period_of(today), -1);
        for o in &d.owners {
            let st = d.owner_statement(&o.id, &p);
            assert!(st.closing <= o.reserve.max(Money::ZERO) || st.closing.is_negative(), "{} {:?}", o.name, st.closing);
            assert_eq!(st.fee_due, Money::ZERO);
        }
        let owen = d.move_outs[0].clone();
        assert_eq!(owen.status, MoveOutStatus::Settled);
        assert_eq!(owen.refund, Money(87500 - 23500));
        assert_eq!(pct(750), "7.5%");
        assert_eq!(pct(800), "8%");
    }
}
