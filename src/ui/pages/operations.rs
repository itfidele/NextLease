//! Maintenance, vendors and vendor bills.
use super::overview::{priority_pill, status_pill};
use crate::core::dates::*;
use crate::core::*;
use crate::core::model::Priority;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use chrono::Datelike;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl Workspace {
    pub fn render_maintenance(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let scoped: Vec<WorkOrder> = self.db.work_orders.iter().filter(|w| self.db.unit_in_scope(&w.unit_id, self.scope())).cloned().collect();
        let open: Vec<&WorkOrder> = scoped.iter().filter(|w| w.status != WoStatus::Completed).collect();
        let urgent = open.iter().filter(|w| w.priority == Priority::Urgent).count();
        let avg = if open.is_empty() { 0 } else { open.iter().map(|w| days_between(w.opened, t).max(0)).sum::<i64>() / open.len() as i64 };
        let spend: Money = scoped.iter().filter(|w| w.status == WoStatus::Completed && w.closed.is_some_and(|c| c.year() == t.year())).filter_map(|w| w.cost).sum();
        let header = page_header("Maintenance", "Work orders, vendors on the job, and repair spend.", btn_primary("mt-new", "New work order").icon(IconName::Plus).on_click(cx.listener(|ws, _, w, cx| ws.new_work_order(None, w, cx))));
        let kpis = div()
            .flex()
            .gap(px(12.))
            .mb(px(16.))
            .child(kpi("mt-open", "Open", open.len().to_string(), format!("{} waiting on parts", open.iter().filter(|w| w.status == WoStatus::Waiting).count()), None, None))
            .child(kpi("mt-urgent", "Urgent", urgent.to_string(), "needs attention today", (urgent > 0).then_some(p.bad), None))
            .child(kpi("mt-age", "Average days open", avg.to_string(), "across open work orders", None, None))
            .child(kpi("mt-spend", "Repair spend YTD", self.cur().fmt_whole(spend), format!("completed in {}", t.year()), None, None));
        let filter = self.wo_filter;
        let seg = |label: &str, f: WoFilter, cx: &mut Context<Self>| -> (SharedString, bool, Click) {
            (label.to_string().into(), filter == f, self.on(cx, move |ws, _, cx| {
                ws.wo_filter = f;
                cx.notify();
            }))
        };
        let mut list: Vec<&WorkOrder> = scoped
            .iter()
            .filter(|w| match filter {
                WoFilter::Open => w.status != WoStatus::Completed,
                WoFilter::Completed => w.status == WoStatus::Completed,
                WoFilter::All => true,
            })
            .collect();
        list.sort_by(|a, b| (a.status == WoStatus::Completed).cmp(&(b.status == WoStatus::Completed)).then(b.priority.cmp(&a.priority)).then(b.opened.cmp(&a.opened)));
        let rows = list
            .iter()
            .map(|w| {
                let (w1, w2, w3) = (w.id.clone(), w.id.clone(), w.id.clone());
                let mut actions = div().flex().gap(px(2.));
                if w.status != WoStatus::Completed {
                    actions = actions.child(btn(SharedString::from(format!("wo-done-{}", w.id)), "Complete").on_click(cx.listener(move |ws, _, win, cx| {
                        cx.stop_propagation();
                        ws.complete_work_order(w1.clone(), win, cx)
                    })));
                }
                actions = actions.child(btn_icon(SharedString::from(format!("wo-del-{}", w.id)), IconName::Trash, "Delete").on_click(cx.listener(move |ws, _, _, cx| {
                    cx.stop_propagation();
                    ws.delete_work_order(w2.clone(), cx)
                })));
                let age = days_between(w.opened, w.closed.unwrap_or(t)).max(0);
                Row::new(
                    format!("wo-{}", w.id),
                    vec![
                        muted(fmt_date(w.opened)).into_any_element(),
                        stack(w.title.clone(), if w.turnover { format!("Make-ready · {}", w.notes) } else { w.notes.clone() }),
                        text(self.db.unit_label(&w.unit_id)).truncate().into_any_element(),
                        priority_pill(w.priority).into_any_element(),
                        status_pill(w.status).into_any_element(),
                        text(self.db.vendor_name(w.vendor_id.as_deref())).truncate().into_any_element(),
                        muted(format!("{age}d")).into_any_element(),
                        figure(w.cost.map(|c| self.money(c)).unwrap_or_else(|| "—".into())).into_any_element(),
                        actions.into_any_element(),
                    ],
                )
                .on_click(self.on(cx, move |ws, win, cx| ws.edit_work_order(w3.clone(), win, cx)))
            })
            .collect();
        div()
            .child(header)
            .child(kpis)
            .child(div().mb(px(14.)).child(segmented("wo-filter", vec![seg("Open", WoFilter::Open, cx), seg("Completed", WoFilter::Completed, cx), seg("All", WoFilter::All, cx)])))
            .child(card().child(table(
                vec![
                    Col::fixed("Opened", 100.),
                    Col::flex("Issue", 3.),
                    Col::flex("Unit", 2.),
                    Col::fixed("Priority", 80.),
                    Col::fixed("Status", 125.),
                    Col::flex("Vendor", 1.8),
                    Col::fixed("Age", 50.).right(),
                    Col::fixed("Cost", 95.).right(),
                    Col::fixed("", 130.).right(),
                ],
                rows,
                "No work orders match.",
            )))
            .into_any_element()
    }

    pub fn render_vendors(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let bills_tab = self.vendors_bills;
        let unpaid: Money = self.db.bills.iter().map(|b| (b.amount - self.db.bill_paid(&b.id)).max(Money::ZERO)).sum();
        let overdue: Money = self.db.bills.iter().filter(|b| self.db.bill_status(b, t) == ledger::BillStatus::Overdue).map(|b| b.amount - self.db.bill_paid(&b.id)).sum();
        let paid_month: Money = self.db.bill_payments.iter().filter(|x| period_of(x.date) == period_of(t)).map(|x| x.amount).sum();
        let header = page_header(
            "Vendors & bills",
            "Contractors, their invoices, and what you've actually paid them.",
            div()
                .flex()
                .gap(px(8.))
                .child(btn("vd-add", "Add vendor").icon(IconName::UserPlus).on_click(cx.listener(|ws, _, w, cx| ws.new_vendor(w, cx))))
                .child(btn_primary("vd-bill", "New bill").icon(IconName::FileText).on_click(cx.listener(|ws, _, w, cx| ws.new_bill(None, w, cx)))),
        );
        let kpis = div()
            .flex()
            .gap(px(12.))
            .mb(px(16.))
            .child(kpi("vb-unpaid", "Unpaid bills", self.money(unpaid), format!("{} open", self.db.bills.iter().filter(|b| self.db.bill_status(b, t) != ledger::BillStatus::Paid).count()), None, Some(self.on(cx, |ws, _, cx| {
                ws.vendors_bills = true;
                ws.bill_filter = BillFilter::Unpaid;
                cx.notify();
            }))))
            .child(kpi("vb-overdue", "Overdue", self.money(overdue), "past due date", overdue.is_positive().then_some(p.bad), None))
            .child(kpi("vb-paid", "Paid this month", self.money(paid_month), fmt_period(&period_of(t)), None, None))
            .child(kpi("vb-count", "Vendors", self.db.vendors.len().to_string(), "on file", None, None));
        let tabs = segmented(
            "vendor-tabs",
            vec![
                ("Vendors".into(), !bills_tab, self.on(cx, |ws, _, cx| {
                    ws.vendors_bills = false;
                    cx.notify();
                })),
                ("Bills".into(), bills_tab, self.on(cx, |ws, _, cx| {
                    ws.vendors_bills = true;
                    cx.notify();
                })),
            ],
        );
        let body: AnyElement = if !bills_tab {
            let rows = self
                .db
                .vendors
                .iter()
                .map(|v| {
                    let (v1, v2, v3) = (v.id.clone(), v.id.clone(), v.id.clone());
                    let open = self.db.vendor_open_bills(&v.id);
                    Row::new(
                        format!("vd-{}", v.id),
                        vec![
                            stack(v.name.clone(), v.email.clone()),
                            text(if v.trade.is_empty() { "—".into() } else { v.trade.clone() }).into_any_element(),
                            text(if v.phone.is_empty() { "—".into() } else { v.phone.clone() }).into_any_element(),
                            figure(self.db.work_orders.iter().filter(|w| w.vendor_id.as_deref() == Some(v.id.as_str())).count().to_string()).into_any_element(),
                            figure(self.money(open)).when(open.is_positive(), |d| d.text_color(p.warn)).into_any_element(),
                            figure(self.money(self.db.vendor_paid_in_year(&v.id, t.year()))).font_weight(FontWeight::MEDIUM).into_any_element(),
                            div()
                                .flex()
                                .gap(px(2.))
                                .child(btn(SharedString::from(format!("vd-nb-{}", v.id)), "New bill").on_click(cx.listener(move |ws, _, w, cx| ws.new_bill(Some(v1.clone()), w, cx))))
                                .child(btn_icon(SharedString::from(format!("vd-ed-{}", v.id)), IconName::Pencil, "Edit").on_click(cx.listener(move |ws, _, w, cx| ws.vendor_form(Some(v2.clone()), w, cx))))
                                .child(btn_icon(SharedString::from(format!("vd-dl-{}", v.id)), IconName::Trash, "Delete").on_click(cx.listener(move |ws, _, _, cx| ws.delete_vendor(v3.clone(), cx))))
                                .into_any_element(),
                        ],
                    )
                })
                .collect();
            card()
                .child(table(
                    vec![Col::flex("Vendor", 3.), Col::fixed("Trade", 110.), Col::fixed("Phone", 130.), Col::fixed("Jobs", 60.).right(), Col::fixed("Open bills", 110.).right(), Col::fixed("Paid YTD", 110.).right(), Col::fixed("", 170.).right()],
                    rows,
                    "No vendors yet.",
                ))
                .into_any_element()
        } else {
            let filter = self.bill_filter;
            let seg = |label: &str, f: BillFilter, cx: &mut Context<Self>| -> (SharedString, bool, Click) {
                (label.to_string().into(), filter == f, self.on(cx, move |ws, _, cx| {
                    ws.bill_filter = f;
                    cx.notify();
                }))
            };
            let mut bills: Vec<Bill> = self
                .db
                .bills
                .iter()
                .filter(|b| self.scope().is_none_or(|s| s == b.property_id))
                .filter(|b| {
                    let paid = self.db.bill_status(b, t) == ledger::BillStatus::Paid;
                    match filter {
                        BillFilter::Unpaid => !paid,
                        BillFilter::Paid => paid,
                        BillFilter::All => true,
                    }
                })
                .cloned()
                .collect();
            bills.sort_by(|a, b| a.due.cmp(&b.due).reverse());
            if filter == BillFilter::Unpaid {
                bills.reverse();
            }
            let rows = bills
                .iter()
                .map(|b| {
                    let st = self.db.bill_status(b, t);
                    let paid = self.db.bill_paid(&b.id);
                    let (b1, b2, b3) = (b.id.clone(), b.id.clone(), b.id.clone());
                    let mut actions = div().flex().gap(px(2.));
                    if st != ledger::BillStatus::Paid {
                        actions = actions.child(btn_primary(SharedString::from(format!("bl-pay-{}", b.id)), "Pay").on_click(cx.listener(move |ws, _, w, cx| ws.pay_bill(b1.clone(), w, cx))));
                    }
                    actions = actions
                        .child(btn_icon(SharedString::from(format!("bl-ed-{}", b.id)), IconName::Pencil, "Edit").on_click(cx.listener(move |ws, _, w, cx| ws.bill_form(Some(b2.clone()), None, w, cx))))
                        .child(btn_icon(SharedString::from(format!("bl-dl-{}", b.id)), IconName::Trash, "Delete").on_click(cx.listener(move |ws, _, _, cx| ws.delete_bill(b3.clone(), cx))));
                    Row::new(
                        format!("bl-{}", b.id),
                        vec![
                            muted(fmt_date(b.date)).into_any_element(),
                            stack(self.db.vendor_name(Some(&b.vendor_id)), if b.invoice_no.is_empty() { b.memo.clone() } else { format!("{} · inv. {}", b.memo, b.invoice_no) }),
                            text(self.db.property_name(&b.property_id)).truncate().into_any_element(),
                            muted(fmt_date(b.due)).into_any_element(),
                            figure(self.money(b.amount)).into_any_element(),
                            figure(self.money(paid)).text_color(p.muted).into_any_element(),
                            pill(
                                st.label(),
                                match st {
                                    ledger::BillStatus::Paid => Tone::Good,
                                    ledger::BillStatus::Overdue => Tone::Bad,
                                    ledger::BillStatus::Partial => Tone::Info,
                                    ledger::BillStatus::Open => Tone::Warn,
                                },
                            )
                            .into_any_element(),
                            actions.into_any_element(),
                        ],
                    )
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(segmented("bill-filter", vec![seg("Unpaid", BillFilter::Unpaid, cx), seg("Paid", BillFilter::Paid, cx), seg("All", BillFilter::All, cx)]))
                .child(card().child(table(
                    vec![Col::fixed("Date", 100.), Col::flex("Vendor & memo", 3.), Col::flex("Property", 2.), Col::fixed("Due", 100.), Col::fixed("Amount", 100.).right(), Col::fixed("Paid", 100.).right(), Col::fixed("Status", 90.), Col::fixed("", 130.).right()],
                    rows,
                    "No bills here.",
                )))
                .into_any_element()
        };
        div().child(header).child(kpis).child(div().mb(px(14.)).child(tabs)).child(body).into_any_element()
    }
}
