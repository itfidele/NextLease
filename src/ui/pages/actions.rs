//! Everything that changes records: forms, confirmations and file actions.
use crate::core::dates::*;
use crate::core::seed::pct;
use crate::core::*;
use crate::core::model::Priority;
use crate::ui::form::{self, opts, FormModal, Opt};
use crate::ui::kit::*;
use crate::ui::theme::{hex, pal, tabular};
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::Sizable;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::rc::Rc;

pub const METHODS: [(&str, &str); 7] = [
    ("ACH", "ACH / bank transfer"),
    ("Check", "Check"),
    ("Money order", "Money order"),
    ("Cash", "Cash"),
    ("Card", "Card"),
    ("Zelle", "Zelle"),
    ("Other", "Other"),
];

pub const PROPERTY_TYPES: [&str; 6] = ["Multifamily", "Single family", "Townhomes", "Duplex", "Commercial", "Mixed use"];

impl Workspace {
    // ---------- option lists ----------

    pub fn lease_opts(&self) -> Vec<Opt> {
        let t = today();
        let mut leases: Vec<&Lease> = self.db.leases.iter().collect();
        leases.sort_by(|a, b| Db::lease_status(a, t).cmp(&Db::lease_status(b, t)).then(self.db.tenant_name(&a.tenant_id).cmp(&self.db.tenant_name(&b.tenant_id))));
        leases
            .into_iter()
            .map(|l| {
                let st = Db::lease_status(l, t);
                let tag = if st == LeaseStatus::Active { String::new() } else { format!("  [{}]", st.label()) };
                Opt { value: l.id.clone().into(), label: format!("{}{tag}", self.db.lease_label(l)).into() }
            })
            .collect()
    }

    pub fn unit_opts(&self, vacant_only: bool) -> Vec<Opt> {
        let t = today();
        let mut units: Vec<&Unit> = self.db.units.iter().collect();
        units.sort_by_key(|u| self.db.unit_label(&u.id));
        units
            .into_iter()
            .filter(|u| !vacant_only || self.db.active_lease_for_unit(&u.id, t).is_none())
            .map(|u| {
                let occupied = self.db.active_lease_for_unit(&u.id, t).is_some();
                Opt { value: u.id.clone().into(), label: format!("{}{}", self.db.unit_label(&u.id), if occupied { "  (occupied)" } else { "" }).into() }
            })
            .collect()
    }

    pub fn vendor_opts(&self, none: bool) -> Vec<Opt> {
        let mut v = Vec::new();
        if none {
            v.push(Opt { value: "".into(), label: "— Unassigned —".into() });
        }
        v.extend(self.db.vendors.iter().map(|x| Opt { value: x.id.clone().into(), label: format!("{} ({})", x.name, if x.trade.is_empty() { "general" } else { &x.trade }).into() }));
        v
    }

    pub fn property_opts(&self) -> Vec<Opt> {
        opts(self.db.properties.iter().map(|p| (p.id.clone(), p.name.clone())))
    }

    pub fn owner_opts(&self) -> Vec<Opt> {
        let mut v = vec![Opt { value: "".into(), label: "— No owner (firm-owned) —".into() }];
        v.extend(self.db.owners.iter().map(|o| Opt { value: o.id.clone().into(), label: o.name.clone().into() }));
        v
    }

    pub fn bank_opts(&self) -> Vec<Opt> {
        opts(self.db.bank_accounts.iter().map(|b| (b.id.clone(), if b.last4.is_empty() { b.name.clone() } else { format!("{} ••{}", b.name, b.last4) })))
    }

    fn bank_field(&self, key: &'static str, label: &str, window: &mut Window, cx: &mut App) -> Option<form::Field> {
        (self.db.bank_accounts.len() > 1).then(|| form::select(key, label, self.bank_opts(), &self.db.default_bank_id().unwrap_or_default(), window, cx))
    }

    // ---------- payments & charges ----------

    pub fn record_payment(&mut self, lease: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        if self.db.leases.is_empty() {
            self.toast_err("No leases yet. Create a lease first.", cx);
            return;
        }
        let t = today();
        let lid = lease
            .or_else(|| self.ledger_lease.clone().filter(|id| self.db.lease(id).is_some()))
            .or_else(|| self.db.metrics(t, None).delinquent.first().map(|d| d.0.clone()))
            .unwrap_or_else(|| self.db.leases[0].id.clone());
        let suggested = suggested_amount(&self.db, &lid);
        let mut fields = vec![
            form::select("lease", "Resident & lease", self.lease_opts(), &lid, window, cx).required(),
            form::money("amount", "Amount", Some(suggested), window, cx).required().half(),
            form::date("date", "Date received", Some(t), window, cx).required().half(),
            form::select("method", "Method", opts(METHODS), "ACH", window, cx).half(),
            form::select("applies", "Apply to", opts([("rent", "Rent & charges"), ("deposit", "Security deposit")]), "rent", window, cx).half(),
            form::text("memo", "Reference / check #", "", window, cx),
        ];
        fields.extend(self.bank_field("bank", "Deposit to account", window, cx));
        let form = FormModal::new(
            "Record payment",
            "Record & print receipt",
            fields,
            Rc::new(|ws, v, _, cx| {
                let lease = v.str("lease");
                let amount = v.money("amount");
                let applies = if v.str("applies") == "deposit" { AppliesTo::Deposit } else { AppliesTo::Rent };
                let date = v.date("date").unwrap_or_else(today);
                let pid = ws.try_commit(cx, |db| db.record_payment(&lease, date, amount, v.str("method"), v.str("memo"), applies, v.opt("bank")))?;
                ws.ledger_lease = Some(lease);
                ws.toast(format!("Payment of {} recorded", ws.money(amount)), cx);
                ws.modal = Some(Modal::Receipt(pid));
                Ok(())
            }),
        )
        .subtitle("Find the resident, enter what they paid, and hand them a receipt.")
        .on_pick(Rc::new(|ws, key, value, window, cx| {
            if key != "lease" {
                return;
            }
            let amount = suggested_amount(&ws.db, value);
            if let Some(Modal::Form(f)) = &ws.modal {
                if let Some(field) = f.field("amount") {
                    let control = field.control.clone();
                    form::set_text(&control, &amount.plain(), window, cx);
                }
            }
        }));
        self.open_form(form, window, cx);
    }

    pub fn add_charge(&mut self, lease: Id, window: &mut Window, cx: &mut Context<Self>) {
        let kinds = opts(ChargeKind::MANUAL.iter().map(|k| (k.key(), if *k == ChargeKind::Credit { "Credit / concession (reduces balance)" } else { k.label() })));
        let fields = vec![
            form::select("lease", "Resident & lease", self.lease_opts(), &lease, window, cx).required(),
            form::select("kind", "Type", kinds, "other", window, cx),
            form::money("amount", "Amount", None, window, cx).required().half(),
            form::date("date", "Date", Some(today()), window, cx).required().half(),
            form::text("memo", "Description", "", window, cx).required(),
        ];
        self.open_form(
            FormModal::new("Add charge or credit", "Add to ledger", fields, Rc::new(|ws, v, _, cx| {
                let mut amount = v.money("amount");
                let kind = ChargeKind::from_key(&v.str("kind"));
                if amount.is_zero() {
                    return Err("Amount cannot be zero.".into());
                }
                if kind == ChargeKind::Credit && amount.is_positive() {
                    amount = -amount;
                }
                let date = v.date("date").unwrap_or_else(today);
                let lease = v.str("lease");
                ws.try_commit(cx, |db| {
                    db.charges.push(Charge { id: new_id(), lease_id: lease, kind, period: period_of(date), date, amount, memo: v.str("memo") });
                    Ok(())
                })?;
                ws.toast(if amount.is_negative() { "Credit added" } else { "Charge added" }, cx);
                Ok(())
            }))
            .subtitle("Utilities, damages, fees, or a credit that lowers the balance."),
            window,
            cx,
        );
    }

