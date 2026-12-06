//! Rent ledger: resident statements and month activity.
use super::actions::owed;
use crate::core::dates::*;
use crate::core::*;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl Workspace {
    /// Statement with running balance and actions; used on the ledger, unit and resident files.
    pub fn statement_card(&self, lease_id: &str, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let Some(l) = self.db.lease(lease_id).cloned() else { return div() };
        let mut rows = self.db.statement(lease_id);
        rows.reverse();
        let bal = self.db.lease_balance(lease_id);
        let receipts: std::collections::HashMap<String, Option<u32>> = self.db.payments.iter().filter(|x| x.lease_id == lease_id).map(|x| (x.id.clone(), x.receipt_no)).collect();
        let table_rows = rows
            .iter()
            .map(|r| {
                let (rid, is_payment) = (r.id.clone(), r.is_payment);
                let rid2 = rid.clone();
                let has_receipt = receipts.get(&r.id).is_some_and(|n| n.is_some());
                let mut actions = div().flex().gap(px(2.));
                if has_receipt {
                    actions = actions.child(btn_icon(SharedString::from(format!("rcpt-{}", r.id)), IconName::Printer, "Print receipt").on_click(cx.listener(move |ws, _, _, cx| ws.print_receipt(rid2.clone(), cx))));
                }
                actions = actions.child(btn_icon(SharedString::from(format!("rm-{}", r.id)), IconName::Trash, "Remove").on_click(cx.listener(move |ws, _, _, cx| ws.remove_ledger_row(rid.clone(), is_payment, cx))));
                let charge_neg = r.charge.is_some_and(|c| c.is_negative());
                Row::new(
                    format!("st-{}", r.id),
                    vec![
                        muted(fmt_date(r.date)).into_any_element(),
                        div().flex().items_center().gap(px(8.)).min_w(px(0.)).child(icon(if r.is_payment { IconName::HandCoins } else { IconName::Receipt }, 13., if r.is_payment { p.good } else { p.faint })).child(div().truncate().child(r.description.clone())).into_any_element(),
                        figure(r.charge.map(|c| self.money(c)).unwrap_or_default()).when(charge_neg, |d| d.text_color(p.good)).into_any_element(),
                        figure(r.payment.map(|c| self.money(c)).unwrap_or_default()).text_color(p.good).into_any_element(),
                        figure(self.money(r.balance)).font_weight(FontWeight::MEDIUM).into_any_element(),
                        actions.into_any_element(),
                    ],
                )
            })
            .collect();
        let (l1, l2, l3, l4) = (l.id.clone(), l.id.clone(), l.id.clone(), l.id.clone());
        let tenant = self.db.tenant_name(&l.tenant_id);
        let csv_name = format!("statement-{}.csv", tenant.to_lowercase().replace(' ', "-"));
        let pdf_name = format!("statement-{}.pdf", tenant.to_lowercase().replace(' ', "-"));
        card()
            .child(card_header(
                format!("Statement · {tenant}"),
                Some(format!("{} · deposit held {}", self.db.unit_label(&l.unit_id), self.money(self.db.deposit_held(&l.id))).into()),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().mr(px(8.)).flex().flex_col().items_end().child(small_caps("Balance")).child(owed(self, bal)))
                    .child(btn_primary(SharedString::from(format!("sp-{lease_id}")), "Record payment").icon(IconName::HandCoins).on_click(cx.listener(move |ws, _, w, cx| ws.record_payment(Some(l1.clone()), w, cx))))
                    .child(btn(SharedString::from(format!("sc-{lease_id}")), "Charge").icon(IconName::Plus).on_click(cx.listener(move |ws, _, w, cx| ws.add_charge(l2.clone(), w, cx))))
                    .child(btn_icon(SharedString::from(format!("spdf-{lease_id}")), IconName::Printer, "Print statement").on_click(cx.listener(move |ws, _, _, cx| {
                        let b = docs::resident_statement(&ws.db, &l3, today());
                        ws.open_document(&pdf_name, b, cx);
                    })))
                    .child(btn_icon(SharedString::from(format!("scsv-{lease_id}")), IconName::Download, "Export CSV").on_click(cx.listener(move |ws, _, w, cx| {
                        let rows = csvio::resident_statement(&ws.db, &l4);
                        ws.export_csv(&csv_name, rows, w, cx)
                    }))),
            ))
            .child(table(
                vec![Col::fixed("Date", 110.), Col::flex("Description", 4.), Col::fixed("Charge", 110.).right(), Col::fixed("Payment", 110.).right(), Col::fixed("Balance", 110.).right(), Col::fixed("", 70.).right()],
                table_rows,
                "No transactions yet.",
            ))
    }

    pub fn render_ledger(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let late = self.db.late_fee_candidates(t).len();
        let header = page_header(
            "Rent ledger",
            "Rent posts automatically each month; the first month is prorated by day.",
            div()
                .flex()
                .gap(px(8.))
                .child(btn("lg-late", &if late > 0 { format!("Assess late fees ({late})") } else { "Assess late fees".into() }).icon(IconName::Clock).on_click(cx.listener(|ws, _, _, cx| ws.assess_late_fees(cx))))
                .child(btn_primary("lg-pay", "Record payment").icon(IconName::HandCoins).on_click(cx.listener(|ws, _, w, cx| ws.record_payment(None, w, cx)))),
        );
        let activity = self.ledger_activity;
        let tabs = segmented(
            "ledger-tabs",
            vec![
                ("Resident statements".into(), !activity, self.on(cx, |ws, _, cx| {
                    ws.ledger_activity = false;
                    cx.notify();
                })),
                ("Month activity".into(), activity, self.on(cx, |ws, _, cx| {
                    ws.ledger_activity = true;
                    cx.notify();
                })),
            ],
        );
        if self.db.leases.is_empty() {
            return div().child(header).child(card().child(empty_state(IconName::Receipt, "No leases yet", "Create a lease and its rent will post here automatically.", div()))).into_any_element();
        }
        let body: AnyElement = if activity {
            self.ledger_activity_view(cx)
        } else {
            // Master list of leases with search, statement on the right.
            let q = self.ledger_search.read(cx).value().to_lowercase();
            let mut leases: Vec<Lease> = self.db.leases.iter().filter(|l| self.db.lease_in_scope(l, self.scope())).cloned().collect();
            leases.sort_by(|a, b| Db::lease_status(a, t).cmp(&Db::lease_status(b, t)).then(self.db.lease_balance(&b.id).cmp(&self.db.lease_balance(&a.id))));
            let selected = self
                .ledger_lease
                .clone()
                .filter(|id| leases.iter().any(|l| &l.id == id))
                .or_else(|| leases.first().map(|l| l.id.clone()));
            let mut list = div().id("ledger-list").flex().flex_col().max_h(px(640.)).overflow_y_scroll();
            for l in leases.iter().filter(|l| q.is_empty() || format!("{} {}", self.db.tenant_name(&l.tenant_id), self.db.unit_label(&l.unit_id)).to_lowercase().contains(&q)) {
                let active = selected.as_deref() == Some(l.id.as_str());
                let bal = self.db.lease_balance(&l.id);
                let st = Db::lease_status(l, t);
                let lid = l.id.clone();
                list = list.child(
                    div()
                        .id(SharedString::from(format!("ll-{}", l.id)))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(14.))
                        .py(px(10.))
                        .border_b_1()
                        .border_color(p.line)
                        .border_l_2()
                        .border_color(if active { p.accent } else { p.line })
                        .when(active, |d| d.bg(p.accent_soft))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.hover))
                        .on_click(self.on(cx, move |ws, _, cx| {
                            ws.ledger_lease = Some(lid.clone());
                            cx.notify();
                        }))
                        .child(div().flex_1().min_w(px(0.)).child(stack(self.db.tenant_name(&l.tenant_id), format!("{}{}", self.db.unit_label(&l.unit_id), if st == LeaseStatus::Active { String::new() } else { format!(" · {}", st.label()) }))))
                        .child(owed(self, bal)),
                );
            }
            div()
                .flex()
                .gap(px(16.))
                .items_start()
                .child(card().w(px(320.)).flex_shrink_0().child(div().p(px(10.)).border_b_1().border_color(p.line).child(Input::new(&self.ledger_search).prefix(icon(IconName::Search, 14., p.muted)).cleanable(true))).child(list))
                .child(div().flex_1().min_w(px(0.)).children(selected.map(|s| self.statement_card(&s, cx))))
                .into_any_element()
        };
        div().child(header).child(div().mb(px(14.)).child(tabs)).child(body).into_any_element()
    }

    fn ledger_activity_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let period = self.ledger_period.clone();
        let scope = self.scope.clone();
        struct Item {
            date: chrono::NaiveDate,
            lease: Id,
            kind: String,
            memo: String,
            amount: Money,
            payment: bool,
        }
        let in_scope = |lease_id: &str| self.db.lease(lease_id).is_some_and(|l| self.db.lease_in_scope(l, scope.as_deref()));
        let mut items: Vec<Item> = self
            .db
            .charges
            .iter()
            .filter(|c| period_of(c.date) == period && in_scope(&c.lease_id))
            .map(|c| Item { date: c.date, lease: c.lease_id.clone(), kind: c.kind.label().into(), memo: c.memo.clone(), amount: c.amount, payment: false })
            .chain(self.db.payments.iter().filter(|x| period_of(x.date) == period && in_scope(&x.lease_id)).map(|x| Item {
                date: x.date,
                lease: x.lease_id.clone(),
                kind: if x.amount.is_negative() { "Refund".into() } else if x.applies_to == AppliesTo::Deposit { "Deposit received".into() } else { "Payment".into() },
                memo: ledger::payment_description(x),
                amount: x.amount,
                payment: true,
            }))
            .collect();
        items.sort_by(|a, b| b.date.cmp(&a.date));
        let charged: Money = items.iter().filter(|i| !i.payment).map(|i| i.amount).sum();
        let received: Money = items.iter().filter(|i| i.payment).map(|i| i.amount).sum();
        let rows = items
            .iter()
            .enumerate()
            .map(|(n, i)| {
                let l = self.db.lease(&i.lease).cloned();
                let tid = l.as_ref().map(|l| l.tenant_id.clone()).unwrap_or_default();
                Row::new(
                    format!("act-{n}"),
                    vec![
                        muted(fmt_date(i.date)).into_any_element(),
                        stack(l.as_ref().map(|l| self.db.tenant_name(&l.tenant_id)).unwrap_or_default(), l.as_ref().map(|l| self.db.unit_label(&l.unit_id)).unwrap_or_default()),
                        pill(i.kind.clone(), if i.payment { Tone::Good } else { Tone::Neutral }).into_any_element(),
                        muted(i.memo.clone()).truncate().into_any_element(),
                        figure(if i.payment { format!("−{}", self.money(i.amount)) } else { self.money(i.amount) }).text_color(if i.payment { p.good } else { p.ink }).into_any_element(),
                    ],
                )
                .on_click(self.nav(Route::Resident(tid), cx))
            })
            .collect();
        let prev = self.on(cx, |ws, _, cx| {
            ws.ledger_period = add_months_period(&ws.ledger_period, -1);
            cx.notify();
        });
        let next = self.on(cx, |ws, _, cx| {
            ws.ledger_period = add_months_period(&ws.ledger_period, 1);
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(month_switcher("lg-month", fmt_period(&period), prev, next))
                    .child(div().flex_1())
                    .child(div().flex().gap(px(18.)).child(div().flex().gap(px(6.)).child(muted("Charged")).child(figure(self.money(charged)).font_weight(FontWeight::SEMIBOLD))).child(div().flex().gap(px(6.)).child(muted("Received")).child(figure(self.money(received)).font_weight(FontWeight::SEMIBOLD).text_color(p.good)))),
            )
            .child(card().child(table(vec![Col::fixed("Date", 110.), Col::flex("Resident", 2.5), Col::fixed("Type", 140.), Col::flex("Detail", 3.), Col::fixed("Amount", 120.).right()], rows, "No activity this month.")))
            .into_any_element()
    }
}
