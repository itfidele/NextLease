//! Residents & leases, the resident file, and the move-out workflow.
use super::actions::owed;
use super::overview::{lease_pill, priority_pill, status_pill};
use crate::core::dates::*;
use crate::core::*;
use crate::core::model::Priority;
use crate::ui::form::{self, opts};
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::Select;
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

const MOVE_OUT_STEPS: [&str; 5] = ["Notice & date", "Inspection", "Deposit & deductions", "Final statement", "Turnover"];

impl Workspace {
    pub fn render_residents(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = today();
        let q = self.search.read(cx).value().to_lowercase();
        let filter = self.resident_filter;
        let mut leases: Vec<Lease> = self
            .db
            .leases
            .iter()
            .filter(|l| self.db.lease_in_scope(l, self.scope()))
            .filter(|l| {
                let st = Db::lease_status(l, t);
                match filter {
                    ResidentFilter::Active => st == LeaseStatus::Active,
                    ResidentFilter::Owing => self.db.lease_balance(&l.id).is_positive(),
                    ResidentFilter::Ending => st == LeaseStatus::Active && l.end.is_some_and(|e| days_between(t, e) <= 60),
                    ResidentFilter::Upcoming => st == LeaseStatus::Future,
                    ResidentFilter::Past => st == LeaseStatus::Ended,
                    ResidentFilter::All => true,
                }
            })
            .filter(|l| {
                if q.is_empty() {
                    return true;
                }
                let tenant = self.db.tenant(&l.tenant_id);
                let hay = format!(
                    "{} {} {} {} {}",
                    tenant.map(|x| x.name.as_str()).unwrap_or(""),
                    tenant.map(|x| x.email.as_str()).unwrap_or(""),
                    tenant.map(|x| x.phone.as_str()).unwrap_or(""),
                    self.db.unit_label(&l.unit_id),
                    l.occupants
                )
                .to_lowercase();
                hay.contains(&q)
            })
            .cloned()
            .collect();
        leases.sort_by(|a, b| {
            if filter == ResidentFilter::Owing {
                return self.db.lease_balance(&b.id).cmp(&self.db.lease_balance(&a.id));
            }
            if filter == ResidentFilter::Ending {
                return a.end.cmp(&b.end);
            }
            Db::lease_status(a, t).cmp(&Db::lease_status(b, t)).then(self.db.tenant_name(&a.tenant_id).cmp(&self.db.tenant_name(&b.tenant_id)))
        });
        let active = self.db.leases.iter().filter(|l| Db::lease_status(l, t) == LeaseStatus::Active && self.db.lease_in_scope(l, self.scope())).count();
        let header = page_header(
            "Residents",
            format!("{active} active leases · {} residents on file", self.db.tenants.len()),
            btn_primary("rs-new", "New lease").icon(IconName::KeyRound).on_click(cx.listener(|ws, _, w, cx| ws.new_lease(None, w, cx))),
        );
        let seg = |label: &str, f: ResidentFilter, cx: &mut Context<Self>| -> (SharedString, bool, Click) {
            (label.to_string().into(), filter == f, self.on(cx, move |ws, _, cx| {
                ws.resident_filter = f;
                cx.notify();
            }))
        };
        let p = pal();
        let toolbar = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .mb(px(14.))
            .child(div().w(px(320.)).child(Input::new(&self.search).prefix(icon(IconName::Search, 14., p.muted)).cleanable(true)))
            .child(segmented(
                "res-filter",
                vec![
                    seg("Active", ResidentFilter::Active, cx),
                    seg("Owing", ResidentFilter::Owing, cx),
                    seg("Ending ≤ 60d", ResidentFilter::Ending, cx),
                    seg("Upcoming", ResidentFilter::Upcoming, cx),
                    seg("Past", ResidentFilter::Past, cx),
                    seg("All", ResidentFilter::All, cx),
                ],
            ));
        let rows = leases
            .iter()
            .map(|l| {
                let tenant = self.db.tenant(&l.tenant_id).cloned().unwrap_or_default();
                let st = Db::lease_status(l, t);
                let (lid, lid2) = (l.id.clone(), l.id.clone());
                let mut actions = div().flex().gap(px(4.)).child(
                    btn(SharedString::from(format!("rp-{}", l.id)), "Payment").on_click(cx.listener(move |ws, _, w, cx| {
                        cx.stop_propagation();
                        ws.record_payment(Some(lid.clone()), w, cx)
                    })),
                );
                if st == LeaseStatus::Active {
                    actions = actions.child(btn(SharedString::from(format!("mo-{}", l.id)), "Move out").on_click(cx.listener(move |ws, _, w, cx| {
                        cx.stop_propagation();
                        ws.go(Route::MoveOut(lid2.clone()), w, cx)
                    })));
                }
                Row::new(
                    format!("res-{}", l.id),
                    vec![
                        stack(tenant.name.clone(), [tenant.phone.clone(), tenant.email.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")),
                        text(self.db.unit_label(&l.unit_id)).truncate().into_any_element(),
                        muted(format!("{} → {}", fmt_date(l.start), l.end.map(fmt_date).unwrap_or_else(|| "Month-to-month".into()))).into_any_element(),
                        figure(self.money(l.rent)).into_any_element(),
                        owed(self, self.db.lease_balance(&l.id)),
                        lease_pill(st).into_any_element(),
                        actions.into_any_element(),
                    ],
                )
                .on_click(self.nav(Route::Resident(l.tenant_id.clone()), cx))
            })
            .collect();
        let empty = if self.db.leases.is_empty() { "No leases yet. Add a property and unit, then create a lease." } else { "No residents match." };
        div()
            .child(header)
            .child(toolbar)
            .child(card().child(table(
                vec![Col::flex("Resident", 3.), Col::flex("Unit", 2.4), Col::flex("Term", 2.6), Col::fixed("Rent", 100.).right(), Col::fixed("Balance", 100.).right(), Col::fixed("Status", 90.), Col::fixed("", 170.).right()],
                rows,
                empty,
            )))
            .into_any_element()
    }

    pub fn render_resident(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let Some(tenant) = self.db.tenant(id).cloned() else { return self.missing("That resident no longer exists.", cx) };
        let leases: Vec<Lease> = self.db.leases_for_tenant(id).into_iter().cloned().collect();
        let current = leases.iter().find(|l| Db::lease_status(l, t) == LeaseStatus::Active).or(leases.first()).cloned();
        let selected = self.resident_lease.clone().filter(|s| leases.iter().any(|l| &l.id == s)).or_else(|| current.as_ref().map(|l| l.id.clone()));
        let tid = tenant.id.clone();
        let crumbs = breadcrumb(vec![("Residents".into(), Some(self.nav(Route::Residents, cx))), (tenant.name.clone().into(), None)]);
        let balance = self.db.tenant_balance(id);
        let (t1, t2) = (tid.clone(), tid.clone());
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .mb(px(18.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(div().size(px(52.)).rounded(px(99.)).bg(p.accent_soft).flex().items_center().justify_center().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent_ink).child(initials(&tenant.name)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(div().flex().items_center().gap(px(10.)).child(display(tenant.name.clone(), 28.)).children(current.as_ref().map(|l| lease_pill(Db::lease_status(l, t)))))
                            .child(muted([tenant.phone.clone(), tenant.email.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  "))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(btn("rf-edit", "Edit").icon(IconName::Pencil).on_click(cx.listener(move |ws, _, w, cx| ws.edit_tenant(t1.clone(), w, cx))))
                    .child(btn("rf-attach", "Attach file").icon(IconName::Paperclip).on_click(cx.listener(move |ws, _, w, cx| ws.attach_files(LinkKind::Tenant, t2.clone(), w, cx))))
                    .children(current.as_ref().map(|l| {
                        let lid = l.id.clone();
                        btn_primary("rf-pay", "Record payment").icon(IconName::HandCoins).on_click(cx.listener(move |ws, _, w, cx| ws.record_payment(Some(lid.clone()), w, cx)))
                    })),
            );

        // Left column: lease, contact, documents.
        let lease_card = match &current {
            Some(l) => {
                let st = Db::lease_status(l, t);
                let mo = self.db.move_out_for_lease(&l.id).cloned();
                let (l1, l2, l3, l4) = (l.id.clone(), l.id.clone(), l.id.clone(), l.id.clone());
                card()
                    .child(card_header("Lease", Some(self.db.unit_label(&l.unit_id).into()), btn("rf-unit", "Unit file").icon(IconName::ArrowUpRight).on_click(self.nav(Route::Unit(l.unit_id.clone()), cx))))
                    .child(
                        div().p(px(18.)).child(facts(vec![
                            ("Term", text(format!("{} – {}", fmt_date(l.start), l.end.map(fmt_date).unwrap_or_else(|| "month-to-month".into()))).into_any_element()),
                            ("Monthly rent", figure(self.money(l.rent)).into_any_element()),
                            ("Deposit", text(format!("{} held of {} required", self.money(self.db.deposit_held(&l.id)), self.money(l.deposit))).into_any_element()),
                            ("Household", text(if l.occupants.is_empty() { "—".to_string() } else { l.occupants.clone() }).into_any_element()),
                            ("Balance", owed(self, self.db.lease_balance(&l.id))),
                        ])),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .px(px(18.))
                            .pb(px(16.))
                            .child(btn("rf-edit-lease", "Edit lease").on_click(cx.listener(move |ws, _, w, cx| ws.edit_lease(l1.clone(), w, cx))))
                            .when(st == LeaseStatus::Active, |d| d.child(btn("rf-renew", "Renew").on_click(cx.listener(move |ws, _, w, cx| ws.renew_lease(l2.clone(), w, cx)))))
                            .child(btn("rf-moveout", if mo.is_some() { "Move-out file" } else { "Start move-out" }).icon(IconName::DoorOpen).on_click(self.on(cx, move |ws, w, cx| ws.go(Route::MoveOut(l3.clone()), w, cx))))
                            .child(btn_icon("rf-del-lease", IconName::Trash, "Delete lease").on_click(cx.listener(move |ws, _, _, cx| ws.delete_lease(l4.clone(), cx)))),
                    )
            }
            None => card().child(empty_state(IconName::KeyRound, "No lease", "This resident has no lease on file.", div())),
        };
        let contact = card().child(card_header("Contact & notes", None, div())).child(
            div().p(px(18.)).child(facts(vec![
                ("Phone", text(if tenant.phone.is_empty() { "—".into() } else { tenant.phone.clone() }).into_any_element()),
                ("Email", text(if tenant.email.is_empty() { "—".into() } else { tenant.email.clone() }).into_any_element()),
                ("Forwarding address", text(if tenant.forwarding_address.is_empty() { "—".into() } else { tenant.forwarding_address.clone() }).into_any_element()),
                ("Notes", text(if tenant.notes.is_empty() { "—".into() } else { tenant.notes.clone() }).into_any_element()),
                ("Total balance", owed(self, balance)),
            ])),
        );
        let lease_ids: Vec<&str> = leases.iter().map(|l| l.id.as_str()).collect();
        let files: Vec<Attachment> = self
            .db
            .attachments
            .iter()
            .filter(|a| (a.link == LinkKind::Tenant && a.link_id == id) || (a.link == LinkKind::Lease && lease_ids.contains(&a.link_id.as_str())))
            .cloned()
            .collect();
        let docs = self.documents_card(files, current.as_ref().map(|l| (LinkKind::Lease, l.id.clone())).or(Some((LinkKind::Tenant, tid.clone()))), cx);

        // Right column: statement with lease picker.
        let picker = (leases.len() > 1).then(|| {
            let opts = leases
                .iter()
                .map(|l| {
                    let lid = l.id.clone();
                    (
                        SharedString::from(format!("{} · {}", self.db.unit(&l.unit_id).map(|u| u.label.clone()).unwrap_or_default(), fmt_date(l.start))),
                        selected.as_deref() == Some(l.id.as_str()),
                        self.on(cx, move |ws, _, cx| {
                            ws.resident_lease = Some(lid.clone());
                            cx.notify();
                        }),
                    )
                })
                .collect();
            div().mb(px(10.)).child(segmented("rf-leases", opts))
        });
        let statement = match &selected {
            Some(l) => self.statement_card(l, cx).into_any_element(),
            None => div().into_any_element(),
        };
        div()
            .child(crumbs)
            .child(header)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .items_start()
                    .child(div().w(px(400.)).flex_shrink_0().flex().flex_col().gap(px(16.)).child(lease_card).child(contact).child(docs))
                    .child(div().flex_1().min_w(px(0.)).children(picker).child(statement)),
            )
            .into_any_element()
    }

    // ---------- move-out ----------

    pub fn prepare_move_out(&mut self, lease: Id, window: &mut Window, cx: &mut Context<Self>) {
        let mo = self.db.move_out_for_lease(&lease).cloned();
        let l = self.db.lease(&lease).cloned();
        let tenant = l.as_ref().and_then(|l| self.db.tenant(&l.tenant_id)).cloned().unwrap_or_default();
        let date_v = iso(mo.as_ref().map(|m| m.date).or(l.as_ref().and_then(|l| l.end.filter(|e| *e <= add_days(today(), 60)))).unwrap_or_else(today));
        let notice_v = mo.as_ref().and_then(|m| m.notice_date).map(iso).unwrap_or_default();
        let fwd_v = mo.as_ref().map(|m| m.forwarding_address.clone()).filter(|s| !s.is_empty()).unwrap_or(tenant.forwarding_address);
        let step = match &mo {
            None => 0,
            Some(m) if m.status == MoveOutStatus::Settled => 4,
            Some(m) if m.inspection_id.is_none() => 1,
            Some(_) => 2,
        };
        let input = |v: String, ph: &str, window: &mut Window, cx: &mut Context<Self>| {
            let ph = ph.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(v))
        };
        self.move_out = Some(MoveOutState {
            lease,
            step,
            date: input(date_v, "Move-out date", window, cx),
            notice: input(notice_v, "Date notice was given (optional)", window, cx),
            forwarding: input(fwd_v, "Where to mail the deposit refund", window, cx),
            ded_desc: input(String::new(), "e.g. Carpet cleaning — bedroom", window, cx),
            ded_amount: input(String::new(), "0.00", window, cx),
            ded_kind: form::select_box(opts([("cleaning", "Cleaning"), ("damage", "Damage / repair"), ("utility", "Utility"), ("other", "Other")]), "cleaning", window, cx),
            refund_method: form::select_box(opts([("Check", "Check"), ("ACH", "ACH / bank transfer"), ("Zelle", "Zelle"), ("Other", "Other")]), "Check", window, cx),
            task: input(String::new(), "Add a make-ready task, e.g. Rekey locks", window, cx),
        });
    }

    pub fn render_move_out(&mut self, lease_id: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        if self.move_out.as_ref().is_none_or(|m| m.lease != lease_id) {
            self.prepare_move_out(lease_id.to_string(), window, cx);
        }
        let Some(lease) = self.db.lease(lease_id).cloned() else { return self.missing("That lease no longer exists.", cx) };
        let tenant = self.db.tenant(&lease.tenant_id).cloned().unwrap_or_default();
        let mo = self.db.move_out_for_lease(lease_id).cloned();
        let settled = mo.as_ref().is_some_and(|m| m.status == MoveOutStatus::Settled);
        let state = self.move_out.as_ref().unwrap();
        let step = state.step;
        let done = [mo.is_some(), mo.as_ref().is_some_and(|m| m.inspection_id.is_some()), mo.as_ref().is_some_and(|m| !m.deductions.is_empty() || settled), settled, self.db.unit(&lease.unit_id).is_some_and(|u| u.readiness == Readiness::Ready && settled)];
        let clicks: Vec<Click> = (0..5)
            .map(|i| {
                self.on(cx, move |ws, _, cx| {
                    let started = ws.move_out.as_ref().and_then(|m| ws.db.move_out_for_lease(&m.lease)).is_some();
                    if let Some(m) = &mut ws.move_out {
                        if i == 0 || started {
                            m.step = i;
                        }
                    }
                    if !started && i > 0 {
                        ws.toast_err("Save the move-out date first.", cx);
                    }
                    cx.notify();
                })
            })
            .collect();
        let crumbs = breadcrumb(vec![
            ("Residents".into(), Some(self.nav(Route::Residents, cx))),
            (tenant.name.clone().into(), Some(self.nav(Route::Resident(tenant.id.clone()), cx))),
            ("Move-out".into(), None),
        ]);
        let header = page_header(
            format!("Move-out · {}", tenant.name),
            format!("{} · lease {} – {}", self.db.unit_label(&lease.unit_id), fmt_date(lease.start), fmt_opt(lease.end)),
            if settled { pill("Settled", Tone::Good) } else if mo.is_some() { pill("In progress", Tone::Warn) } else { pill("Not started", Tone::Neutral) },
        );
        let body: AnyElement = match step {
            0 => self.mo_step_notice(&lease, settled, cx),
            1 => self.mo_step_inspection(&lease, mo.as_ref(), cx),
            2 => self.mo_step_deposit(&lease, mo.as_ref(), cx),
            3 => self.mo_step_settle(&lease, mo.as_ref(), cx),
            _ => self.mo_step_turnover(&lease, cx),
        };
        let _ = p;
        div().child(crumbs).child(header).child(stepper(&MOVE_OUT_STEPS, step, &done, clicks)).child(body).into_any_element()
    }

    fn mo_next(&mut self, cx: &mut Context<Self>) {
        if let Some(m) = &mut self.move_out {
            m.step = (m.step + 1).min(4);
        }
        cx.notify();
    }

    fn mo_step_notice(&mut self, lease: &Lease, settled: bool, cx: &mut Context<Self>) -> AnyElement {
        let st = self.move_out.as_ref().unwrap();
        let (date, notice, fwd) = (st.date.clone(), st.notice.clone(), st.forwarding.clone());
        let lid = lease.id.clone();
        let parsed = parse_date(&date.read(cx).value());
        let field = |label: &str, input: &Entity<InputState>, hint: Option<String>| {
            div().flex().flex_col().gap(px(5.)).flex_1().child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).child(label.to_string())).child(Input::new(input)).children(hint.map(|h| muted(h).text_size(px(11.5))))
        };
        card()
            .child(card_header("When is the resident leaving?", Some("Saving ends the lease on this date and flags the unit for make-ready. Rent stops posting after this month.".into()), div()))
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(div().flex().gap(px(12.)).child(field("Move-out date *", &date, Some(parsed.map(|d| format!("{} · {}", d.format("%A"), fmt_date(d))).unwrap_or_else(|| "Not a date yet".into())))).child(field("Notice given on", &notice, None)))
                    .child(field("Forwarding address", &fwd, Some("Printed on the deposit statement and saved to the resident file.".into())))
                    .child(
                        div().flex().gap(px(8.)).child(
                            Button::new("mo-save-1")
                                .primary()
                                .label("Save & continue")
                                .disabled(settled)
                                .on_click(cx.listener(move |ws, _, _, cx| {
                                    let Some(d) = parse_date(&date.read(cx).value()) else {
                                        ws.toast_err("Enter the move-out date.", cx);
                                        return;
                                    };
                                    let n = parse_date(&notice.read(cx).value());
                                    let f = fwd.read(cx).value().to_string();
                                    let lid = lid.clone();
                                    if ws.commit("Move-out saved", cx, |db| db.begin_move_out(&lid, d, n, f)).is_some() {
                                        ws.mo_next(cx);
                                    }
                                })),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn mo_step_inspection(&mut self, lease: &Lease, mo: Option<&MoveOut>, cx: &mut Context<Self>) -> AnyElement {
        let Some(mo) = mo else { return div().into_any_element() };
        let insp = mo.inspection_id.as_ref().and_then(|i| self.db.inspection(i)).cloned();
        let (unit, lid, mid) = (lease.unit_id.clone(), lease.id.clone(), mo.id.clone());
        let existing = insp.as_ref().map(|i| i.id.clone());
        let content: AnyElement = match &insp {
            Some(i) => self.inspection_card(i, cx).into_any_element(),
            None => card()
                .child(empty_state(
                    IconName::ClipboardCheck,
                    "Walk the unit",
                    "Record each area's condition with notes and photos. Damaged areas become suggested deductions in the next step.",
                    Button::new("mo-insp-start").primary().icon(IconName::ClipboardCheck).label("Start move-out inspection").on_click(cx.listener({
                        let (unit, lid, mid) = (unit.clone(), lid.clone(), mid.clone());
                        move |ws, _, w, cx| ws.open_inspection(unit.clone(), Some(lid.clone()), InspectionKind::MoveOut, Some(mid.clone()), None, w, cx)
                    })),
                ))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(content)
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .when(insp.is_some(), |d| {
                        d.child(btn("mo-insp-edit", "Edit inspection").on_click(cx.listener(move |ws, _, w, cx| ws.open_inspection(unit.clone(), Some(lid.clone()), InspectionKind::MoveOut, Some(mid.clone()), existing.clone(), w, cx))))
                    })
                    .child(Button::new("mo-next-2").primary().label(if insp.is_some() { "Continue to deposit" } else { "Skip inspection" }).on_click(cx.listener(|ws, _, _, cx| ws.mo_next(cx)))),
            )
            .into_any_element()
    }

    fn mo_step_deposit(&mut self, lease: &Lease, mo: Option<&MoveOut>, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(mo) = mo.cloned() else { return div().into_any_element() };
        let settled = mo.status == MoveOutStatus::Settled;
        let s = self.db.settlement_preview(&lease.id, &mo.deductions, settled);
        let st = self.move_out.as_ref().unwrap();
        let (desc, amount, kind) = (st.ded_desc.clone(), st.ded_amount.clone(), st.ded_kind.clone());
        let mid = mo.id.clone();
        let mut list = div().flex().flex_col();
        for (i, d) in mo.deductions.iter().enumerate() {
            let mid = mid.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().flex_1().child(d.description.clone()))
                    .child(pill(capitalize(&d.kind), Tone::Neutral))
                    .child(figure(self.money(d.amount)).w(px(100.)).flex().justify_end())
                    .when(!settled, |r| {
                        r.child(btn_icon(SharedString::from(format!("ded-del-{i}")), IconName::X, "Remove").on_click(cx.listener(move |ws, _, _, cx| {
                            let mid = mid.clone();
                            ws.commit("", cx, |db| {
                                if let Some(m) = db.move_outs.iter_mut().find(|m| m.id == mid) {
                                    if i < m.deductions.len() {
                                        m.deductions.remove(i);
                                    }
                                }
                                Ok(())
                            });
                        })))
                    }),
            );
        }
        if mo.deductions.is_empty() {
            list = list.child(muted("No deductions. The full deposit will be applied to any balance and the rest refunded.").py(px(8.)));
        }
        let damaged: Vec<String> = mo
            .inspection_id
            .as_ref()
            .and_then(|i| self.db.inspection(i))
            .map(|i| i.items.iter().filter(|x| x.condition == Condition::Damaged).map(|x| if x.notes.is_empty() { x.area.clone() } else { format!("{}: {}", x.area, x.notes) }).collect())
            .unwrap_or_default();
        let suggestions = (!damaged.is_empty() && !settled).then(|| {
            let mut row = div().flex().flex_wrap().gap(px(6.)).child(muted("From the inspection:").text_size(px(12.)));
            for (i, d) in damaged.iter().enumerate() {
                let d2 = d.clone();
                let desc = desc.clone();
                row = row.child(
                    div()
                        .id(SharedString::from(format!("sugg-{i}")))
                        .px(px(9.))
                        .py(px(4.))
                        .rounded(px(99.))
                        .border_1()
                        .border_color(p.line_strong)
                        .text_size(px(12.))
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.accent))
                        .on_click(cx.listener(move |_, _, w, cx| desc.update(cx, |s, cx| s.set_value(d2.clone(), w, cx))))
                        .child(format!("+ {d}")),
                );
            }
            row
        });
        let add_row = (!settled).then(|| {
            let mid = mid.clone();
            div()
                .flex()
                .items_end()
                .gap(px(8.))
                .pt(px(12.))
                .child(div().flex_1().child(Input::new(&desc)))
                .child(div().w(px(160.)).child(Select::new(&kind)))
                .child(div().w(px(120.)).child(Input::new(&amount)))
                .child(btn_primary("ded-add", "Add deduction").on_click(cx.listener(move |ws, _, w, cx| {
                    let d = desc.read(cx).value().trim().to_string();
                    let Some(a) = Money::parse(&amount.read(cx).value()).filter(|m| m.is_positive()) else {
                        ws.toast_err("Enter a deduction amount.", cx);
                        return;
                    };
                    if d.is_empty() {
                        ws.toast_err("Describe the deduction.", cx);
                        return;
                    }
                    let k = kind.read(cx).selected_value().map(|v| v.to_string()).unwrap_or_else(|| "other".into());
                    let mid = mid.clone();
                    if ws.commit("", cx, |db| {
                        let m = db.move_outs.iter_mut().find(|m| m.id == mid).ok_or("Move-out not found.")?;
                        m.deductions.push(Deduction { description: d, amount: a, kind: k });
                        Ok(())
                    })
                    .is_some()
                    {
                        desc.update(cx, |s, cx| s.set_value("", w, cx));
                        amount.update(cx, |s, cx| s.set_value("", w, cx));
                    }
                })))
        });
        let summary = self.settlement_summary(&s);
        div()
            .flex()
            .gap(px(16.))
            .items_start()
            .child(
                card()
                    .flex_1()
                    .child(card_header("Deductions from the deposit", Some("Itemize cleaning and damage beyond normal wear. Each becomes a charge on the final statement.".into()), div()))
                    .child(div().px(px(18.)).py(px(12.)).child(list).children(suggestions.map(|s| s.pt(px(10.)))).children(add_row)),
            )
            .child(div().w(px(340.)).flex_shrink_0().flex().flex_col().gap(px(10.)).child(summary).child(Button::new("mo-next-3").primary().label("Continue to final statement").on_click(cx.listener(|ws, _, _, cx| ws.mo_next(cx)))))
            .into_any_element()
    }

    fn settlement_summary(&self, s: &Settlement) -> Div {
        let p = pal();
        card().child(card_header("Deposit disposition", None, div())).child(
            div()
                .p(px(18.))
                .flex()
                .flex_col()
                .child(sum_line("Deposit held", self.money(s.deposit_held), false))
                .child(sum_line("Unpaid rent & charges", self.money(s.balance_before), false))
                .child(sum_line("Deductions", self.money(s.deductions), false))
                .child(sum_line("Deposit applied", format!("−{}", self.money(s.applied)), false))
                .child(if s.refund.is_positive() {
                    sum_line("Refund to resident", self.money(s.refund), true).text_color(p.good)
                } else {
                    sum_line("Resident still owes", self.money(s.still_owed), true).text_color(if s.still_owed.is_positive() { p.bad } else { p.ink })
                }),
        )
    }

    fn mo_step_settle(&mut self, lease: &Lease, mo: Option<&MoveOut>, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(mo) = mo.cloned() else { return div().into_any_element() };
        let settled = mo.status == MoveOutStatus::Settled;
        let s = if settled {
            Settlement { deposit_held: mo.deposit_held, balance_before: Money::ZERO, deductions: mo.deductions.iter().map(|d| d.amount).sum(), balance_with_deductions: Money::ZERO, applied: mo.deposit_applied, refund: mo.refund, still_owed: mo.balance_due }
        } else {
            self.db.settlement_preview(&lease.id, &mo.deductions, false)
        };
        let method = self.move_out.as_ref().unwrap().refund_method.clone();
        let (m1, m2, m3) = (mo.id.clone(), mo.id.clone(), mo.id.clone());
        let name = format!("deposit-statement-{}.pdf", self.db.tenant_name(&lease.tenant_id).replace(' ', "-").to_lowercase());
        let name2 = name.clone();
        let left = if settled {
            card().child(card_header("Settled", Some(format!("on {}", fmt_opt(mo.settled_on)).into()), div())).child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(callout(Tone::Good, IconName::CircleCheck, div().child(if mo.refund.is_positive() {
                        format!("Deposit applied and a {} refund recorded. It appears in the bank register for reconciliation.", self.money(mo.refund))
                    } else if mo.balance_due.is_positive() {
                        format!("Deposit applied. The resident still owes {}; it stays on their ledger for collection.", self.money(mo.balance_due))
                    } else {
                        "Deposit applied and the account is settled at zero.".to_string()
                    }), div()))
                    .child(muted("Send the deposit statement to the forwarding address within your state's deadline.")),
            )
        } else {
            card()
                .child(card_header("Settle the account", Some("Posts the deductions, applies the full deposit, and records any refund as money paid out.".into()), div()))
                .child(
                    div()
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(facts(vec![
                            ("Resident", text(self.db.tenant_name(&lease.tenant_id)).into_any_element()),
                            ("Forwarding address", text(if mo.forwarding_address.is_empty() { "— (add it in step 1)".to_string() } else { mo.forwarding_address.clone() }).into_any_element()),
                            ("Deductions", text(format!("{} item(s), {}", mo.deductions.len(), self.money(s.deductions))).into_any_element()),
                        ]))
                        .when(s.refund.is_positive(), |d| d.child(div().flex().items_center().gap(px(10.)).child(muted("Refund paid by")).child(div().w(px(200.)).child(Select::new(&method)))))
                        .child(
                            Button::new("mo-settle").primary().icon(IconName::Scale).label(if s.refund.is_positive() { format!("Settle & refund {}", self.money(s.refund)) } else { "Settle account".to_string() }).on_click(cx.listener(move |ws, _, _, cx| {
                                let how = method.read(cx).selected_value().map(|v| v.to_string()).unwrap_or_else(|| "Check".into());
                                let mid = m1.clone();
                                ws.confirm("Settle move-out", "This posts the final entries to the resident's ledger. It can't be edited afterwards.", "Settle", false, move |ws, _, cx| {
                                    let (mid, how) = (mid.clone(), how.clone());
                                    if ws.commit("Move-out settled", cx, |db| db.settle_move_out(&mid, today(), how).map(|_| ())).is_some() {
                                        ws.mo_next(cx);
                                    }
                                }, cx);
                            })),
                        ),
                )
        };
        let _ = (m2, p);
        div()
            .flex()
            .gap(px(16.))
            .items_start()
            .child(div().flex_1().flex().flex_col().gap(px(12.)).child(left).child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(btn("mo-pdf", "Deposit statement PDF…").icon(IconName::Download).on_click(cx.listener(move |ws, _, w, cx| {
                        if let Some(b) = docs::move_out_statement(&ws.db, &m3) {
                            ws.save_file(name.clone(), b, w, cx);
                        }
                    })))
                    .child(btn("mo-print", "Print").icon(IconName::Printer).on_click(cx.listener({
                        let mid = mo.id.clone();
                        move |ws, _, _, cx| {
                            let b = docs::move_out_statement(&ws.db, &mid);
                            ws.open_document(&name2, b, cx);
                        }
                    })))
                    .when(settled, |d| d.child(Button::new("mo-next-4").small().primary().label("Continue to turnover").on_click(cx.listener(|ws, _, _, cx| ws.mo_next(cx))))),
            ))
            .child(div().w(px(340.)).flex_shrink_0().child(self.settlement_summary(&s)))
            .into_any_element()
    }