    pub fn remove_ledger_row(&mut self, id: Id, is_payment: bool, cx: &mut Context<Self>) {
        if is_payment {
            if self.db.payments.iter().any(|p| p.id == id && p.cleared.is_some()) {
                self.toast_err("This payment is part of a bank reconciliation. Undo the reconciliation first.", cx);
                return;
            }
            self.confirm("Remove payment", "Remove this payment from the ledger? The receipt number stays retired.", "Remove", true, move |ws, _, cx| {
                let id = id.clone();
                ws.commit("Payment removed", cx, |db| {
                    db.payments.retain(|p| p.id != id);
                    Ok(())
                });
            }, cx);
        } else {
            let is_rent = self.db.charges.iter().any(|c| c.id == id && c.kind == ChargeKind::Rent);
            let note = if is_rent { " Rent is re-posted automatically each month. To waive rent, add a credit instead." } else { "" };
            self.confirm("Remove charge", format!("Remove this charge from the ledger?{note}"), "Remove", true, move |ws, _, cx| {
                let id = id.clone();
                ws.commit("Charge removed", cx, |db| {
                    db.charges.retain(|c| c.id != id);
                    Ok(())
                });
            }, cx);
        }
    }

    pub fn assess_late_fees(&mut self, cx: &mut Context<Self>) {
        let n = self.db.late_fee_candidates(today()).len();
        if n == 0 {
            self.toast("No late fees are due right now", cx);
            return;
        }
        let fee = self.money(self.db.settings.late_fee);
        self.confirm(
            "Assess late fees",
            format!("Post a {fee} late fee to {n} active lease(s) that are past the grace period with a balance and no late fee yet this month?"),
            format!("Assess {n} fee(s)"),
            false,
            |ws, _, cx| {
                if let Some(n) = ws.commit("", cx, |db| Ok(db.assess_late_fees(today()))) {
                    ws.toast(format!("{n} late fee(s) assessed"), cx);
                }
            },
            cx,
        );
    }

    // ---------- leases & residents ----------

    pub fn new_lease(&mut self, unit: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        if self.db.units.is_empty() {
            self.toast_err("Add a property and unit first", cx);
            return;
        }
        let vacant = self.unit_opts(true);
        let unit_list = if vacant.is_empty() { self.unit_opts(false) } else { vacant };
        let uid = unit.unwrap_or_else(|| unit_list.first().map(|o| o.value.to_string()).unwrap_or_default());
        let market = self.db.unit(&uid).map(|u| u.market_rent).unwrap_or_default();
        let start = today();
        let end = add_days(add_years(start, 1), -1);
        let mut residents = vec![Opt { value: "__new".into(), label: "+ New resident".into() }];
        residents.extend(self.db.tenants.iter().map(|t| Opt { value: t.id.clone().into(), label: t.name.clone().into() }));
        let fields = vec![
            form::select("unit", "Unit", unit_list, &uid, window, cx).required(),
            form::select("tenant", "Resident", residents, "__new", window, cx),
            form::text("name", "New resident's name", "", window, cx).half(),
            form::text("phone", "Phone", "", window, cx).half(),
            form::text("email", "Email", "", window, cx),
            form::text("occupants", "Other occupants (household)", "", window, cx),
            form::date("start", "Lease start", Some(start), window, cx).required().half(),
            form::date("end", "Lease end", Some(end), window, cx).half().hint("Leave blank for month-to-month"),
            form::money("rent", "Monthly rent", Some(market), window, cx).required().half(),
            form::money("deposit", "Security deposit", Some(market), window, cx).half(),
        ];
        let form = FormModal::new("New lease", "Create lease", fields, Rc::new(|ws, v, window, cx| {
            let start = v.date("start").ok_or("Enter the lease start.")?;
            let new_tenant = (v.str("tenant") == "__new").then(|| Tenant { name: v.str("name"), phone: v.str("phone"), email: v.str("email"), ..Default::default() });
            let tenant = v.opt("tenant").filter(|t| t != "__new");
            let unit = v.str("unit");
            let lid = ws.try_commit(cx, |db| db.create_lease(&unit, tenant.as_deref(), new_tenant, start, v.date("end"), v.money("rent"), v.money("deposit"), v.str("occupants"), today()))?;
            let tid = ws.db.lease(&lid).map(|l| l.tenant_id.clone()).unwrap_or_default();
            ws.toast("Lease created. Deposit and rent posted to the ledger.", cx);
            ws.go(Route::Resident(tid), window, cx);
            Ok(())
        }))
        .subtitle("Overlapping leases on the same unit are blocked automatically.")
        .on_pick(Rc::new(|ws, key, value, window, cx| {
            if key != "unit" {
                return;
            }
            let Some(m) = ws.db.unit(value).map(|u| u.market_rent) else { return };
            if let Some(Modal::Form(f)) = &ws.modal {
                for k in ["rent", "deposit"] {
                    if let Some(field) = f.field(k) {
                        let c = field.control.clone();
                        form::set_text(&c, &m.plain(), window, cx);
                    }
                }
            }
        }));
        self.open_form(form, window, cx);
    }

