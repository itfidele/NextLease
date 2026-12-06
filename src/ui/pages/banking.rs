//! Bank accounts, the register, and reconciliation.
use crate::core::dates::*;
use crate::core::*;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Disableable;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::collections::HashSet;

impl Workspace {
    pub fn render_banking(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let header = page_header(
            "Banking",
            "Every deposit and payment, matched to your bank statement each month.",
            btn_primary("bk-add", "Add account").icon(IconName::Plus).on_click(cx.listener(|ws, _, w, cx| ws.bank_form(None, w, cx))),
        );
        if self.db.bank_accounts.is_empty() {
            return div()
                .child(header)
                .child(card().child(empty_state(IconName::Landmark, "Add your operating account", "Enter the balance from your latest bank statement. Payments you record flow into its register for reconciliation.", btn_primary("bk-empty", "Add account").on_click(cx.listener(|ws, _, w, cx| ws.bank_form(None, w, cx))))))
                .into_any_element();
        }
        let selected = self.bank_account.clone().filter(|id| self.db.bank_account(id).is_some()).unwrap_or_else(|| self.db.bank_accounts[0].id.clone());
        let mut strip = div().flex().gap(px(12.)).mb(px(16.));
        for a in self.db.bank_accounts.clone() {
            let active = a.id == selected;
            let last = self.db.last_reconciliation(&a.id).map(|r| format!("Reconciled through {}", fmt_date(r.statement_date))).unwrap_or_else(|| "Never reconciled".into());
            let uncleared = self.db.bank_register(&a.id).iter().filter(|i| i.cleared.is_none()).count();
            let aid = a.id.clone();
            strip = strip.child(
                div()
                    .id(SharedString::from(format!("acct-{}", a.id)))
                    .w(px(320.))
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if active { p.accent } else { p.line })
                    .cursor_pointer()
                    .hover(|s| s.border_color(p.accent))
                    .on_click(self.on(cx, move |ws, _, cx| {
                        ws.bank_account = Some(aid.clone());
                        cx.notify();
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().flex().items_center().gap(px(8.)).child(icon(IconName::Landmark, 15., if active { p.accent } else { p.muted })).child(div().font_weight(FontWeight::SEMIBOLD).child(if a.last4.is_empty() { a.name.clone() } else { format!("{} ••{}", a.name, a.last4) })).child(div().flex_1()).child(muted(a.institution.clone()).text_size(px(12.))))
                    .child(figure(self.money(self.db.bank_balance(&a.id))).text_size(px(24.)).font_weight(FontWeight::SEMIBOLD))
                    .child(div().flex().justify_between().text_size(px(12.)).child(muted(format!("Cleared {}", self.money(self.db.bank_cleared_balance(&a.id))))).child(muted(format!("{uncleared} uncleared"))))
                    .child(muted(last).text_size(px(12.))),
            );
        }
        let acct = self.db.bank_account(&selected).cloned().unwrap();
        let items = self.db.bank_register(&selected);
        let mut running = acct.opening_balance;
        let mut rows: Vec<Row> = Vec::new();
        let opening_row = Row::new(
            "bk-open",
            vec![muted(fmt_date(acct.opening_date)).into_any_element(), stack("Opening balance", "From the bank statement"), div().into_any_element(), div().into_any_element(), figure(self.money(running)).into_any_element(), div().into_any_element()],
        );
        let mut lines = Vec::new();
        for i in &items {
            running += i.amount;
            lines.push((i.clone(), running));
        }
        for (i, bal) in lines.into_iter().rev() {
            rows.push(Row::new(
                format!("bk-{}", i.id),
                vec![
                    muted(fmt_date(i.date)).into_any_element(),
                    stack(i.description.clone(), i.detail.clone()),
                    figure(if i.amount.is_positive() { self.money(i.amount) } else { String::new() }).text_color(p.good).into_any_element(),
                    figure(if i.amount.is_negative() { self.money(-i.amount) } else { String::new() }).into_any_element(),
                    figure(self.money(bal)).font_weight(FontWeight::MEDIUM).into_any_element(),
                    if i.cleared.is_some() { icon(IconName::CircleCheck, 14., p.good).into_any_element() } else { div().into_any_element() },
                ],
            ));
        }
        rows.push(opening_row);
        let (a1, a2, a3) = (selected.clone(), selected.clone(), selected.clone());
        let register = card()
            .child(card_header(
                "Register",
                Some(format!("Book balance {} · cleared {}", self.money(self.db.bank_balance(&selected)), self.money(self.db.bank_cleared_balance(&selected))).into()),
                div()
                    .flex()
                    .gap(px(6.))
                    .child(btn("bk-csv", "Export CSV").icon(IconName::Download).on_click(cx.listener(move |ws, _, w, cx| {
                        let rows = csvio::bank_register(&ws.db, &a1);
                        ws.export_csv(&format!("bank-register-{}.csv", iso(today())), rows, w, cx)
                    })))
                    .child(btn("bk-edit", "Edit account").icon(IconName::Pencil).on_click(cx.listener(move |ws, _, w, cx| ws.bank_form(Some(a2.clone()), w, cx))))
                    .child(btn_primary("bk-rec", "Reconcile").icon(IconName::Scale).on_click(self.nav(Route::Reconcile(a3), cx))),
            ))
            .child(table(vec![Col::fixed("Date", 110.), Col::flex("Description", 4.), Col::fixed("Deposit", 110.).right(), Col::fixed("Withdrawal", 110.).right(), Col::fixed("Balance", 120.).right(), Col::fixed("Cleared", 70.).right()], rows, ""));
        let mut recs: Vec<Reconciliation> = self.db.reconciliations.iter().filter(|r| r.bank_account_id == selected).cloned().collect();
        recs.sort_by(|a, b| b.statement_date.cmp(&a.statement_date));
        let latest = recs.first().map(|r| r.id.clone());
        let rec_rows = recs
            .iter()
            .map(|r| {
                let (r1, r2) = (r.id.clone(), r.id.clone());
                let acct_id = selected.clone();
                let is_latest = latest.as_deref() == Some(r.id.as_str());
                Row::new(
                    format!("rec-{}", r.id),
                    vec![
                        text(fmt_date(r.statement_date)).font_weight(FontWeight::MEDIUM).into_any_element(),
                        figure(self.money(r.statement_balance)).into_any_element(),
                        muted(format!("{}", r.cleared_count)).into_any_element(),
                        muted(fmt_date(r.completed_on)).into_any_element(),
                        div()
                            .flex()
                            .gap(px(2.))
                            .child(btn_icon(SharedString::from(format!("rec-pdf-{}", r.id)), IconName::Printer, "Reconciliation report").on_click(cx.listener(move |ws, _, _, cx| {
                                let items = ws.db.bank_register(&acct_id);
                                let b = docs::reconciliation_report(&ws.db, &r1, &items);
                                ws.open_document(&format!("reconciliation-{}.pdf", r1), b, cx);
                            })))
                            .when(is_latest, |d| {
                                d.child(btn_icon(SharedString::from(format!("rec-undo-{}", r.id)), IconName::RotateCcw, "Undo reconciliation").on_click(cx.listener(move |ws, _, _, cx| {
                                    let rid = r2.clone();
                                    ws.confirm("Undo reconciliation", "Its items become uncleared again so you can redo it.", "Undo", true, move |ws, _, cx| {
                                        let rid = rid.clone();
                                        ws.commit("Reconciliation undone", cx, |db| {
                                            db.undo_reconciliation(&rid);
                                            Ok(())
                                        });
                                    }, cx);
                                })))
                            })
                            .into_any_element(),
                    ],
                )
            })
            .collect();
        let history = card().child(card_header("Reconciliations", None, div())).child(table(vec![Col::fixed("Statement", 110.), Col::flex("Balance", 1.).right(), Col::fixed("Items", 70.).right(), Col::fixed("Completed", 110.), Col::fixed("", 76.).right()], rec_rows, "No reconciliations yet."));
        div()
            .child(header)
            .child(strip)
            .child(div().flex().gap(px(16.)).items_start().child(div().flex_1().min_w(px(0.)).child(register)).child(div().w(px(460.)).flex_shrink_0().child(history)))
            .into_any_element()
    }

    pub fn prepare_recon(&mut self, account: Id, window: &mut Window, cx: &mut Context<Self>) {
        if self.recon.as_ref().is_some_and(|r| r.account == account) {
            return;
        }
        let last = self.db.last_reconciliation(&account).map(|r| r.statement_date);
        let suggested = match last {
            Some(d) => period_end(&add_months_period(&period_of(d), 1)),
            None => period_end(&add_months_period(&period_of(today()), -1)),
        }
        .min(today());
        let date_v = iso(suggested);
        let date = cx.new(|cx| InputState::new(window, cx).default_value(date_v));
        let balance = cx.new(|cx| InputState::new(window, cx).placeholder("Ending balance on the statement"));
        let subs_date = cx.subscribe_in(&date, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        let subs_bal = cx.subscribe_in(&balance, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        subs_date.detach();
        subs_bal.detach();
        self.recon = Some(ReconState { account, date, balance, selected: HashSet::new() });
    }

    pub fn render_reconcile(&mut self, account: &str, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(acct) = self.db.bank_account(account).cloned() else { return self.missing("That account no longer exists.", cx) };
        let Some(state) = self.recon.as_ref() else { return div().into_any_element() };
        let date = parse_date(&state.date.read(cx).value());
        let statement = Money::parse(&state.balance.read(cx).value());
        let selected = state.selected.clone();
        let (date_input, bal_input) = (state.date.clone(), state.balance.clone());
        let items: Vec<ledger::BankItem> = self.db.bank_register(account).into_iter().filter(|i| i.cleared.is_none() && date.is_none_or(|d| i.date <= d)).collect();
        let begin = self.db.bank_cleared_balance(account);
        let picked: Vec<&ledger::BankItem> = items.iter().filter(|i| selected.contains(&(i.kind, i.id.clone()))).collect();
        let deposits: Money = picked.iter().filter(|i| i.amount.is_positive()).map(|i| i.amount).sum();
        let withdrawals: Money = picked.iter().filter(|i| i.amount.is_negative()).map(|i| i.amount).sum();
        let cleared = begin + deposits + withdrawals;
        let diff = statement.map(|s| s - cleared);
        let balanced = diff == Some(Money::ZERO) && date.is_some();

        let group = |title: &str, positive: bool, ws: &Self, cx: &mut Context<Self>| {
            let list: Vec<&ledger::BankItem> = items.iter().filter(|i| i.amount.is_positive() == positive).collect();
            let all = !list.is_empty() && list.iter().all(|i| selected.contains(&(i.kind, i.id.clone())));
            let keys: Vec<(ledger::BankItemKind, Id)> = list.iter().map(|i| (i.kind, i.id.clone())).collect();
            let mut col = div().flex().flex_col();
            for i in &list {
                let key = (i.kind, i.id.clone());
                let on = selected.contains(&key);
                col = col.child(
                    div()
                        .id(SharedString::from(format!("ri-{}", i.id)))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(16.))
                        .py(px(9.))
                        .border_b_1()
                        .border_color(p.line)
                        .cursor_pointer()
                        .when(on, |d| d.bg(p.good_soft.opacity(0.5)))
                        .hover(|s| s.bg(p.hover))
                        .on_click(ws.on(cx, move |ws, _, cx| {
                            if let Some(r) = &mut ws.recon {
                                if !r.selected.remove(&key) {
                                    r.selected.insert(key.clone());
                                }
                            }
                            cx.notify();
                        }))
                        .child(checkbox(on))
                        .child(muted(fmt_date(i.date)).w(px(96.)).text_size(px(12.5)))
                        .child(div().flex_1().min_w(px(0.)).child(stack(i.description.clone(), i.detail.clone())))
                        .child(figure(ws.money(i.amount.abs())).font_weight(FontWeight::MEDIUM)),
                );
            }
            if list.is_empty() {
                col = col.child(muted("Nothing uncleared.").px(px(16.)).py(px(12.)));
            }
            card()
                .child(card_header(
                    format!("{title} ({})", list.len()),
                    None,
                    btn(SharedString::from(format!("all-{title}")), if all { "Clear all" } else { "Select all" }).on_click(ws.on(cx, move |ws, _, cx| {
                        if let Some(r) = &mut ws.recon {
                            for k in &keys {
                                if all {
                                    r.selected.remove(k);
                                } else {
                                    r.selected.insert(k.clone());
                                }
                            }
                        }
                        cx.notify();
                    })),
                ))
                .child(col)
        };
        let deposits_card = group("Deposits & credits", true, self, cx);
        let payments_card = group("Payments & debits", false, self, cx);
        let acct_id = account.to_string();
        let crumbs = breadcrumb(vec![("Banking".into(), Some(self.nav(Route::Banking, cx))), (format!("Reconcile {}", acct.name).into(), None)]);
        let header = page_header(format!("Reconcile {}", acct.name), "Tick each item that appears on the bank statement until the difference is zero.", div());
        let summary = card()
            .child(card_header("Statement", None, div()))
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(div().flex().flex_col().gap(px(5.)).child(small_caps("Statement ending date")).child(Input::new(&date_input)).child(muted(date.map(fmt_date).unwrap_or_else(|| "Enter a date".into())).text_size(px(11.5))))
                    .child(div().flex().flex_col().gap(px(5.)).child(small_caps("Statement ending balance")).child(Input::new(&bal_input)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt(px(4.))
                            .child(sum_line("Beginning cleared balance", self.money(begin), false))
                            .child(sum_line(format!("Deposits cleared ({})", picked.iter().filter(|i| i.amount.is_positive()).count()), self.money(deposits), false))
                            .child(sum_line(format!("Payments cleared ({})", picked.iter().filter(|i| i.amount.is_negative()).count()), self.money(withdrawals), false))
                            .child(sum_line("Cleared balance", self.money(cleared), true))
                            .child(sum_line("Statement balance", statement.map(|s| self.money(s)).unwrap_or_else(|| "—".into()), false)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(if balanced { p.good_soft } else if diff.is_some() { p.bad_soft } else { p.sunken })
                            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(if balanced { p.good } else { p.ink }).child(if balanced { "Balanced" } else { "Difference" }))
                            .child(figure(diff.map(|d| self.money(d)).unwrap_or_else(|| "—".into())).text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(if balanced { p.good } else if diff.is_some() { p.bad } else { p.muted })),
                    )
                    .child(
                        Button::new("rec-finish").primary().icon(IconName::CircleCheck).label("Finish reconciliation").disabled(!balanced).on_click(cx.listener(move |ws, _, w, cx| {
                            let Some(state) = &ws.recon else { return };
                            let (Some(d), Some(s)) = (parse_date(&state.date.read(cx).value()), Money::parse(&state.balance.read(cx).value())) else { return };
                            let sel = state.selected.clone();
                            let acct = acct_id.clone();
                            if let Some(rid) = ws.commit("", cx, |db| db.reconcile(&acct, d, s, &sel, today())) {
                                ws.recon = None;
                                ws.toast(format!("Reconciled through {}", fmt_date(d)), cx);
                                ws.go(Route::Banking, w, cx);
                                let items = ws.db.bank_register(&acct);
                                let b = docs::reconciliation_report(&ws.db, &rid, &items);
                                if std::env::var_os("NEXTLEASE_NO_OPEN").is_none() {
                                    ws.open_document(&format!("reconciliation-{}.pdf", iso(d)), b, cx);
                                }
                            }
                        })),
                    )
                    .child(muted("Items dated after the statement date are hidden. Finishing saves a printable report.").text_size(px(11.5))),
            );
        div()
            .child(crumbs)
            .child(header)
            .child(div().flex().gap(px(16.)).items_start().child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(16.)).child(deposits_card).child(payments_card)).child(div().w(px(360.)).flex_shrink_0().child(summary)))
            .into_any_element()
    }
}
