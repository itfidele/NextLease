//! Properties & units, and the complete unit file.
use super::actions::owed;
use super::overview::{lease_pill, priority_pill, status_pill};
use crate::core::dates::*;
use crate::core::*;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl Workspace {
    pub fn render_properties(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let props: Vec<Property> = self.db.properties.iter().filter(|x| self.scope().is_none_or(|s| s == x.id)).cloned().collect();
        let unit_count = self.db.units.iter().filter(|u| self.db.unit_in_scope(&u.id, self.scope())).count();
        let header = page_header(
            "Properties",
            format!("{} properties · {} units", props.len(), unit_count),
            div()
                .flex()
                .gap(px(8.))
                .child(btn("pr-import", "Import spreadsheet").icon(IconName::FileSpreadsheet).on_click(self.nav(Route::Import, cx)))
                .child(btn_primary("pr-add", "Add property").icon(IconName::Plus).on_click(cx.listener(|ws, _, w, cx| ws.new_property(w, cx)))),
        );
        if self.db.properties.is_empty() {
            return div()
                .child(header)
                .child(card().child(empty_state(
                    IconName::Building2,
                    "Add your first property",
                    "Create a property and its units, or import your rent roll from a spreadsheet with units, residents, deposits and balances.",
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(btn_primary("pe-add", "Add property").on_click(cx.listener(|ws, _, w, cx| ws.new_property(w, cx))))
                        .child(btn("pe-import", "Import spreadsheet").on_click(self.nav(Route::Import, cx))),
                )))
                .into_any_element();
        }
        let filter = self.unit_filter;
        let seg = |label: &str, f: UnitFilter, cx: &mut Context<Self>| -> (SharedString, bool, Click) {
            (label.to_string().into(), filter == f, self.on(cx, move |ws, _, cx| {
                ws.unit_filter = f;
                cx.notify();
            }))
        };
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(14.))
            .child(segmented("unit-filter", vec![seg("All units", UnitFilter::All, cx), seg("Leased", UnitFilter::Leased, cx), seg("Vacant", UnitFilter::Vacant, cx), seg("Make-ready", UnitFilter::MakeReady, cx)]))
            .children(self.scope.clone().map(|_| btn("pr-clear-scope", "Show all properties").on_click(self.on(cx, |ws, _, cx| {
                ws.scope = None;
                cx.notify();
            }))));
        let mut list = div().flex().flex_col().gap(px(16.));
        for prop in props {
            let mut units: Vec<Unit> = self.db.units.iter().filter(|u| u.property_id == prop.id).cloned().collect();
            units.sort_by(|a, b| natural(&a.label).cmp(&natural(&b.label)));
            let total = units.len();
            let leased = units.iter().filter(|u| self.db.active_lease_for_unit(&u.id, t).is_some()).count();
            let shown: Vec<&Unit> = units
                .iter()
                .filter(|u| {
                    let lease = self.db.active_lease_for_unit(&u.id, t);
                    match filter {
                        UnitFilter::All => true,
                        UnitFilter::Leased => lease.is_some(),
                        UnitFilter::Vacant => lease.is_none(),
                        UnitFilter::MakeReady => lease.is_none() && u.readiness == Readiness::MakeReady,
                    }
                })
                .collect();
            if shown.is_empty() && filter != UnitFilter::All {
                continue;
            }
            let rows: Vec<Row> = shown
                .iter()
                .map(|u| {
                    let lease = self.db.active_lease_for_unit(&u.id, t);
                    let status: AnyElement = match lease {
                        Some(l) => div().flex().items_center().gap(px(8.)).min_w(px(0.)).child(pill("Leased", Tone::Good)).child(div().truncate().child(self.db.tenant_name(&l.tenant_id))).into_any_element(),
                        None => div()
                            .flex()
                            .gap(px(6.))
                            .child(pill("Vacant", Tone::Warn))
                            .child(pill(u.readiness.label(), if u.readiness == Readiness::Ready { Tone::Info } else { Tone::Neutral }))
                            .into_any_element(),
                    };
                    let uid = u.id.clone();
                    let action: AnyElement = match lease {
                        None => btn(SharedString::from(format!("lease-it-{}", u.id)), "Lease it")
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                cx.stop_propagation();
                                ws.new_lease(Some(uid.clone()), w, cx)
                            }))
                            .into_any_element(),
                        Some(_) => div().into_any_element(),
                    };
                    Row::new(
                        format!("unit-{}", u.id),
                        vec![
                            text(u.label.clone()).font_weight(FontWeight::SEMIBOLD).into_any_element(),
                            muted(format!("{} bd / {} ba", fmt_num(u.beds), fmt_num(u.baths))).into_any_element(),
                            figure(u.sqft.map(|s| format!("{s}")).unwrap_or_else(|| "—".into())).into_any_element(),
                            figure(self.money(u.market_rent)).into_any_element(),
                            status,
                            lease.map(|l| owed(self, self.db.lease_balance(&l.id))).unwrap_or_else(|| muted("—").into_any_element()),
                            action,
                        ],
                    )
                    .on_click(self.nav(Route::Unit(u.id.clone()), cx))
                })
                .collect();
            let owner = prop.owner_id.as_ref().and_then(|o| self.db.owner(o)).map(|o| o.name.clone());
            let pid = prop.id.clone();
            let pid2 = prop.id.clone();
            let pid3 = prop.id.clone();
            let head = div()
                .flex()
                .items_center()
                .gap(px(16.))
                .px(px(18.))
                .py(px(14.))
                .border_b_1()
                .border_color(p.line)
                .child(div().size(px(38.)).rounded(px(9.)).bg(p.sunken).flex().items_center().justify_center().child(icon(IconName::Building2, 17., p.ink2)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(div().text_size(px(15.5)).font_weight(FontWeight::SEMIBOLD).child(prop.name.clone()))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(prop.address.clone())
                                .child("·")
                                .child(prop.kind.clone())
                                .child("·")
                                .child(match &owner {
                                    Some(o) => div().text_color(p.ink2).child(format!("Owner: {o}")),
                                    None => div().text_color(p.warn).child("No owner linked"),
                                }),
                        ),
                )
                .child(
                    div()
                        .w(px(150.))
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(div().flex().justify_between().text_size(px(12.)).child(muted("Leased")).child(figure(format!("{leased} / {total}")).font_weight(FontWeight::SEMIBOLD)))
                        .child(meter(if total > 0 { leased as f32 / total as f32 } else { 0. }, p.good)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(2.))
                        .child(btn(SharedString::from(format!("add-unit-{}", prop.id)), "Add unit").icon(IconName::Plus).on_click(cx.listener(move |ws, _, w, cx| ws.unit_form(None, Some(pid.clone()), w, cx))))
                        .child(btn_icon(SharedString::from(format!("edit-prop-{}", prop.id)), IconName::Pencil, "Edit property").on_click(cx.listener(move |ws, _, w, cx| ws.property_form(Some(pid2.clone()), w, cx))))
                        .child(btn_icon(SharedString::from(format!("del-prop-{}", prop.id)), IconName::Trash, "Delete property").on_click(cx.listener(move |ws, _, _, cx| ws.delete_property(pid3.clone(), cx)))),
                );
            list = list.child(
                card().child(head).child(table(
                    vec![
                        Col::fixed("Unit", 80.),
                        Col::fixed("Layout", 100.),
                        Col::fixed("Sq ft", 70.).right(),
                        Col::fixed("Market rent", 110.).right(),
                        Col::flex("Status", 3.),
                        Col::fixed("Balance", 110.).right(),
                        Col::fixed("", 100.).right(),
                    ],
                    rows,
                    "No units yet. Use Add unit.",
                )),
            );
        }
        div().child(header).child(toolbar).child(list).into_any_element()
    }

    pub fn render_unit(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = today();
        let Some(u) = self.db.unit(id).cloned() else { return self.missing("That unit no longer exists.", cx) };
        let prop = self.db.property(&u.property_id).cloned().unwrap_or_default();
        let lease = self.db.active_lease_for_unit(id, t).cloned();
        let history: Vec<Lease> = self.db.leases_for_unit(id).into_iter().cloned().collect();
        let last = history.first().cloned();
        let uid = u.id.clone();

        let crumbs = breadcrumb(vec![("Properties".into(), Some(self.nav(Route::Properties, cx))), (prop.name.clone().into(), Some(self.on(cx, {
            let pid = prop.id.clone();
            move |ws, w, cx| {
                ws.scope = Some(pid.clone());
                ws.go(Route::Properties, w, cx)
            }
        }))), (format!("Unit {}", u.label).into(), None)]);

        let status = match &lease {
            Some(_) => pill("Leased", Tone::Good),
            None => pill(format!("Vacant · {}", u.readiness.label()), if u.readiness == Readiness::Ready { Tone::Info } else { Tone::Warn }),
        };
        let (u1, u2, u3, u4, u5) = (uid.clone(), uid.clone(), uid.clone(), uid.clone(), uid.clone());
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .mb(px(18.))
            .child(div().flex().flex_col().gap(px(6.)).child(div().flex().items_center().gap(px(12.)).child(display(format!("Unit {}", u.label), 30.)).child(status)).child(muted(format!("{} · {}", prop.name, prop.address))))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(btn("u-edit", "Edit unit").icon(IconName::Pencil).on_click(cx.listener(move |ws, _, w, cx| ws.unit_form(Some(u1.clone()), None, w, cx))))
                    .child(btn("u-wo", "Work order").icon(IconName::Wrench).on_click(cx.listener(move |ws, _, w, cx| ws.new_work_order(Some(u2.clone()), w, cx))))
                    .child(btn("u-insp", "Inspection").icon(IconName::ClipboardCheck).on_click(cx.listener({
                        let lease = lease.as_ref().map(|l| l.id.clone());
                        move |ws, _, w, cx| ws.open_inspection(u3.clone(), lease.clone(), InspectionKind::Routine, None, None, w, cx)
                    })))
                    .child(btn("u-attach", "Attach file").icon(IconName::Paperclip).on_click(cx.listener(move |ws, _, w, cx| ws.attach_files(LinkKind::Unit, u4.clone(), w, cx)))),
            );

        let facts_row = div()
            .flex()
            .gap(px(12.))
            .mb(px(16.))
            .child(kpi("u-layout", "Layout", format!("{} bd / {} ba", fmt_num(u.beds), fmt_num(u.baths)), u.sqft.map(|s| format!("{s} sq ft")).unwrap_or_default(), None, None))
            .child(kpi("u-market", "Market rent", self.money(u.market_rent), "per month", None, None))
            .child(kpi("u-rent", "Current rent", lease.as_ref().map(|l| self.money(l.rent)).unwrap_or_else(|| "—".into()), lease.as_ref().map(|l| format!("{}% of market", if u.market_rent.is_positive() { l.rent.0 * 100 / u.market_rent.0 } else { 0 })).unwrap_or_else(|| "vacant".into()), None, None))
            .child(kpi("u-wo-open", "Open work orders", self.db.work_orders.iter().filter(|w| w.unit_id == u.id && w.status != WoStatus::Completed).count().to_string(), format!("{} all time", self.db.work_orders.iter().filter(|w| w.unit_id == u.id).count()), None, None));

        // Household card.
        let household = match &lease {
            Some(l) => {
                let tenant = self.db.tenant(&l.tenant_id).cloned().unwrap_or_default();
                let (l1, l2, l3, l4) = (l.id.clone(), l.id.clone(), l.id.clone(), l.id.clone());
                card()
                    .child(card_header("Current household", None, btn("hh-open", "Open resident file").icon(IconName::ArrowUpRight).on_click(self.nav(Route::Resident(tenant.id.clone()), cx))))
                    .child(
                        div()
                            .p(px(18.))
                            .flex()
                            .gap(px(28.))
                            .child(
                                div().flex_1().child(facts(vec![
                                    ("Resident", text(tenant.name.clone()).font_weight(FontWeight::SEMIBOLD).into_any_element()),
                                    ("Household", text(if l.occupants.is_empty() { "—".to_string() } else { l.occupants.clone() }).into_any_element()),
                                    ("Contact", text([tenant.phone.clone(), tenant.email.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")).into_any_element()),
                                    ("Lease term", text(format!("{} – {}", fmt_date(l.start), l.end.map(fmt_date).unwrap_or_else(|| "month-to-month".into()))).into_any_element()),
                                ])),
                            )
                            .child(
                                div().w(px(260.)).flex().flex_col().gap(px(2.)).child(sum_line("Monthly rent", self.money(l.rent), false)).child(sum_line("Deposit held", self.money(self.db.deposit_held(&l.id)), false)).child(sum_line("Balance", self.money(self.db.lease_balance(&l.id)), true)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .px(px(18.))
                            .pb(px(16.))
                            .child(btn_primary("hh-pay", "Record payment").icon(IconName::HandCoins).on_click(cx.listener(move |ws, _, w, cx| ws.record_payment(Some(l1.clone()), w, cx))))
                            .child(btn("hh-charge", "Add charge").on_click(cx.listener(move |ws, _, w, cx| ws.add_charge(l2.clone(), w, cx))))
                            .child(btn("hh-renew", "Renew").on_click(cx.listener(move |ws, _, w, cx| ws.renew_lease(l3.clone(), w, cx))))
                            .child(btn("hh-move", "Start move-out").icon(IconName::DoorOpen).on_click(self.on(cx, move |ws, w, cx| ws.go(Route::MoveOut(l4.clone()), w, cx)))),
                    )
            }
            None => {
                let mo = last.as_ref().and_then(|l| self.db.move_out_for_lease(&l.id).cloned());
                let vacant_since = last.as_ref().and_then(|l| l.end).map(|e| format!("Vacant since {}", fmt_date(e))).unwrap_or_else(|| "Never leased".into());
                let open_turnover = self.db.open_turnover_work(id);
                card().child(card_header("Vacant", Some(vacant_since.into()), div())).child(
                    div()
                        .p(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(muted(match u.readiness {
                            Readiness::MakeReady => format!("Make-ready in progress: {open_turnover} open turnover task(s). Complete them to mark the unit ready to rent."),
                            Readiness::Ready => "Ready to rent.".to_string(),
                            Readiness::OffMarket => "Off market: not counted as available.".to_string(),
                        }))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(btn_primary("v-lease", "Lease it").icon(IconName::KeyRound).on_click(cx.listener(move |ws, _, w, cx| ws.new_lease(Some(u5.clone()), w, cx))))
                                .child(readiness_btn(self, &uid, Readiness::Ready, u.readiness, cx))
                                .child(readiness_btn(self, &uid, Readiness::MakeReady, u.readiness, cx))
                                .child(readiness_btn(self, &uid, Readiness::OffMarket, u.readiness, cx))
                                .children(mo.map(|m| btn("v-mo", "Open move-out file").icon(IconName::DoorOpen).on_click(self.nav(Route::MoveOut(m.lease_id.clone()), cx)))),
                        ),
                )
            }
        };

        // Tabs.
        let tab = self.unit_tab;
        let seg = |label: &str, tb: UnitTab, cx: &mut Context<Self>| -> (SharedString, bool, Click) {
            (label.to_string().into(), tab == tb, self.on(cx, move |ws, _, cx| {
                ws.unit_tab = tb;
                cx.notify();
            }))
        };
        let docs_count = self.unit_attachments(id).len();
        let tabs = segmented(
            "unit-tabs",
            vec![
                seg(&format!("Leases ({})", history.len()), UnitTab::Leases, cx),
                seg("Payments & charges", UnitTab::Ledger, cx),
                seg(&format!("Inspections ({})", self.db.inspections.iter().filter(|i| i.unit_id == id).count()), UnitTab::Inspections, cx),
                seg("Work orders", UnitTab::WorkOrders, cx),
                seg(&format!("Documents ({docs_count})"), UnitTab::Documents, cx),
            ],
        );
        let body: AnyElement = match tab {
            UnitTab::Leases => {
                let rows = history
                    .iter()
                    .map(|l| {
                        Row::new(
                            format!("uh-{}", l.id),
                            vec![
                                text(self.db.tenant_name(&l.tenant_id)).font_weight(FontWeight::MEDIUM).into_any_element(),
                                muted(format!("{} – {}", fmt_date(l.start), l.end.map(fmt_date).unwrap_or_else(|| "MTM".into()))).into_any_element(),
                                figure(self.money(l.rent)).into_any_element(),
                                lease_pill(Db::lease_status(l, t)).into_any_element(),
                                owed(self, self.db.lease_balance(&l.id)),
                            ],
                        )
                        .on_click(self.nav(Route::Resident(l.tenant_id.clone()), cx))
                    })
                    .collect();
                card().child(table(vec![Col::flex("Resident", 2.), Col::flex("Term", 2.), Col::fixed("Rent", 100.).right(), Col::fixed("Status", 90.), Col::fixed("Balance", 100.).right()], rows, "No lease history.")).into_any_element()
            }
            UnitTab::Ledger => match lease.as_ref().or(last.as_ref()) {
                Some(l) => self.statement_card(&l.id, cx).into_any_element(),
                None => card().child(empty_state(IconName::Receipt, "No ledger yet", "Payments and charges appear once the unit is leased.", div())).into_any_element(),
            },
            UnitTab::Inspections => self.inspections_list(id, cx).into_any_element(),
            UnitTab::WorkOrders => {
                let mut wos: Vec<WorkOrder> = self.db.work_orders.iter().filter(|w| w.unit_id == id).cloned().collect();
                wos.sort_by(|a, b| b.opened.cmp(&a.opened));
                let rows = wos
                    .iter()
                    .map(|w| {
                        let wid = w.id.clone();
                        Row::new(
                            format!("uw-{}", w.id),
                            vec![
                                muted(fmt_date(w.opened)).into_any_element(),
                                stack(w.title.clone(), if w.turnover { "Make-ready".to_string() } else { w.notes.clone() }),
                                priority_pill(w.priority).into_any_element(),
                                status_pill(w.status).into_any_element(),
                                text(self.db.vendor_name(w.vendor_id.as_deref())).into_any_element(),
                                figure(w.cost.map(|c| self.money(c)).unwrap_or_else(|| "—".into())).into_any_element(),
                            ],
                        )
                        .on_click(self.on(cx, move |ws, win, cx| ws.edit_work_order(wid.clone(), win, cx)))
                    })
                    .collect();
                card().child(table(vec![Col::fixed("Opened", 100.), Col::flex("Issue", 3.), Col::fixed("Priority", 80.), Col::fixed("Status", 120.), Col::flex("Vendor", 2.), Col::fixed("Cost", 90.).right()], rows, "No work orders for this unit.")).into_any_element()
            }
            UnitTab::Documents => self.documents_card(self.unit_attachments(id), Some((LinkKind::Unit, id.to_string())), cx).into_any_element(),
        };

        div()
            .child(crumbs)
            .child(header)
            .child(facts_row)
            .child(household.mb(px(16.)))
            .child(div().mb(px(12.)).child(tabs))
            .child(body)
            .into_any_element()
    }

    /// Files linked to the unit, its leases, residents and inspections.
    pub fn unit_attachments(&self, unit: &str) -> Vec<Attachment> {
        let leases: Vec<&str> = self.db.leases.iter().filter(|l| l.unit_id == unit).map(|l| l.id.as_str()).collect();
        let inspections: Vec<&str> = self.db.inspections.iter().filter(|i| i.unit_id == unit).map(|i| i.id.as_str()).collect();
        self.db
            .attachments
            .iter()
            .filter(|a| match a.link {
                LinkKind::Unit => a.link_id == unit,
                LinkKind::Lease => leases.contains(&a.link_id.as_str()),
                LinkKind::Inspection => inspections.contains(&a.link_id.as_str()),
                _ => false,
            })
            .cloned()
            .collect()
    }

    pub fn documents_card(&self, files: Vec<Attachment>, attach_to: Option<(LinkKind, Id)>, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let rows = files
            .iter()
            .map(|a| {
                let (f, id) = (a.file.clone(), a.id.clone());
                let f2 = f.clone();
                let linked = match a.link {
                    LinkKind::Lease => "Lease",
                    LinkKind::Inspection => "Inspection photo",
                    LinkKind::Tenant => "Resident",
                    LinkKind::Unit => "Unit",
                    LinkKind::WorkOrder => "Work order",
                    LinkKind::Bill => "Bill",
                    LinkKind::Property => "Property",
                    LinkKind::Owner => "Owner",
                };
                Row::new(
                    format!("doc-{}", a.id),
                    vec![
                        div().flex().items_center().gap(px(8.)).child(icon(if a.is_image() { IconName::Image } else { IconName::FileText }, 14., p.muted)).child(div().truncate().child(a.name.clone())).into_any_element(),
                        muted(linked).into_any_element(),
                        muted(fmt_date(a.added)).into_any_element(),
                        div()
                            .flex()
                            .gap(px(2.))
                            .child(btn_icon(SharedString::from(format!("doc-open-{}", a.id)), IconName::ExternalLink, "Open").on_click(cx.listener(move |ws, _, _, cx| ws.open_attachment(f.clone(), cx))))
                            .child(btn_icon(SharedString::from(format!("doc-del-{}", a.id)), IconName::Trash, "Remove").on_click(cx.listener(move |ws, _, _, cx| ws.remove_attachment(id.clone(), cx))))
                            .into_any_element(),
                    ],
                )
                .on_click(self.on(cx, move |ws, _, cx| ws.open_attachment(f2.clone(), cx)))
            })
            .collect();
        let action: AnyElement = match attach_to {
            Some((kind, id)) => btn("docs-attach", "Attach file").icon(IconName::Paperclip).on_click(cx.listener(move |ws, _, w, cx| ws.attach_files(kind, id.clone(), w, cx))).into_any_element(),
            None => div().into_any_element(),
        };
        card()
            .child(card_header("Documents", Some("Signed leases, photos, invoices. Copied into the data folder and included in backups.".into()), action))
            .child(table(vec![Col::flex("File", 3.), Col::fixed("Linked to", 130.), Col::fixed("Added", 110.), Col::fixed("", 80.).right()], rows, "No documents yet."))
    }

    pub fn inspections_list(&self, unit: &str, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let mut list: Vec<Inspection> = self.db.inspections.iter().filter(|i| i.unit_id == unit).cloned().collect();
        list.sort_by(|a, b| b.date.cmp(&a.date));
        let mut col = div().flex().flex_col().gap(px(12.));
        if list.is_empty() {
            col = col.child(card().child(empty_state(IconName::ClipboardCheck, "No inspections yet", "Record move-in, move-out and routine inspections with condition notes and photos.", div())));
        }
        for i in list {
            col = col.child(self.inspection_card(&i, cx));
        }
        let _ = p;
        col
    }

    pub fn inspection_card(&self, i: &Inspection, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let damaged = i.items.iter().filter(|x| x.condition == Condition::Damaged).count();
        let fair = i.items.iter().filter(|x| x.condition == Condition::Fair).count();
        let photos: Vec<Attachment> = self.db.attachments.iter().filter(|a| a.link == LinkKind::Inspection && a.link_id == i.id).cloned().collect();
        let mut items = div().flex().flex_col();
        for it in &i.items {
            let tone = match it.condition {
                Condition::Good => Tone::Good,
                Condition::Fair => Tone::Warn,
                Condition::Damaged => Tone::Bad,
            };
            items = items.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(p.line)
                    .text_size(px(13.))
                    .child(div().w(px(190.)).child(it.area.clone()))
                    .child(div().w(px(80.)).child(pill(it.condition.label(), tone)))
                    .child(muted(it.notes.clone())),
            );
        }
        let mut gallery = div().flex().flex_wrap().gap(px(8.));
        for a in &photos {
            let f = a.file.clone();
            let path = self.store.attachment_path(&a.file);
            gallery = gallery.child(
                div()
                    .id(SharedString::from(format!("ph-{}", a.id)))
                    .size(px(96.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.line)
                    .bg(p.sunken)
                    .cursor_pointer()
                    .on_click(cx.listener(move |ws, _, _, cx| ws.open_attachment(f.clone(), cx)))
                    .child(if a.is_image() { img(path).size_full().object_fit(ObjectFit::Cover).into_any_element() } else { div().p(px(8.)).text_size(px(11.)).child(a.name.clone()).into_any_element() }),
            );
        }
        let (iid, iid2, iid3) = (i.id.clone(), i.id.clone(), i.id.clone());
        let (unit, lease, kind) = (i.unit_id.clone(), i.lease_id.clone(), i.kind);
        card()
            .child(card_header(
                format!("{} inspection · {}", i.kind.label(), fmt_date(i.date)),
                Some(format!("{} damaged · {} fair · {} photo(s){}", damaged, fair, photos.len(), if i.notes.is_empty() { String::new() } else { format!(" · {}", i.notes) }).into()),
                div()
                    .flex()
                    .gap(px(2.))
                    .child(btn(SharedString::from(format!("insp-edit-{}", i.id)), "Edit").on_click(cx.listener(move |ws, _, w, cx| ws.open_inspection(unit.clone(), lease.clone(), kind, None, Some(iid.clone()), w, cx))))
                    .child(btn_icon(SharedString::from(format!("insp-photo-{}", i.id)), IconName::Camera, "Add photos").on_click(cx.listener(move |ws, _, w, cx| ws.attach_files(LinkKind::Inspection, iid2.clone(), w, cx))))
                    .child(btn_icon(SharedString::from(format!("insp-del-{}", i.id)), IconName::Trash, "Delete").on_click(cx.listener(move |ws, _, _, cx| ws.delete_inspection(iid3.clone(), cx)))),
            ))
            .child(div().px(px(18.)).py(px(8.)).child(items))
            .when(!photos.is_empty(), |c| c.child(div().px(px(18.)).pb(px(16.)).child(gallery)))
    }

    pub fn missing(&mut self, msg: &str, cx: &mut Context<Self>) -> AnyElement {
        card().child(empty_state(IconName::CircleAlert, "Not found", msg, btn("missing-back", "Go back").on_click(self.on(cx, |ws, w, cx| ws.back(w, cx))))).into_any_element()
    }
}

fn readiness_btn(ws: &Workspace, unit: &Id, r: Readiness, current: Readiness, cx: &mut Context<Workspace>) -> impl IntoElement {
    let u = unit.clone();
    let b = btn(SharedString::from(format!("ready-{}", r.label())), r.label()).on_click(cx.listener(move |ws, _, _, cx| ws.set_readiness(u.clone(), r, cx)));
    let _ = ws;
    if r == current { b.disabled(true) } else { b }
}

pub fn fmt_num(v: Option<f64>) -> String {
    v.map(|x| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }).unwrap_or_else(|| "—".into())
}

/// Sort key so unit 2 comes before unit 10.
pub fn natural(s: &str) -> (u64, String) {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    (digits.parse().unwrap_or(u64::MAX), s.to_lowercase())
}
