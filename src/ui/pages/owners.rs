//! Owners and their monthly statements.
use crate::core::dates::*;
use crate::core::ledger::StatementCategory;
use crate::core::seed::pct;
use crate::core::*;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl Workspace {
    pub fn render_owners(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let header = page_header(
            "Owners",
            "Who owns each property, what they're owed, and their monthly statements.",
            btn_primary("ow-add", "Add owner").icon(IconName::UserPlus).on_click(cx.listener(|ws, _, w, cx| ws.new_owner(w, cx))),
        );
        let unowned: Vec<String> = self.db.properties.iter().filter(|x| x.owner_id.is_none()).map(|x| x.name.clone()).collect();
        let warn = (!unowned.is_empty()).then(|| {
            callout(
                Tone::Warn,
                IconName::TriangleAlert,
                div().child(format!("{} propert{} no owner: {}. Their income and bills won't appear on any owner statement.", unowned.len(), if unowned.len() == 1 { "y has" } else { "ies have" }, unowned.join(", "))),
                btn("ow-fix", "Link in Properties").on_click(self.nav(Route::Properties, cx)),
            )
            .mb(px(16.))
        });
        if self.db.owners.is_empty() {
            return div()
                .child(header)
                .children(warn)
                .child(card().child(empty_state(
                    IconName::BriefcaseBusiness,
                    "Add the owners you manage for",
                    "Link each owner to their properties to produce monthly statements with income, paid bills, management fees, reserves and payouts.",
                    btn_primary("ow-empty-add", "Add owner").on_click(cx.listener(|ws, _, w, cx| ws.new_owner(w, cx))),
                )))
                .into_any_element();
        }
        let mut grid = div().flex().flex_wrap().gap(px(16.));
        for o in self.db.owners.clone() {
            let props: Vec<String> = self.db.properties.iter().filter(|x| x.owner_id.as_deref() == Some(o.id.as_str())).map(|x| x.name.clone()).collect();
            let bal = self.db.owner_balance(&o.id, t);
            let available = (bal - o.reserve).max(Money::ZERO);
            let st = self.db.owner_statement(&o.id, &period_of(t));
            let (o1, o2) = (o.id.clone(), o.id.clone());
            let mut chips = div().flex().flex_wrap().gap(px(6.));
            for name in &props {
                chips = chips.child(pill(name.clone(), Tone::Neutral));
            }
            if props.is_empty() {
                chips = chips.child(muted("No properties linked yet").text_size(px(12.)));
            }
            grid = grid.child(
                card()
                    .w(px(440.))
                    .grow(1.)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(14.))
                            .p(px(18.))
                            .child(div().size(px(42.)).rounded(px(10.)).bg(p.accent_soft).flex().items_center().justify_center().child(icon(IconName::BriefcaseBusiness, 18., p.accent)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(17.)).child(o.name.clone()))
                                    .child(muted([o.email.clone(), o.phone.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")).text_size(px(12.)))
                                    .child(chips),
                            )
                            .child(btn_icon(SharedString::from(format!("ow-ed-{}", o.id)), IconName::Pencil, "Edit owner").on_click(cx.listener(move |ws, _, w, cx| ws.owner_form(Some(o1.clone()), w, cx)))),
                    )
                    .child(
                        div()
                            .flex()
                            .border_t_1()
                            .border_color(p.line)
                            .child(owner_stat("Balance held", self.money(bal), None))
                            .child(owner_stat("Reserve", self.money(o.reserve), None))
                            .child(owner_stat("Available", self.money(available), Some(if available.is_positive() { p.good } else { p.muted })))
                            .child(owner_stat("Fee", pct(self.db.owner_fee_bps(&o.id)), None)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(p.line)
                            .bg(p.surface_alt)
                            .child(muted(format!("This month: {} collected · {} bills paid", self.money(st.income), self.money(-st.expenses))).text_size(px(12.)))
                            .child(btn_primary(SharedString::from(format!("ow-st-{}", o.id)), "Statements").icon(IconName::FileText).on_click(self.nav(Route::Owner(o2), cx))),
                    ),
            );
        }
        div().child(header).children(warn).child(grid).into_any_element()
    }

    pub fn render_owner(&mut self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(owner) = self.db.owner(id).cloned() else { return self.missing("That owner no longer exists.", cx) };
        let period = self.owner_period.clone();
        let st = self.db.owner_statement(id, &period);
        let crumbs = breadcrumb(vec![("Owners".into(), Some(self.nav(Route::Owners, cx))), (owner.name.clone().into(), None)]);
        let prev = self.on(cx, |ws, _, cx| {
            ws.owner_period = add_months_period(&ws.owner_period, -1);
            cx.notify();
        });
        let next = self.on(cx, |ws, _, cx| {
            ws.owner_period = add_months_period(&ws.owner_period, 1);
            cx.notify();
        });
        let header = page_header(owner.name.clone(), format!("Owner statement · {}", fmt_period(&period)), month_switcher("ow-month", fmt_period(&period), prev, next));

        // The statement, styled like the printed page.
        let section = |title: &str, cats: &[StatementCategory], ws: &Self| {
            let lines: Vec<&ledger::StatementLine> = st.lines.iter().filter(|l| cats.contains(&l.category)).collect();
            let mut d = div().flex().flex_col().mt(px(18.)).child(div().text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(p.accent).pb(px(6.)).border_b_1().border_color(p.ink).child(title.to_uppercase()));
            if lines.is_empty() {
                d = d.child(muted("No activity this period.").text_size(px(12.5)).py(px(8.)));
            }
            for l in &lines {
                d = d.child(
                    div()
                        .flex()
                        .gap(px(12.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(p.line)
                        .text_size(px(12.5))
                        .child(div().w(px(84.)).flex_shrink_0().text_color(p.muted).child(fmt_date(l.date)))
                        .child(div().w(px(150.)).flex_shrink_0().truncate().text_color(p.ink2).child(l.property.clone()))
                        .child(div().flex_1().min_w(px(0.)).truncate().child(l.description.clone()))
                        .child(figure(ws.cur().fmt_acct(l.amount)).w(px(110.)).flex().justify_end()),
                );
            }
            let sum: Money = lines.iter().map(|l| l.amount).sum();
            d.child(div().flex().justify_end().gap(px(12.)).py(px(6.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(format!("Total {}", title.to_lowercase())).child(figure(ws.cur().fmt_acct(sum)).w(px(110.)).flex().justify_end()))
        };
        let summary = div()
            .w(px(300.))
            .flex_shrink_0()
            .p(px(14.))
            .rounded(px(8.))
            .bg(p.surface_alt)
            .flex()
            .flex_col()
            .child(sum_line("Opening balance", self.cur().fmt_acct(st.opening), false))
            .child(sum_line("Income collected", self.cur().fmt_acct(st.income), false))
            .child(sum_line("Expenses paid", self.cur().fmt_acct(st.expenses), false))
            .child(sum_line("Management fees", self.cur().fmt_acct(st.fees), false))
            .child(sum_line("Contributions & adjustments", self.cur().fmt_acct(st.contributions + st.adjustments), false))
            .child(sum_line("Payouts", self.cur().fmt_acct(st.payouts), false))
            .child(sum_line("Closing balance", self.cur().fmt_acct(st.closing), true));
        let props: Vec<String> = self.db.properties.iter().filter(|x| x.owner_id.as_deref() == Some(id)).map(|x| x.name.clone()).collect();
        let paper = div()
            .flex_1()
            .min_w(px(0.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .rounded(px(6.))
            .shadow_sm()
            .child(div().h(px(4.)).bg(p.accent))
            .child(
                div()
                    .p(px(30.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_start()
                            .gap(px(20.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(div().flex().items_center().gap(px(8.)).child(firm_monogram(&self.db.settings.company, 24.)).child(div().font_weight(FontWeight::SEMIBOLD).child(self.db.settings.company.clone())))
                                    .child(div().mt(px(14.)).font_weight(FontWeight::SEMIBOLD).text_size(px(21.)).child("Owner statement"))
                                    .child(muted(format!("{} · {} – {}", owner.name, fmt_date(st.from), fmt_date(st.to))).text_size(px(12.5)))
                                    .child(muted(if props.is_empty() { "No properties linked".to_string() } else { props.join(", ") }).text_size(px(12.))),
                            )
                            .child(summary),
                    )
                    .child(section("Income", &[StatementCategory::Income], self))
                    .child(section("Expenses", &[StatementCategory::Expense], self))
                    .child(section("Fees, contributions & payouts", &[StatementCategory::Fee, StatementCategory::Contribution, StatementCategory::Adjustment, StatementCategory::Payout], self))
                    .child(
                        div()
                            .mt(px(18.))
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(div().w(px(320.)).flex().flex_col().child(sum_line("Closing balance", self.cur().fmt_acct(st.closing), false)).child(sum_line("Operating reserve held", self.cur().fmt_acct(-st.reserve), false)).child(sum_line("Available for distribution", self.cur().fmt_acct(st.available), true))),
                    )
                    .child(muted(format!("Security deposits held in trust for residents: {}. Deposits aren't owner income until applied at move-out.", self.money(st.deposits_held))).text_size(px(11.5)).mt(px(16.))),
            );

        // Month-end panel.
        let (o1, o2, o3, o4, o5) = (owner.id.clone(), owner.id.clone(), owner.id.clone(), owner.id.clone(), owner.id.clone());
        let (pd1, available) = (period.clone(), st.available);
        let fee_due = st.fee_due;
        let file = format!("owner-statement-{}-{}.pdf", owner.name.to_lowercase().replace(|c: char| !c.is_alphanumeric(), "-"), period);
        let file2 = file.clone();
        let csv_name = file.replace(".pdf", ".csv");
        let pd_csv = period.clone();
        let step = |n: &str, title: &str, detail: String, done: bool, action: AnyElement| {
            div()
                .flex()
                .gap(px(12.))
                .py(px(12.))
                .border_b_1()
                .border_color(p.line)
                .child(div().size(px(22.)).rounded(px(99.)).flex_shrink_0().bg(if done { p.good_soft } else { p.sunken }).flex().items_center().justify_center().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(if done { p.good } else { p.muted }).child(if done { "✓".to_string() } else { n.to_string() }))
                .child(div().flex().flex_col().gap(px(4.)).flex_1().min_w(px(0.)).child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).child(title.to_string())).child(muted(detail).text_size(px(12.))).child(div().mt(px(4.)).child(action)))
        };
        let fee_posted = st.fees.is_negative();
        let paid_out = st.payouts.is_negative();
        let panel = card()
            .w(px(340.))
            .flex_shrink_0()
            .child(card_header("Close the month", Some("Post the fee, pay out, then send the statement.".into()), div()))
            .child(
                div()
                    .px(px(18.))
                    .child(step(
                        "1",
                        "Management fee",
                        if fee_due.is_positive() { format!("{} due ({} of {} collected)", self.money(fee_due), pct(st.fee_rate_bps), self.money(st.income)) } else if fee_posted { format!("Posted {}", self.money(-st.fees)) } else { "Nothing collected, so no fee".into() },
                        !fee_due.is_positive(),
                        if fee_due.is_positive() { btn_primary("om-fee", "Post fee").on_click(cx.listener(move |ws, _, _, cx| ws.post_fee(o1.clone(), pd1.clone(), cx))).into_any_element() } else { div().into_any_element() },
                    ))
                    .child(step(
                        "2",
                        "Owner payout",
                        if available.is_positive() { format!("{} available after the {} reserve", self.money(available), self.money(st.reserve)) } else if paid_out { format!("Paid {}", self.money(-st.payouts)) } else { "Nothing above the reserve to pay out".into() },
                        paid_out && !available.is_positive(),
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(btn(SharedString::from("om-payout"), "Record payout").on_click(cx.listener(move |ws, _, w, cx| ws.owner_entry_form(o2.clone(), OwnerEntryKind::Payout, available, w, cx))))
                            .child(btn(SharedString::from("om-contrib"), "Contribution").on_click(cx.listener(move |ws, _, w, cx| ws.owner_entry_form(o3.clone(), OwnerEntryKind::Contribution, Money::ZERO, w, cx))))
                            .into_any_element(),
                    ))
                    .child(step(
                        "3",
                        "Send the statement",
                        "Branded PDF with opening balance, activity, payout and closing balance.".into(),
                        false,
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(btn("om-print", "Print").icon(IconName::Printer).on_click(cx.listener(move |ws, _, _, cx| {
                                let st = ws.db.owner_statement(&o4, &ws.owner_period);
                                let b = docs::owner_statement(&ws.db, &st);
                                ws.open_document(&file, b, cx);
                            })))
                            .child(btn("om-pdf", "PDF…").icon(IconName::Download).on_click(cx.listener(move |ws, _, w, cx| {
                                let st = ws.db.owner_statement(&o5, &ws.owner_period);
                                if let Some(b) = docs::owner_statement(&ws.db, &st) {
                                    ws.save_file(file2.clone(), b, w, cx);
                                }
                            })))
                            .child(btn("om-csv", "CSV…").on_click(cx.listener({
                                let oid = owner.id.clone();
                                move |ws, _, w, cx| {
                                    let st = ws.db.owner_statement(&oid, &pd_csv);
                                    ws.export_csv(&csv_name, csvio::owner_statement(&st), w, cx)
                                }
                            })))
                            .into_any_element(),
                    )),
            )
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(sum_line("Deposits held in trust", self.money(st.deposits_held), false))
                    .child(sum_line("Fee rate", pct(st.fee_rate_bps), false))
                    .child(sum_line("Reserve target", self.money(owner.reserve), false))
                    .child(
                        div().mt(px(10.)).flex().gap(px(6.)).child(btn("om-edit", "Edit owner").icon(IconName::Pencil).on_click(cx.listener({
                            let oid = owner.id.clone();
                            move |ws, _, w, cx| ws.owner_form(Some(oid.clone()), w, cx)
                        }))).child(btn_icon("om-del", IconName::Trash, "Delete owner").on_click(cx.listener({
                            let oid = owner.id.clone();
                            move |ws, _, _, cx| ws.delete_owner(oid.clone(), cx)
                        }))),
                    ),
            );
        div().child(crumbs).child(header).child(div().flex().gap(px(16.)).items_start().child(paper).child(panel)).into_any_element()
    }
}

fn owner_stat(label: &str, value: String, color: Option<Hsla>) -> Div {
    let p = pal();
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(3.))
        .px(px(18.))
        .py(px(12.))
        .border_r_1()
        .border_color(p.line)
        .child(small_caps(label))
        .child(figure(value).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(color.unwrap_or(p.ink)))
}