    pub fn edit_lease(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(l) = self.db.lease(&id).cloned() else { return };
        let fields = vec![
            form::select("unit", "Unit", self.unit_opts(false), &l.unit_id, window, cx).required(),
            form::text("occupants", "Other occupants (household)", &l.occupants, window, cx),
            form::date("start", "Start", Some(l.start), window, cx).required().half(),
            form::date("end", "End", l.end, window, cx).half().hint("Blank = month-to-month"),
            form::money("rent", "Monthly rent (future months)", Some(l.rent), window, cx).required().half(),
            form::money("deposit", "Deposit required", Some(l.deposit), window, cx).half(),
        ];
        self.open_form(
            FormModal::new("Edit lease", "Save lease", fields, Rc::new(move |ws, v, _, cx| {
                let start = v.date("start").ok_or("Enter the start date.")?;
                let end = v.date("end");
                if end.is_some_and(|e| e < start) {
                    return Err("End must be after start.".into());
                }
                let unit = v.str("unit");
                if let Some(c) = ws.db.lease_conflict(&unit, start, end, Some(&id)) {
                    return Err(format!("Overlaps the lease of {}.", ws.db.tenant_name(&c.tenant_id)));
                }
                let id = id.clone();
                ws.try_commit(cx, |db| {
                    if let Some(l) = db.leases.iter_mut().find(|l| l.id == id) {
                        l.unit_id = unit;
                        l.start = start;
                        l.end = end;
                        l.rent = v.money("rent");
                        l.deposit = v.money("deposit");
                        l.occupants = v.str("occupants");
                    }
                    db.post_rent(today());
                    Ok(())
                })?;
                ws.toast("Lease updated", cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn renew_lease(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(l) = self.db.lease(&id).cloned() else { return };
        let bps = self.db.settings.renewal_bps;
        let new_end = l.end.map(|e| add_years(e, 1));
        let new_rent = l.rent + l.rent.bps(bps);
        let fields = vec![
            form::date("end", "New end date", new_end, window, cx).required().half(),
            form::money("rent", &format!("New monthly rent (+{})", pct(bps)), Some(new_rent), window, cx).required().half(),
        ];
        let name = self.db.tenant_name(&l.tenant_id);
        self.open_form(
            FormModal::new(format!("Renew {name}"), "Renew lease", fields, Rc::new(move |ws, v, _, cx| {
                let end = v.date("end").ok_or("Enter the new end date.")?;
                if end <= l.end.unwrap_or_else(today) {
                    return Err("The new end date must be later than the current one.".into());
                }
                let id = id.clone();
                ws.try_commit(cx, |db| {
                    if let Some(l) = db.leases.iter_mut().find(|l| l.id == id) {
                        l.end = Some(end);
                        l.rent = v.money("rent");
                    }
                    Ok(())
                })?;
                ws.toast("Lease renewed", cx);
                Ok(())
            }))
            .subtitle(format!("Currently {} until {}.", self.money(l.rent), fmt_opt(l.end))),
            window,
            cx,
        );
    }

    pub fn delete_lease(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm(
            "Delete lease",
            "This deletes the lease and its full transaction history. To keep history, use Move out instead.",
            "Delete lease",
            true,
            move |ws, window, cx| {
                let id = id.clone();
                if ws.commit("Lease deleted", cx, |db| {
                    db.delete_lease(&id);
                    Ok(())
                })
                .is_some()
                {
                    if matches!(ws.route, Route::Resident(_) | Route::MoveOut(_)) {
                        ws.go(Route::Residents, window, cx);
                    }
                }
            },
            cx,
        );
    }

    pub fn edit_tenant(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.db.tenant(&id).cloned() else { return };
        let fields = vec![
            form::text("name", "Name", &t.name, window, cx).required(),
            form::text("phone", "Phone", &t.phone, window, cx).half(),
            form::text("email", "Email", &t.email, window, cx).half(),
            form::text("forwarding", "Forwarding address", &t.forwarding_address, window, cx),
            form::area("notes", "Notes", &t.notes, window, cx),
        ];
        self.open_form(
            FormModal::new("Edit resident", "Save", fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                ws.try_commit(cx, |db| {
                    if let Some(t) = db.tenants.iter_mut().find(|t| t.id == id) {
                        t.name = v.str("name");
                        t.phone = v.str("phone");
                        t.email = v.str("email");
                        t.forwarding_address = v.str("forwarding");
                        t.notes = v.str("notes");
                    }
                    Ok(())
                })?;
                ws.toast("Resident saved", cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    // ---------- properties & units ----------

    pub fn new_property(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.property_form(None, window, cx);
    }

    pub fn property_form(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let p = id.as_ref().and_then(|id| self.db.property(id)).cloned().unwrap_or_default();
        let fields = vec![
            form::text("name", "Property name", &p.name, window, cx).required(),
            form::text("address", "Address", &p.address, window, cx),
            form::select("kind", "Type", opts(PROPERTY_TYPES.map(|t| (t, t))), if p.kind.is_empty() { "Multifamily" } else { &p.kind }, window, cx).half(),
            form::select("owner", "Owner", self.owner_opts(), p.owner_id.as_deref().unwrap_or(""), window, cx).half(),
        ];
        let title = if id.is_some() { "Edit property" } else { "Add property" };
        self.open_form(
            FormModal::new(title, if id.is_some() { "Save" } else { "Add property" }, fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                ws.try_commit(cx, |db| {
                    match id.as_ref().and_then(|id| db.properties.iter_mut().find(|p| &p.id == id)) {
                        Some(p) => {
                            p.name = v.str("name");
                            p.address = v.str("address");
                            p.kind = v.str("kind");
                            p.owner_id = v.opt("owner");
                        }
                        None => db.properties.push(Property { id: new_id(), name: v.str("name"), address: v.str("address"), kind: v.str("kind"), owner_id: v.opt("owner") }),
                    }
                    Ok(())
                })?;
                ws.toast(if id.is_some() { "Property saved" } else { "Property added. Now add its units." }, cx);
                Ok(())
            }))
            .subtitle("Link an owner to include this property on their monthly statement."),
            window,
            cx,
        );
    }

    pub fn delete_property(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete property", "This cannot be undone.", "Delete", true, move |ws, _, cx| {
            let id = id.clone();
            ws.commit("Property deleted", cx, |db| db.delete_property(&id));
        }, cx);
    }

    pub fn unit_form(&mut self, id: Option<Id>, property: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        if self.db.properties.is_empty() {
            self.toast_err("Add a property first", cx);
            return;
        }
        let u = id.as_ref().and_then(|id| self.db.unit(id)).cloned().unwrap_or_default();
        let prop = property.or_else(|| (!u.property_id.is_empty()).then(|| u.property_id.clone())).unwrap_or_else(|| self.db.properties[0].id.clone());
        let fields = vec![
            form::select("property", "Property", self.property_opts(), &prop, window, cx).required(),
            form::text("label", "Unit # / name", &u.label, window, cx).required(),
            form::number("beds", "Beds", u.beds, window, cx).half(),
            form::number("baths", "Baths", u.baths, window, cx).half(),
            form::number("sqft", "Sq ft", u.sqft.map(|s| s as f64), window, cx).half(),
            form::money("market", "Market rent", id.is_some().then_some(u.market_rent), window, cx).half(),
        ];
        let title = if id.is_some() { "Edit unit" } else { "Add unit" };
        self.open_form(
            FormModal::new(title, if id.is_some() { "Save" } else { "Add unit" }, fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                let label = v.str("label");
                let property = v.str("property");
                if ws.db.units.iter().any(|x| x.property_id == property && x.label.eq_ignore_ascii_case(&label) && Some(&x.id) != id.as_ref()) {
                    return Err(format!("Unit {label} already exists at this property."));
                }
                ws.try_commit(cx, |db| {
                    let fill = |u: &mut Unit| {
                        u.property_id = property.clone();
                        u.label = label.clone();
                        u.beds = v.num("beds");
                        u.baths = v.num("baths");
                        u.sqft = v.num("sqft").map(|x| x as u32);
                        u.market_rent = v.money("market");
                    };
                    match id.as_ref().and_then(|id| db.units.iter_mut().find(|u| &u.id == id)) {
                        Some(u) => fill(u),
                        None => {
                            let mut u = Unit { id: new_id(), ..Default::default() };
                            fill(&mut u);
                            db.units.push(u);
                        }
                    }
                    Ok(())
                })?;
                ws.toast(if id.is_some() { "Unit saved" } else { "Unit added" }, cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn delete_unit(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.db.leases.iter().any(|l| l.unit_id == id) {
            self.toast_err("This unit has lease history, so it can't be deleted.", cx);
            return;
        }
        self.confirm("Delete unit", "Deletes the unit with its work orders and inspections. This cannot be undone.", "Delete", true, move |ws, window, cx| {
            let id = id.clone();
            if ws.commit("Unit deleted", cx, |db| db.delete_unit(&id)).is_some() && matches!(ws.route, Route::Unit(_)) {
                ws.go(Route::Properties, window, cx);
            }
        }, cx);
    }

    pub fn set_readiness(&mut self, unit: Id, r: Readiness, cx: &mut Context<Self>) {
        self.commit(format!("Unit marked {}", r.label().to_lowercase()), cx, |db| {
            if let Some(u) = db.units.iter_mut().find(|u| u.id == unit) {
                u.readiness = r;
            }
            Ok(())
        });
    }

    // ---------- work orders ----------

    pub fn new_work_order(&mut self, unit: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        self.work_order_form(None, unit, false, window, cx);
    }

    pub fn edit_work_order(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        self.work_order_form(Some(id), None, false, window, cx);
    }

    pub fn work_order_form(&mut self, id: Option<Id>, unit: Option<Id>, turnover: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.db.units.is_empty() {
            self.toast_err("Add a unit first", cx);
            return;
        }
        let w = id.as_ref().and_then(|id| self.db.work_order(id)).cloned();
        let unit_id = w.as_ref().map(|w| w.unit_id.clone()).or(unit).unwrap_or_else(|| self.db.units[0].id.clone());
        let fields = vec![
            form::text("title", "Issue", w.as_ref().map(|w| w.title.as_str()).unwrap_or(""), window, cx).required(),
            form::select("unit", "Unit", self.unit_opts(false), &unit_id, window, cx).required(),
            form::select("priority", "Priority", opts(Priority::ALL.map(|p| (p.key(), p.label()))), w.as_ref().map(|w| w.priority.key()).unwrap_or("normal"), window, cx).half(),
            form::select("status", "Status", opts(WoStatus::ALL.map(|p| (p.key(), p.label()))), w.as_ref().map(|w| w.status.key()).unwrap_or("open"), window, cx).half(),
            form::select("vendor", "Vendor", self.vendor_opts(true), w.as_ref().and_then(|w| w.vendor_id.as_deref()).unwrap_or(""), window, cx),
            form::date("opened", "Opened", Some(w.as_ref().map(|w| w.opened).unwrap_or_else(today)), window, cx).required().half(),
            form::money("cost", "Cost", w.as_ref().and_then(|w| w.cost), window, cx).half(),
            form::area("notes", "Notes", w.as_ref().map(|w| w.notes.as_str()).unwrap_or(""), window, cx),
        ];
        let title = if id.is_some() { "Edit work order" } else if turnover { "New make-ready task" } else { "New work order" };
        self.open_form(
            FormModal::new(title, if id.is_some() { "Save" } else { "Create work order" }, fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                let status = WoStatus::from_key(&v.str("status"));
                ws.try_commit(cx, |db| {
                    let mut w = match id.as_ref().and_then(|id| db.work_order(id)) {
                        Some(w) => w.clone(),
                        None => WorkOrder {
                            id: new_id(),
                            title: String::new(),
                            unit_id: String::new(),
                            priority: Priority::Normal,
                            status: WoStatus::Open,
                            vendor_id: None,
                            opened: today(),
                            closed: None,
                            cost: None,
                            notes: String::new(),
                            turnover,
                        },
                    };
                    let was_done = w.status == WoStatus::Completed;
                    w.title = v.str("title");
                    w.unit_id = v.str("unit");
                    w.priority = Priority::from_key(&v.str("priority"));
                    w.status = status;
                    w.vendor_id = v.opt("vendor");
                    w.opened = v.date("opened").unwrap_or_else(today);
                    w.cost = v.opt("cost").map(|_| v.money("cost"));
                    w.notes = v.str("notes");
                    w.closed = match (status == WoStatus::Completed, was_done) {
                        (true, false) => Some(today()),
                        (true, true) => w.closed,
                        _ => None,
                    };
                    match db.work_orders.iter_mut().find(|x| x.id == w.id) {
                        Some(x) => *x = w,
                        None => db.work_orders.push(w),
                    }
                    Ok(())
                })?;
                ws.toast(if id.is_some() { "Work order saved" } else { "Work order created" }, cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn complete_work_order(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(w) = self.db.work_order(&id).cloned() else { return };
        let fields = vec![
            form::select("vendor", "Vendor", self.vendor_opts(true), w.vendor_id.as_deref().unwrap_or(""), window, cx),
            form::money("cost", "Final cost", w.cost, window, cx).half(),
            form::date("closed", "Completed on", Some(today()), window, cx).required().half(),
            form::select("bill", "Vendor invoice", opts([("yes", "Create an unpaid bill for this cost"), ("no", "No bill (already paid or no charge)")]), "yes", window, cx),
            form::text("invoice", "Invoice #", "", window, cx),
        ];
        self.open_form(
            FormModal::new(format!("Complete: {}", w.title), "Mark complete", fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                let cost = v.opt("cost").map(|_| v.money("cost"));
                let vendor = v.opt("vendor");
                let closed = v.date("closed").unwrap_or_else(today);
                let make_bill = v.str("bill") == "yes" && cost.is_some_and(|c| c.is_positive());
                if make_bill && vendor.is_none() {
                    return Err("Choose the vendor to create a bill.".into());
                }
                let mut ready_unit = None;
                ws.try_commit(cx, |db| {
                    let Some(w) = db.work_orders.iter_mut().find(|w| w.id == id) else { return Err("Work order not found.".into()) };
                    w.status = WoStatus::Completed;
                    w.closed = Some(closed);
                    w.cost = cost;
                    w.vendor_id = vendor.clone();
                    let w = w.clone();
                    if make_bill {
                        let property_id = db.unit(&w.unit_id).map(|u| u.property_id.clone()).unwrap_or_default();
                        db.bills.push(Bill {
                            id: new_id(),
                            vendor_id: vendor.clone().unwrap_or_default(),
                            property_id,
                            unit_id: Some(w.unit_id.clone()),
                            work_order_id: Some(w.id.clone()),
                            date: closed,
                            due: add_days(closed, 30),
                            amount: cost.unwrap_or_default(),
                            memo: w.title.clone(),
                            invoice_no: v.str("invoice"),
                        });
                    }
                    if w.turnover && db.open_turnover_work(&w.unit_id) == 0 && db.active_lease_for_unit(&w.unit_id, today()).is_none() {
                        if let Some(u) = db.units.iter_mut().find(|u| u.id == w.unit_id) {
                            u.readiness = Readiness::Ready;
                            ready_unit = Some(db.unit_label(&w.unit_id));
                        }
                    }
                    Ok(())
                })?;
                match ready_unit {
                    Some(u) => ws.toast(format!("Make-ready finished: {u} is ready to rent"), cx),
                    None => ws.toast(if make_bill { "Completed. Vendor bill added to Bills." } else { "Work order completed" }, cx),
                }
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn delete_work_order(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete work order", "This cannot be undone.", "Delete", true, move |ws, _, cx| {
            let id = id.clone();
            ws.commit("Work order deleted", cx, |db| {
                db.work_orders.retain(|w| w.id != id);
                Ok(())
            });
        }, cx);
    }

    // ---------- vendors & bills ----------

    pub fn new_vendor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.vendor_form(None, window, cx);
    }

    pub fn vendor_form(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let v0 = id.as_ref().and_then(|id| self.db.vendor(id)).cloned().unwrap_or_default();
        let fields = vec![
            form::text("name", "Company / name", &v0.name, window, cx).required(),
            form::text("trade", "Trade", &v0.trade, window, cx).half(),
            form::text("phone", "Phone", &v0.phone, window, cx).half(),
            form::text("email", "Email", &v0.email, window, cx),
            form::area("notes", "Notes (insurance, W-9, rates)", &v0.notes, window, cx),
        ];
        self.open_form(
            FormModal::new(if id.is_some() { "Edit vendor" } else { "Add vendor" }, "Save vendor", fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                ws.try_commit(cx, |db| {
                    let fill = |x: &mut Vendor| {
                        x.name = v.str("name");
                        x.trade = v.str("trade");
                        x.phone = v.str("phone");
                        x.email = v.str("email");
                        x.notes = v.str("notes");
                    };
                    match id.as_ref().and_then(|id| db.vendors.iter_mut().find(|x| &x.id == id)) {
                        Some(x) => fill(x),
                        None => {
                            let mut x = Vendor { id: new_id(), ..Default::default() };
                            fill(&mut x);
                            db.vendors.push(x);
                        }
                    }
                    Ok(())
                })?;
                ws.toast("Vendor saved", cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn delete_vendor(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete vendor", "Work orders keep their history but lose the vendor link.", "Delete", true, move |ws, _, cx| {
            let id = id.clone();
            ws.commit("Vendor deleted", cx, |db| db.delete_vendor(&id));
        }, cx);
    }

    pub fn new_bill(&mut self, vendor: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        self.bill_form(None, vendor, window, cx);
    }

    pub fn bill_form(&mut self, id: Option<Id>, vendor: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        if self.db.vendors.is_empty() || self.db.properties.is_empty() {
            self.toast_err("Add a vendor and a property first", cx);
            return;
        }
        let b = id.as_ref().and_then(|id| self.db.bill(id)).cloned();
        let vendor = b.as_ref().map(|b| b.vendor_id.clone()).or(vendor).unwrap_or_else(|| self.db.vendors[0].id.clone());
        let prop = b.as_ref().map(|b| b.property_id.clone()).or_else(|| self.scope.clone()).unwrap_or_else(|| self.db.properties[0].id.clone());
        let date = b.as_ref().map(|b| b.date).unwrap_or_else(today);
        let fields = vec![
            form::select("vendor", "Vendor", self.vendor_opts(false), &vendor, window, cx).required(),
            form::select("property", "Property (charged to its owner)", self.property_opts(), &prop, window, cx).required(),
            form::text("memo", "What it's for", b.as_ref().map(|b| b.memo.as_str()).unwrap_or(""), window, cx).required(),
            form::text("invoice", "Invoice #", b.as_ref().map(|b| b.invoice_no.as_str()).unwrap_or(""), window, cx).half(),
            form::money("amount", "Amount", b.as_ref().map(|b| b.amount), window, cx).required().half(),
            form::date("date", "Bill date", Some(date), window, cx).required().half(),
            form::date("due", "Due date", Some(b.as_ref().map(|b| b.due).unwrap_or_else(|| add_days(date, 30))), window, cx).required().half(),
        ];
        self.open_form(
            FormModal::new(if id.is_some() { "Edit bill" } else { "New vendor bill" }, "Save bill", fields, Rc::new(move |ws, v, _, cx| {
                let amount = v.money("amount");
                if !amount.is_positive() {
                    return Err("Amount must be greater than zero.".into());
                }
                let id = id.clone();
                if let Some(bid) = &id {
                    if ws.db.bill_paid(bid) > amount {
                        return Err("The amount is less than what has already been paid.".into());
                    }
                }
                ws.try_commit(cx, |db| {
                    let date = v.date("date").unwrap_or_else(today);
                    let due = v.date("due").unwrap_or(date);
                    match id.as_ref().and_then(|id| db.bills.iter_mut().find(|b| &b.id == id)) {
                        Some(b) => {
                            b.vendor_id = v.str("vendor");
                            b.property_id = v.str("property");
                            b.memo = v.str("memo");
                            b.invoice_no = v.str("invoice");
                            b.amount = amount;
                            b.date = date;
                            b.due = due;
                        }
                        None => db.bills.push(Bill {
                            id: new_id(),
                            vendor_id: v.str("vendor"),
                            property_id: v.str("property"),
                            unit_id: None,
                            work_order_id: None,
                            date,
                            due,
                            amount,
                            memo: v.str("memo"),
                            invoice_no: v.str("invoice"),
                        }),
                    }
                    Ok(())
                })?;
                ws.vendors_bills = true;
                ws.toast("Bill saved", cx);
                Ok(())
            }))
            .subtitle("Bills are paid from the owner's funds and appear on their statement when paid."),
            window,
            cx,
        );
    }

    pub fn pay_bill(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.db.bill(&id).cloned() else { return };
        let remaining = b.amount - self.db.bill_paid(&id);
        let mut fields = vec![
            form::money("amount", "Amount paid", Some(remaining), window, cx).required().half(),
            form::date("date", "Paid on", Some(today()), window, cx).required().half(),
            form::select("method", "Method", opts(METHODS), "Check", window, cx).half(),
            form::text("reference", "Check # / reference", "", window, cx).half(),
        ];
        fields.extend(self.bank_field("bank", "Paid from account", window, cx));
        let vendor = self.db.vendor_name(Some(&b.vendor_id));
        self.open_form(
            FormModal::new(format!("Pay {vendor}"), "Record payment", fields, Rc::new(move |ws, v, _, cx| {
                let amount = v.money("amount");
                let id = id.clone();
                ws.try_commit(cx, |db| db.pay_bill(&id, v.date("date").unwrap_or_else(today), amount, v.str("method"), v.str("reference"), v.opt("bank")))?;
                ws.toast(format!("Paid {}", ws.money(amount)), cx);
                Ok(())
            }))
            .subtitle(format!("{} · {} remaining of {}", b.memo, self.money(remaining), self.money(b.amount))),
            window,
            cx,
        );
    }

    pub fn delete_bill(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete bill", "Deletes the bill and any payments recorded against it.", "Delete", true, move |ws, _, cx| {
            let id = id.clone();
            ws.commit("Bill deleted", cx, |db| db.delete_bill(&id));
        }, cx);
    }

    // ---------- owners ----------

    pub fn new_owner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.owner_form(None, window, cx);
    }

    pub fn owner_form(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let o = id.as_ref().and_then(|id| self.db.owner(id)).cloned().unwrap_or_default();
        let default_fee = pct(self.db.settings.mgmt_fee_bps);
        let fee = o.mgmt_fee_bps.map(|b| (b as f64 / 100.0).to_string()).unwrap_or_default();
        let mut fields = vec![
            form::text("name", "Owner / entity name", &o.name, window, cx).required(),
            form::text("email", "Email", &o.email, window, cx).half(),
            form::text("phone", "Phone", &o.phone, window, cx).half(),
            form::text("address", "Mailing address", &o.address, window, cx),
            form::text("fee", "Management fee %", &fee, window, cx).half().hint(format!("Blank uses the firm default ({default_fee})")),
            form::money("reserve", "Operating reserve", Some(o.reserve), window, cx).half().hint("Held back from each payout"),
        ];
        let props: Vec<Opt> = self.db.properties.iter().map(|p| Opt { value: p.id.clone().into(), label: p.name.clone().into() }).collect();
        if id.is_none() && !props.is_empty() {
            let mut list = vec![Opt { value: "".into(), label: "— Link later —".into() }];
            list.extend(props);
            fields.push(form::select("property", "Link a property now", list, "", window, cx));
        }
        fields.push(form::area("notes", "Notes", &o.notes, window, cx));
        self.open_form(
            FormModal::new(if id.is_some() { "Edit owner" } else { "Add owner" }, "Save owner", fields, Rc::new(move |ws, v, _, cx| {
                let fee = match v.opt("fee") {
                    None => None,
                    Some(s) => {
                        let x: f64 = s.trim_end_matches('%').trim().parse().map_err(|_| "Management fee must be a percentage like 8 or 7.5.")?;
                        if !(0.0..=100.0).contains(&x) {
                            return Err("Management fee must be between 0 and 100%.".into());
                        }
                        Some((x * 100.0).round() as u32)
                    }
                };
                let id = id.clone();
                let new_id_val = new_id();
                ws.try_commit(cx, |db| {
                    let oid = id.clone().unwrap_or_else(|| new_id_val.clone());
                    let fill = |o: &mut Owner| {
                        o.name = v.str("name");
                        o.email = v.str("email");
                        o.phone = v.str("phone");
                        o.address = v.str("address");
                        o.mgmt_fee_bps = fee;
                        o.reserve = v.money("reserve");
                        o.notes = v.str("notes");
                    };
                    match db.owners.iter_mut().find(|o| o.id == oid) {
                        Some(o) => fill(o),
                        None => {
                            let mut o = Owner { id: oid.clone(), ..Default::default() };
                            fill(&mut o);
                            db.owners.push(o);
                        }
                    }
                    if let Some(pid) = v.opt("property") {
                        if let Some(p) = db.properties.iter_mut().find(|p| p.id == pid) {
                            p.owner_id = Some(oid);
                        }
                    }
                    Ok(())
                })?;
                ws.toast("Owner saved", cx);
                Ok(())
            })),
            window,
            cx,
        );
    }

    pub fn delete_owner(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete owner", "Their properties stay, without an owner.", "Delete", true, move |ws, window, cx| {
            let id = id.clone();
            if ws.commit("Owner deleted", cx, |db| db.delete_owner(&id)).is_some() {
                ws.go(Route::Owners, window, cx);
            }
        }, cx);
    }

    pub fn post_fee(&mut self, owner: Id, period: String, cx: &mut Context<Self>) {
        let st = self.db.owner_statement(&owner, &period);
        if !st.fee_due.is_positive() {
            self.toast("No management fee is due for this month", cx);
            return;
        }
        let fee = st.fee_due;
        self.confirm(
            "Post management fee",
            format!("Post a {} management fee ({} of {} collected in {})? It is deducted from the owner's balance.", self.money(fee), pct(st.fee_rate_bps), self.money(st.income), fmt_period(&period)),
            "Post fee",
            false,
            move |ws, _, cx| {
                let (owner, period) = (owner.clone(), period.clone());
                let rate = pct(ws.db.owner_fee_bps(&owner));
                let bank = ws.db.default_bank_id();
                ws.commit("Management fee posted", cx, |db| {
                    db.owner_entries.push(OwnerEntry {
                        id: new_id(),
                        owner_id: owner,
                        kind: OwnerEntryKind::ManagementFee,
                        date: period_end(&period).min(today()),
                        amount: fee,
                        memo: format!("{rate} of collections"),
                        period: Some(period),
                        method: "Transfer".into(),
                        bank_account_id: bank,
                        cleared: None,
                    });
                    Ok(())
                });
            },
            cx,
        );
    }

    pub fn owner_entry_form(&mut self, owner: Id, kind: OwnerEntryKind, suggested: Money, window: &mut Window, cx: &mut Context<Self>) {
        let period = self.owner_period.clone();
        let date = period_end(&period).min(today());
        let mut fields = vec![
            form::money("amount", "Amount", Some(suggested), window, cx).required().half(),
            form::date("date", "Date", Some(date), window, cx).required().half(),
            form::select("method", "Method", opts(METHODS), "ACH", window, cx).half(),
            form::text("memo", "Memo", &if kind == OwnerEntryKind::Payout { format!("Distribution — {}", fmt_period(&period)) } else { String::new() }, window, cx).half(),
        ];
        fields.extend(self.bank_field("bank", "Bank account", window, cx));
        let title = match kind {
            OwnerEntryKind::Payout => "Record owner payout",
            OwnerEntryKind::Contribution => "Record owner contribution",
            _ => "Owner adjustment",
        };
        let name = self.db.owner(&owner).map(|o| o.name.clone()).unwrap_or_default();
        self.open_form(
            FormModal::new(title, "Record", fields, Rc::new(move |ws, v, _, cx| {
                let amount = v.money("amount");
                if !amount.is_positive() {
                    return Err("Amount must be greater than zero.".into());
                }
                let owner = owner.clone();
                let bank = v.opt("bank").or_else(|| ws.db.default_bank_id());
                ws.try_commit(cx, |db| {
                    db.owner_entries.push(OwnerEntry {
                        id: new_id(),
                        owner_id: owner,
                        kind,
                        date: v.date("date").unwrap_or_else(today),
                        amount,
                        memo: v.str("memo"),
                        period: None,
                        method: v.str("method"),
                        bank_account_id: bank,
                        cleared: None,
                    });
                    Ok(())
                })?;
                ws.toast(format!("{} of {} recorded", kind.label(), ws.money(amount)), cx);
                Ok(())
            }))
            .subtitle(name),
            window,
            cx,
        );
    }

    // ---------- banking ----------

    pub fn bank_form(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let b = id.as_ref().and_then(|id| self.db.bank_account(id)).cloned();
        let fields = vec![
            form::text("name", "Account name", b.as_ref().map(|b| b.name.as_str()).unwrap_or("Operating"), window, cx).required(),
            form::text("institution", "Bank", b.as_ref().map(|b| b.institution.as_str()).unwrap_or(""), window, cx).half(),
            form::text("last4", "Last 4 digits", b.as_ref().map(|b| b.last4.as_str()).unwrap_or(""), window, cx).half(),
            form::money("opening", "Opening balance", Some(b.as_ref().map(|b| b.opening_balance).unwrap_or_default()), window, cx).half(),
            form::date("as_of", "Balance as of", Some(b.as_ref().map(|b| b.opening_date).unwrap_or_else(today)), window, cx).required().half(),
        ];
        self.open_form(
            FormModal::new(if id.is_some() { "Edit bank account" } else { "Add bank account" }, "Save account", fields, Rc::new(move |ws, v, _, cx| {
                let id = id.clone();
                let new = new_id();
                ws.try_commit(cx, |db| {
                    let date = v.date("as_of").unwrap_or_else(today);
                    match id.as_ref().and_then(|id| db.bank_accounts.iter_mut().find(|b| &b.id == id)) {
                        Some(b) => {
                            b.name = v.str("name");
                            b.institution = v.str("institution");
                            b.last4 = v.str("last4");
                            b.opening_balance = v.money("opening");
                            b.opening_date = date;
                        }
                        None => db.bank_accounts.push(BankAccount {
                            id: new.clone(),
                            name: v.str("name"),
                            institution: v.str("institution"),
                            last4: v.str("last4"),
                            opening_balance: v.money("opening"),
                            opening_date: date,
                        }),
                    }
                    Ok(())
                })?;
                if id.is_none() {
                    ws.bank_account = Some(new);
                }
                ws.toast("Bank account saved", cx);
                Ok(())
            }))
            .subtitle("The opening balance should match the bank statement on that date."),
            window,
            cx,
        );
    }

    // ---------- files & inspections ----------

    pub fn attach_files(&mut self, link: LinkKind, link_id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Attach".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let _ = this.update(cx, |ws, cx| {
                let mut added = Vec::new();
                for p in paths {
                    match ws.store.import_attachment(&p) {
                        Ok((name, file)) => added.push(Attachment { id: new_id(), link, link_id: link_id.clone(), name, file, added: today() }),
                        Err(e) => ws.toast_err(e, cx),
                    }
                }
                let n = added.len();
                if n > 0 {
                    ws.commit(format!("{n} file(s) attached"), cx, |db| {
                        db.attachments.extend(added);
                        Ok(())
                    });
                }
            });
        })
        .detach();
    }

    pub fn open_attachment(&mut self, file: String, cx: &mut Context<Self>) {
        let path = self.store.attachment_path(&file);
        if path.exists() {
            cx.open_url(&format!("file://{}", path.display()));
        } else {
            self.toast_err("That file is missing from the data folder.", cx);
        }
    }

    pub fn remove_attachment(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Remove file", "Remove this file from the record? The copy in the data folder is deleted.", "Remove", true, move |ws, _, cx| {
            let id = id.clone();
            let file = ws.db.attachments.iter().find(|a| a.id == id).map(|a| a.file.clone());
            if ws.commit("File removed", cx, |db| {
                db.attachments.retain(|a| a.id != id);
                Ok(())
            })
            .is_some()
            {
                if let Some(f) = file {
                    let _ = std::fs::remove_file(ws.store.attachment_path(&f));
                }
            }
        }, cx);
    }

    pub fn open_inspection(&mut self, unit: Id, lease: Option<Id>, kind: InspectionKind, move_out: Option<Id>, existing: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let ex = existing.as_ref().and_then(|id| self.db.inspection(id)).cloned();
        let date_value = iso(ex.as_ref().map(|i| i.date).unwrap_or_else(today));
        let date = cx.new(|cx| InputState::new(window, cx).default_value(date_value));
        let notes_value = ex.as_ref().map(|i| i.notes.clone()).unwrap_or_default();
        let notes = cx.new(|cx| InputState::new(window, cx).placeholder("Keys returned, meter readings, general notes").default_value(notes_value));
        let items: Vec<InspectionItem> = match &ex {
            Some(i) => i.items.clone(),
            None => INSPECTION_AREAS.iter().map(|a| InspectionItem { area: (*a).into(), ..Default::default() }).collect(),
        };
        let rows = items
            .into_iter()
            .map(|it| {
                let n = it.notes.clone();
                let state = cx.new(|cx| InputState::new(window, cx).placeholder("Notes").default_value(n));
                (it.area, it.condition, state)
            })
            .collect();
        self.modal = Some(Modal::Inspection(InspectionEditor {
            id: existing,
            unit_id: unit,
            lease_id: lease,
            move_out_id: move_out,
            kind: ex.map(|i| i.kind).unwrap_or(kind),
            date,
            rows,
            notes,
            photos: vec![],
            error: None,
        }));
        cx.notify();
    }

    fn pick_inspection_photos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Add photos".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let _ = this.update(cx, |ws, cx| {
                if let Some(Modal::Inspection(ed)) = &mut ws.modal {
                    ed.photos.extend(paths);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_inspection(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Inspection(ed)) = &self.modal else { return };
        let Some(date) = parse_date(&ed.date.read(cx).value()) else {
            if let Some(Modal::Inspection(ed)) = &mut self.modal {
                ed.error = Some("Enter the inspection date.".into());
            }
            cx.notify();
            return;
        };
        let items: Vec<InspectionItem> = ed.rows.iter().map(|(area, c, n)| InspectionItem { area: area.clone(), condition: *c, notes: n.read(cx).value().to_string() }).collect();
        let insp_id = ed.id.clone().unwrap_or_else(new_id);
        let inspection = Inspection { id: insp_id.clone(), unit_id: ed.unit_id.clone(), lease_id: ed.lease_id.clone(), kind: ed.kind, date, items, notes: ed.notes.read(cx).value().to_string() };
        let move_out = ed.move_out_id.clone();
        let photos = ed.photos.clone();
        let mut attachments = Vec::new();
        for p in &photos {
            match self.store.import_attachment(p) {
                Ok((name, file)) => attachments.push(Attachment { id: new_id(), link: LinkKind::Inspection, link_id: insp_id.clone(), name, file, added: today() }),
                Err(e) => self.toast_err(e, cx),
            }
        }
        let res = self.try_commit(cx, |db| {
            match db.inspections.iter_mut().find(|i| i.id == inspection.id) {
                Some(i) => *i = inspection,
                None => db.inspections.push(inspection),
            }
            if let Some(m) = move_out.and_then(|m| db.move_outs.iter_mut().find(|x| x.id == m)) {
                m.inspection_id = Some(insp_id.clone());
            }
            db.attachments.extend(attachments);
            Ok(())
        });
        match res {
            Ok(()) => {
                self.modal = None;
                self.toast("Inspection saved", cx);
            }
            Err(e) => {
                if let Some(Modal::Inspection(ed)) = &mut self.modal {
                    ed.error = Some(e);
                }
            }
        }
        cx.notify();
    }

    pub fn render_inspection_editor(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(Modal::Inspection(ed)) = &self.modal else { return div().into_any_element() };
        let title = format!("{} inspection", ed.kind.label());
        let sub = self.db.unit_label(&ed.unit_id);
        let mut rows = div().flex().flex_col();
        for (i, (area, cond, notes)) in ed.rows.iter().enumerate() {
            let mut seg = div().flex().gap(px(4.));
            for c in Condition::ALL {
                let active = *cond == c;
                let tone = match c {
                    Condition::Good => Tone::Good,
                    Condition::Fair => Tone::Warn,
                    Condition::Damaged => Tone::Bad,
                };
                let (bg, fg) = tone.colors();
                seg = seg.child(
                    div()
                        .id(SharedString::from(format!("cond-{i}-{}", c.label())))
                        .px(px(9.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .text_size(px(12.))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if active { fg } else { p.line })
                        .bg(if active { bg } else { p.surface })
                        .text_color(if active { fg } else { p.muted })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if let Some(Modal::Inspection(ed)) = &mut ws.modal {
                                ed.rows[i].1 = c;
                            }
                            cx.notify();
                        }))
                        .child(c.label()),
                );
            }
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .py(px(7.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().w(px(170.)).flex_shrink_0().text_size(px(13.)).child(area.clone()))
                    .child(seg)
                    .child(div().flex_1().child(Input::new(notes).small())),
            );
        }
        let photo_names: Vec<String> = ed.photos.iter().filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from)).collect();
        let error = ed.error.clone().map(SharedString::from);
        let date = ed.date.clone();
        let notes = ed.notes.clone();
        div()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .child(self.modal_head(title.into(), Some(sub.into()), cx))
            .child(
                div()
                    .id("insp-body")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(22.))
                    .py(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(div().flex().gap(px(12.)).child(div().w(px(200.)).flex().flex_col().gap(px(5.)).child(small_caps("Date")).child(Input::new(&date))).child(div().flex_1().flex().flex_col().gap(px(5.)).child(small_caps("General notes")).child(Input::new(&notes))))
                    .child(rows)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(Button::new("insp-photos").small().outline().icon(IconName::Camera).label("Add photos…").on_click(cx.listener(|ws, _, window, cx| ws.pick_inspection_photos(window, cx))))
                            .child(muted(if photo_names.is_empty() { "Photos are copied into the data folder and included in backups.".to_string() } else { format!("{} photo(s): {}", photo_names.len(), photo_names.join(", ")) }).text_size(px(12.))),
                    ),
            )
            .child(
                self.modal_foot(
                    error,
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(Button::new("insp-cancel").label("Cancel").on_click(cx.listener(|ws, _, _, cx| ws.close_modal(cx))))
                        .child(Button::new("insp-save").primary().label("Save inspection").on_click(cx.listener(|ws, _, _, cx| ws.save_inspection(cx)))),
                ),
            )
            .into_any_element()
    }

