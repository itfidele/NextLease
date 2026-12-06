//! Release milestone: a manager can import a property, collect rent and a
//! deposit, pay a vendor, reconcile the month, print the owner statement, and
//! restore the same records on another computer.
use chrono::NaiveDate;
use nextlease::core::store::Store;
use nextlease::core::*;
use std::collections::HashSet;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn premium_standalone_milestone() {
    let root = std::env::temp_dir().join(format!("nextlease-acceptance-{}", new_id()));
    let office = Store::at(root.join("office"));
    let laptop = Store::at(root.join("laptop"));
    let today = d("2026-12-20");

    // 1. Clean start, then import a property from a spreadsheet.
    let mut db = Db { onboarded: true, ..Default::default() };
    db.settings.company = "Acme Property Group".into();
    db.bank_accounts.push(BankAccount {
        id: "op".into(),
        name: "Operating".into(),
        institution: "First Bank".into(),
        last4: "1234".into(),
        opening_balance: Money(500_000),
        opening_date: d("2026-11-30"),
    });
    let csv = "Property,Address,Owner,Unit,Beds,Market rent,Resident,Lease start,Lease end,Rent,Deposit held,Balance owed\n\
               Birch Court,10 Birch Ln,Lee Family LLC,1A,2,1400,Dana Cole,2025-06-01,2027-05-31,1350,1350,0\n\
               Birch Court,10 Birch Ln,Lee Family LLC,1B,2,1400,,,,,,\n";
    let plan = csvio::parse_rent_roll(csv, &db, d("2026-12-01"));
    assert!(plan.ok(), "{:?}", plan.errors);
    assert_eq!(plan.monthly_rent, Money(135_000));
    csvio::apply_import(&plan, &mut db).unwrap();
    db.post_rent(today);
    let owner = db.owners[0].id.clone();
    let dana = db.leases[0].id.clone();
    assert_eq!(db.lease_balance(&dana), Money(135_000), "only December rent posts after go-live");

    // 2. Collect rent, and a deposit from a new resident in 1B.
    db.record_payment(&dana, d("2026-12-02"), Money(135_000), "ACH".into(), String::new(), AppliesTo::Rent, None).unwrap();
    let unit_1b = db.units.iter().find(|u| u.label == "1B").unwrap().id.clone();
    let eli = db
        .create_lease(&unit_1b, None, Some(Tenant { name: "Eli Park".into(), ..Default::default() }), d("2026-12-15"), Some(d("2027-12-14")), Money(140_000), Money(140_000), String::new(), today)
        .unwrap();
    db.record_payment(&eli, d("2026-12-15"), Money(140_000), "Check".into(), "1001".into(), AppliesTo::Deposit, None).unwrap();
    let prorated = db.lease_balance(&eli);
    assert_eq!(prorated, Money(140_000).ratio(17, 31));
    db.record_payment(&eli, d("2026-12-15"), prorated, "Check".into(), "1002".into(), AppliesTo::Rent, None).unwrap();
    assert_eq!(db.deposit_held(&eli), Money(140_000));

    // 3. Pay a vendor.
    db.vendors.push(Vendor { id: "v".into(), name: "Ace Plumbing".into(), ..Default::default() });
    let prop = db.properties[0].id.clone();
    db.bills.push(Bill { id: "b".into(), vendor_id: "v".into(), property_id: prop, unit_id: None, work_order_id: None, date: d("2026-12-05"), due: d("2026-12-30"), amount: Money(32_500), memo: "Water heater valve".into(), invoice_no: "A-77".into() });
    db.pay_bill("b", d("2026-12-10"), Money(32_500), "Check".into(), "2001".into(), None).unwrap();
    assert_eq!(db.vendor_paid_in_year("v", 2026), Money(32_500));

    // 4. Reconcile the month against the bank statement.
    let register = db.bank_register("op");
    assert_eq!(register.len(), 4, "rent, deposit, prorated rent, vendor payment");
    let all: HashSet<_> = register.iter().map(|i| (i.kind, i.id.clone())).collect();
    let statement = Money(500_000) + register.iter().map(|i| i.amount).sum::<Money>();
    assert!(db.reconcile("op", d("2026-12-31"), statement + Money(1), &all, today).is_err());
    let rec = db.reconcile("op", d("2026-12-31"), statement, &all, today).unwrap();
    assert_eq!(db.bank_cleared_balance("op"), db.bank_balance("op"));
    assert!(docs::reconciliation_report(&db, &rec, &db.bank_register("op")).is_some());

    // 5. Close the month and print the owner statement.
    let st = db.owner_statement(&owner, "2026-12");
    let income = Money(135_000) + prorated;
    assert_eq!(st.income, income, "deposits are held in trust, not income");
    assert_eq!(st.expenses, Money(-32_500));
    assert_eq!(st.deposits_held, Money(135_000 + 140_000));
    let fee = st.fee_due;
    assert_eq!(fee, income.bps(800));
    db.owner_entries.push(OwnerEntry { id: new_id(), owner_id: owner.clone(), kind: OwnerEntryKind::ManagementFee, date: d("2026-12-31"), amount: fee, memo: String::new(), period: Some("2026-12".into()), method: String::new(), bank_account_id: None, cleared: None });
    let st = db.owner_statement(&owner, "2026-12");
    db.owner_entries.push(OwnerEntry { id: new_id(), owner_id: owner.clone(), kind: OwnerEntryKind::Payout, date: d("2026-12-31"), amount: st.available, memo: String::new(), period: None, method: "ACH".into(), bank_account_id: None, cleared: None });
    let st = db.owner_statement(&owner, "2026-12");
    assert_eq!(st.opening + st.income + st.expenses + st.fees + st.payouts, st.closing);
    let pdf = docs::owner_statement(&db, &st).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let receipt = db.payments.iter().find(|p| p.lease_id == dana).unwrap().id.clone();
    assert!(docs::receipt(&db, &receipt).is_some());

    // 6. Back up at the office, restore on another computer.
    office.save(&db).unwrap();
    let photo = root.join("signed-lease.pdf");
    std::fs::write(&photo, b"%PDF signed lease").unwrap();
    let (name, file) = office.import_attachment(&photo).unwrap();
    db.attachments.push(Attachment { id: new_id(), link: LinkKind::Lease, link_id: dana.clone(), name, file: file.clone(), added: today });
    office.save(&db).unwrap();
    let backup = root.join("acme.nextlease");
    office.export_backup(&db, &backup).unwrap();
    let restored = laptop.restore(&backup).unwrap();
    assert_eq!(serde_json::to_value(&restored).unwrap(), serde_json::to_value(&db).unwrap(), "identical records");
    assert_eq!(std::fs::read(laptop.attachment_path(&file)).unwrap(), b"%PDF signed lease");
    assert_eq!(restored.owner_statement(&owner, "2026-12").closing, st.closing);
    let _ = std::fs::remove_dir_all(&root);
}