    fn mo_step_turnover(&mut self, lease: &Lease, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let unit = self.db.unit(&lease.unit_id).cloned().unwrap_or_default();
        let mut tasks: Vec<WorkOrder> = self.db.work_orders.iter().filter(|w| w.unit_id == unit.id && w.turnover).cloned().collect();
        tasks.sort_by_key(|w| (w.status == WoStatus::Completed, w.opened));
        let open = tasks.iter().filter(|w| w.status != WoStatus::Completed).count();
        let task_input = self.move_out.as_ref().unwrap().task.clone();
        let rows = tasks
            .iter()
            .map(|w| {
                let (w1, w2) = (w.id.clone(), w.id.clone());
                Row::new(
                    format!("tt-{}", w.id),
                    vec![
                        stack(w.title.clone(), self.db.vendor_name(w.vendor_id.as_deref())),
                        priority_pill(w.priority).into_any_element(),
                        status_pill(w.status).into_any_element(),
                        if w.status == WoStatus::Completed {
                            muted(fmt_opt(w.closed)).into_any_element()
                        } else {
                            btn(SharedString::from(format!("tt-done-{}", w.id)), "Complete").on_click(cx.listener(move |ws, _, win, cx| {
                                cx.stop_propagation();
                                ws.complete_work_order(w1.clone(), win, cx)
                            })).into_any_element()
                        },
                    ],
                )
                .on_click(self.on(cx, move |ws, win, cx| ws.edit_work_order(w2.clone(), win, cx)))
            })
            .collect();
        let uid = unit.id.clone();
        let add = |label: &'static str, ws: &Self, cx: &mut Context<Self>| {
            let uid = uid.clone();
            div()
                .id(SharedString::from(format!("quick-{label}")))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(99.))
                .border_1()
                .border_color(p.line_strong)
                .text_size(px(12.))
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent).text_color(p.accent))
                .on_click(ws.on(cx, move |ws, _, cx| ws.add_turnover_task(uid.clone(), label.to_string(), cx)))
                .child(format!("+ {label}"))
        };
        let quick = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(add("Paint touch-up", self, cx))
            .child(add("Carpet clean", self, cx))
            .child(add("Deep clean", self, cx))
            .child(add("Rekey locks", self, cx))
            .child(add("Replace filters", self, cx));
        let (u1, u2) = (unit.id.clone(), unit.id.clone());
        let ready = unit.readiness == Readiness::Ready;
        div()
            .flex()
            .gap(px(16.))
            .items_start()
            .child(
                card()
                    .flex_1()
                    .child(card_header("Make-ready tasks", Some(format!("{open} open · the unit is marked ready automatically when the last one is completed").into()), div()))
                    .child(table(vec![Col::flex("Task", 3.), Col::fixed("Priority", 90.), Col::fixed("Status", 120.), Col::fixed("", 110.).right()], rows, "No make-ready tasks yet."))
                    .child(
                        div()
                            .p(px(16.))
                            .border_t_1()
                            .border_color(p.line)
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(quick)
                            .child(
                                div().flex().gap(px(8.)).child(div().flex_1().child(Input::new(&task_input))).child(btn_primary("tt-add", "Add task").on_click(cx.listener(move |ws, _, w, cx| {
                                    let title = task_input.read(cx).value().trim().to_string();
                                    if title.is_empty() {
                                        ws.toast_err("Describe the task.", cx);
                                        return;
                                    }
                                    ws.add_turnover_task(u1.clone(), title, cx);
                                    task_input.update(cx, |s, cx| s.set_value("", w, cx));
                                }))),
                            ),
                    ),
            )
            .child(
                card().w(px(340.)).flex_shrink_0().child(card_header("Unit status", None, div())).child(
                    div()
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(div().flex().items_center().gap(px(8.)).child(text(format!("Unit {}", unit.label)).font_weight(FontWeight::SEMIBOLD)).child(pill(unit.readiness.label(), if ready { Tone::Good } else { Tone::Warn })))
                        .child(muted(if ready { "Ready to rent. List it or create the next lease." } else { "Finish the tasks, or mark it ready now if the work is done." }))
                        .child(if ready {
                            btn_primary("tt-lease", "Create next lease").icon(IconName::KeyRound).on_click(cx.listener(move |ws, _, w, cx| ws.new_lease(Some(u2.clone()), w, cx))).into_any_element()
                        } else {
                            btn_primary("tt-ready", "Mark ready to rent").icon(IconName::CircleCheck).on_click(cx.listener(move |ws, _, _, cx| ws.set_readiness(u2.clone(), Readiness::Ready, cx))).into_any_element()
                        }),
                ),
            )
            .into_any_element()
    }

    fn add_turnover_task(&mut self, unit: Id, title: String, cx: &mut Context<Self>) {
        self.commit(format!("Added: {title}"), cx, |db| {
            db.work_orders.push(WorkOrder {
                id: new_id(),
                title,
                unit_id: unit.clone(),
                priority: Priority::Normal,
                status: WoStatus::Open,
                vendor_id: None,
                opened: today(),
                closed: None,
                cost: None,
                notes: String::new(),
                turnover: true,
            });
            if let Some(u) = db.units.iter_mut().find(|u| u.id == unit) {
                if db.leases.iter().all(|l| l.unit_id != u.id || Db::lease_status(l, today()) != LeaseStatus::Active) {
                    u.readiness = Readiness::MakeReady;
                }
            }
            Ok(())
        });
    }
}

pub fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