    pub fn delete_inspection(&mut self, id: Id, cx: &mut Context<Self>) {
        self.confirm("Delete inspection", "Deletes the inspection and its photos.", "Delete", true, move |ws, _, cx| {
            let id = id.clone();
            ws.commit("Inspection deleted", cx, |db| {
                db.inspections.retain(|i| i.id != id);
                db.attachments.retain(|a| !(a.link == LinkKind::Inspection && a.link_id == id));
                for m in db.move_outs.iter_mut() {
                    if m.inspection_id.as_deref() == Some(&id) {
                        m.inspection_id = None;
                    }
                }
                Ok(())
            });
        }, cx);
    }

    // ---------- receipts ----------

    pub fn render_receipt(&mut self, id: Id, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(pay) = self.db.payments.iter().find(|x| x.id == id).cloned() else { return div().into_any_element() };
        let lease = self.db.lease(&pay.lease_id).cloned();
        let tenant = lease.as_ref().map(|l| self.db.tenant_name(&l.tenant_id)).unwrap_or_default();
        let unit = lease.as_ref().map(|l| self.db.unit_label(&l.unit_id)).unwrap_or_default();
        let balance = lease.as_ref().map(|l| self.db.statement(&l.id).iter().find(|r| r.id == pay.id).map(|r| r.balance).unwrap_or_else(|| self.db.lease_balance(&l.id))).unwrap_or_default();
        let number = pay.receipt_no.map(|n| format!("R-{n:05}")).unwrap_or_default();
        let s = &self.db.settings;
        let paper = div()
            .m(px(22.))
            .p(px(22.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .rounded(px(8.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_start()
                    .child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(firm_monogram(&s.company, 30.))
                            .child(div().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).child(s.company.clone())).child(muted(s.address.clone()).text_size(px(11.5)))),
                    )
                    .child(div().flex().flex_col().items_end().child(small_caps("Receipt")).child(figure(number).font_weight(FontWeight::SEMIBOLD))),
            )
            .child(div().h(px(1.)).bg(p.line))
            .child(facts(vec![
                ("Received from", text(tenant).font_weight(FontWeight::MEDIUM).into_any_element()),
                ("Unit", text(unit).into_any_element()),
                ("Date", text(fmt_date(pay.date)).into_any_element()),
                ("Method", text(if pay.memo.is_empty() { pay.method.clone() } else { format!("{} · {}", pay.method, pay.memo) }).into_any_element()),
            ]))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_end()
                    .p(px(14.))
                    .rounded(px(8.))
                    .bg(p.surface_alt)
                    .child(div().flex().flex_col().gap(px(2.)).child(small_caps("Amount received")).child(figure(self.money(pay.amount)).text_size(px(26.)).font_weight(FontWeight::BOLD)))
                    .child(div().flex().flex_col().items_end().gap(px(2.)).child(small_caps("Balance after")).child(figure(self.money(balance)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(if balance.is_positive() { p.bad } else { p.good }))),
            );
        let id2 = id.clone();
        let id3 = id.clone();
        let name = format!("receipt-{}.pdf", pay.receipt_no.map(|n| format!("{n:05}")).unwrap_or_else(|| id.clone()));
        let name2 = name.clone();
        div()
            .flex()
            .flex_col()
            .bg(p.canvas)
            .child(self.modal_head("Receipt ready".into(), Some("Print it or save a PDF to email the resident.".into()), cx))
            .child(paper)
            .child(
                self.modal_foot(
                    None,
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(Button::new("rc-save").outline().icon(IconName::Download).label("Save PDF…").on_click(cx.listener(move |ws, _, window, cx| {
                            if let Some(b) = docs::receipt(&ws.db, &id2) {
                                ws.save_file(name.clone(), b, window, cx);
                            }
                        })))
                        .child(Button::new("rc-print").outline().icon(IconName::Printer).label("Print").on_click(cx.listener(move |ws, _, _, cx| {
                            let b = docs::receipt(&ws.db, &id3);
                            ws.open_document(&name2, b, cx);
                        })))
                        .child(Button::new("rc-done").primary().label("Done").on_click(cx.listener(|ws, _, _, cx| ws.close_modal(cx)))),
                ),
            )
            .into_any_element()
    }

    pub fn print_receipt(&mut self, payment: Id, cx: &mut Context<Self>) {
        let no = self.db.payments.iter().find(|p| p.id == payment).and_then(|p| p.receipt_no).unwrap_or(0);
        let b = docs::receipt(&self.db, &payment);
        self.open_document(&format!("receipt-{no:05}.pdf"), b, cx);
    }

    // ---------- data ----------

    pub fn backup_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir);
        let name = format!("nextlease-backup-{}.nextlease", iso(today()));
        let path = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else { return };
            let _ = this.update(cx, |ws, cx| match ws.store.export_backup(&ws.db, &path) {
                Ok(()) => ws.toast("Backup saved. Restore it on any computer from Settings.", cx),
                Err(e) => ws.toast_err(e, cx),
            });
        })
        .detach();
    }

    pub fn restore_backup(&mut self, cx: &mut Context<Self>) {
        self.confirm(
            "Restore from backup",
            "This replaces all current data with the backup file, including attached photos and documents. Your current data is kept as nextlease-data.json.before-restore.",
            "Choose file…",
            false,
            |_, window, cx| {
                let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Restore".into()) });
                cx.spawn_in(window, async move |this, cx| {
                    let Ok(Ok(Some(paths))) = paths.await else { return };
                    let Some(path) = paths.into_iter().next() else { return };
                    let _ = this.update_in(cx, |ws, window, cx| match ws.store.restore(&path) {
                        Ok(mut db) => {
                            if !ws.license.read_only() && db.post_rent(today()) > 0 {
                                let _ = ws.store.save(&db);
                            }
                            ws.bank_account = db.default_bank_id();
                            ws.db = db;
                            ws.load_error = None;
                            ws.scope = None;
                            ws.history.clear();
                            ws.go(Route::Overview, window, cx);
                            ws.toast("Backup restored", cx);
                        }
                        Err(e) => ws.toast_err(e, cx),
                    });
                })
                .detach();
            },
            cx,
        );
    }

    pub fn load_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let db = seed::demo(today());
        if self.license.read_only() {
            self.toast_err("Read-only: activate a license to load the demo.", cx);
            return;
        }
        match self.store.save(&db) {
            Ok(()) => {
                self.bank_account = db.default_bank_id();
                self.db = db;
                self.load_error = None;
                self.scope = None;
                self.history.clear();
                self.go(Route::Overview, window, cx);
                self.toast("Sample portfolio loaded", cx);
            }
            Err(e) => self.toast_err(e, cx),
        }
    }

    pub fn erase_all(&mut self, cx: &mut Context<Self>) {
        self.confirm(
            "Erase all data",
            "Permanently erases every property, lease, transaction and setting, and returns to the welcome screen. Automatic daily backups and your license stay.",
            "Erase everything",
            true,
            |ws, window, cx| ws.reset_to_welcome("All data erased", window, cx),
            cx,
        );
    }

    pub fn leave_demo(&mut self, cx: &mut Context<Self>) {
        self.confirm(
            "Start your real portfolio",
            "This clears the sample portfolio (including its settings) and takes you to setup, where you can create your firm or import a spreadsheet.",
            "Clear sample & set up",
            false,
            |ws, window, cx| ws.reset_to_welcome("Sample portfolio cleared", window, cx),
            cx,
        );
    }

    fn reset_to_welcome(&mut self, msg: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.store.erase() {
            Ok(()) => {
                self.db = Db::default();
                self.load_error = None;
                self.scope = None;
                self.bank_account = None;
                self.history.clear();
                self.import = None;
                self.go(Route::Overview, window, cx);
                self.toast(msg.to_string(), cx);
            }
            Err(e) => self.toast_err(e, cx),
        }
    }

    /// First-launch setup: company profile and the operating bank account.
    pub fn setup_portfolio(&mut self, then_import: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = vec![
            form::text("company", "Company name", "", window, cx).required(),
            form::text("address", "Office address", "", window, cx).hint("Printed on receipts and statements"),
            form::text("phone", "Phone", "", window, cx).half(),
            form::text("email", "Email", "", window, cx).half(),
            form::select("currency", "Currency", currency_opts(), "USD", window, cx).half(),
            form::text("bank", "Operating bank account", "Operating", window, cx).half(),
            form::money("opening", "Bank balance", Some(Money::ZERO), window, cx).half().hint("From your latest statement"),
            form::date("as_of", "Balance as of", Some(today()), window, cx).half(),
        ];
        self.open_form(
            FormModal::new("Set up your firm", if then_import { "Continue to import" } else { "Create portfolio" }, fields, Rc::new(move |ws, v, window, cx| {
                if ws.license.read_only() {
                    return Err("Read-only: activate a license in Settings first.".into());
                }
                let mut db = Db { onboarded: true, ..Default::default() };
                db.settings.company = v.str("company");
                db.settings.address = v.str("address");
                db.settings.phone = v.str("phone");
                db.settings.email = v.str("email");
                db.settings.currency = v.str("currency");
                db.bank_accounts.push(BankAccount {
                    id: new_id(),
                    name: v.opt("bank").unwrap_or_else(|| "Operating".into()),
                    institution: String::new(),
                    last4: String::new(),
                    opening_balance: v.money("opening"),
                    opening_date: v.date("as_of").unwrap_or_else(today),
                });
                ws.store.save(&db)?;
                ws.bank_account = db.default_bank_id();
                ws.db = db;
                ws.go(if then_import { Route::Import } else { Route::Properties }, window, cx);
                ws.toast("Your portfolio is ready", cx);
                Ok(())
            }))
            .subtitle("You can change any of this later in Settings."),
            window,
            cx,
        );
    }

    pub fn activate_license(&mut self, key: String, cx: &mut Context<Self>) {
        if key.trim().is_empty() {
            self.toast_err("Paste your license key", cx);
            return;
        }
        match crate::core::license::activate(&self.store.dir, &key) {
            Ok(mode) => {
                self.license = mode;
                self.toast("Activated. Thank you!", cx);
            }
            Err(e) => self.toast_err(e, cx),
        }
    }
}

pub fn currency_opts() -> Vec<Opt> {
    opts([("USD", "USD $"), ("CAD", "CAD $"), ("EUR", "EUR €"), ("GBP", "GBP £"), ("AUD", "AUD $")])
}

fn suggested_amount(db: &Db, lease: &str) -> Money {
    let bal = db.lease_balance(lease);
    if bal.is_positive() {
        bal
    } else {
        db.lease(lease).map(|l| l.rent).unwrap_or_default()
    }
}

/// Money with a red tint when a resident owes.
pub fn owed(ws: &Workspace, m: Money) -> AnyElement {
    let p = pal();
    figure(ws.money(m))
        .font_features(tabular())
        .when(m.is_positive(), |d| d.text_color(p.bad).font_weight(FontWeight::SEMIBOLD))
        .into_any_element()
}

pub fn white() -> Hsla {
    hex(0xffffff)
}
