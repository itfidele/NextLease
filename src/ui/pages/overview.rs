//! Overview (dashboard) and the first-launch welcome.
use super::actions::{owed, white};
use crate::core::dates::*;
use crate::core::*;
use crate::core::model::Priority;
use crate::ui::kit::*;
use crate::ui::theme::{hex, hexa, pal, BRAND_FROM, BRAND_TO};
use crate::ui::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::Sizable;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl Workspace {
    pub fn render_overview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let m = self.db.metrics(t, self.scope());
        let occ = if m.units > 0 { m.occupied * 100 / m.units } else { 0 };
        let rate = if m.billed.is_positive() { (m.collected.0 * 100 / m.billed.0).clamp(0, 999) } else { 0 };
        let scope_name = self.scope().map(|s| self.db.property_name(s)).unwrap_or_else(|| "All properties".into());
        let late = self.db.late_fee_candidates(t);

        let header = page_header(
            greeting(),
            format!("{} · {}", fmt_period(&period_of(t)), scope_name),
            div()
                .flex()
                .gap(px(8.))
                .child(btn("ov-wo", "New work order").icon(IconName::Wrench).on_click(cx.listener(|ws, _, w, cx| ws.new_work_order(None, w, cx))))
                .child(btn("ov-lease", "New lease").icon(IconName::KeyRound).on_click(cx.listener(|ws, _, w, cx| ws.new_lease(None, w, cx)))),
        );

        let kpis = div()
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .mb(px(16.))
            .child(kpi("occ", "Occupancy", format!("{occ}%"), format!("{} of {} units leased", m.occupied, m.units), None, Some(self.on(cx, |ws, w, cx| {
                ws.unit_filter = UnitFilter::Vacant;
                ws.go(Route::Properties, w, cx)
            }))))
            .child(kpi("collected", "Collected this month", self.cur().fmt_whole(m.collected), format!("{rate}% of {} billed", self.cur().fmt_whole(m.billed)), None, Some(self.on(cx, |ws, w, cx| {
                ws.ledger_activity = true;
                ws.ledger_period = period_of(today());
                ws.go(Route::Ledger, w, cx)
            }))))
            .child(kpi("owed", "Outstanding", self.cur().fmt_whole(m.outstanding), format!("{} resident(s) owe", m.delinquent.len()), m.outstanding.is_positive().then_some(p.bad), Some(self.on(cx, |ws, w, cx| {
                ws.resident_filter = ResidentFilter::Owing;
                ws.go(Route::Residents, w, cx)
            }))))
            .child(kpi("wo", "Open work orders", m.open_work_orders.len().to_string(), format!("{} high or urgent", m.urgent_work_orders), (m.urgent_work_orders > 0).then_some(p.warn), Some(self.on(cx, |ws, w, cx| {
                ws.wo_filter = WoFilter::Open;
                ws.go(Route::Maintenance, w, cx)
            }))))
            .child(kpi("vacancy", "Vacancy loss / mo", self.cur().fmt_whole(m.vacancy_loss), format!("{} unit(s) in make-ready", m.make_ready), None, Some(self.on(cx, |ws, w, cx| {
                ws.unit_filter = UnitFilter::Vacant;
                ws.go(Route::Properties, w, cx)
            }))))
            .child(kpi("ending", "Leases ending ≤ 60 days", m.expiring.len().to_string(), "renew or plan turnover", None, Some(self.on(cx, |ws, w, cx| {
                ws.resident_filter = ResidentFilter::Ending;
                ws.go(Route::Residents, w, cx)
            }))));

        let late_callout = (!late.is_empty()).then(|| {
            callout(
                Tone::Accent,
                IconName::Clock,
                div().child(format!(
                    "{} active lease(s) are past the {}-day grace period with a balance and no late fee yet this month.",
                    late.len(),
                    self.db.settings.grace_days
                )),
                Button::new("ov-late").small().primary().label(format!("Assess {} late fees", self.money(self.db.settings.late_fee))).on_click(cx.listener(|ws, _, _, cx| ws.assess_late_fees(cx))),
            )
            .mb(px(16.))
        });

        let setup = self.setup_checklist(cx);

        // Collections chart.
        let max = m.collections_trend.iter().map(|(_, b, c)| b.0.max(c.0)).max().unwrap_or(1).max(1) as f32;
        let mut bars = div().flex().items_end().gap(px(18.)).h(px(150.)).px(px(18.)).pt(px(16.));
        for (period, billed, collected) in &m.collections_trend {
            let h = |v: Money| px((v.0.max(0) as f32 / max) * 118. + 2.);
            bars = bars.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .flex_1()
                    .child(div().flex().items_end().gap(px(3.)).h(px(120.)).child(div().w(px(14.)).h(h(*billed)).rounded_t(px(3.)).bg(p.line_strong)).child(div().w(px(14.)).h(h(*collected)).rounded_t(px(3.)).bg(p.accent)))
                    .child(div().text_size(px(11.)).text_color(p.muted).child(fmt_period_short(period))),
            );
        }
        let legend = div()
            .flex()
            .gap(px(14.))
            .text_size(px(11.5))
            .text_color(p.muted)
            .child(div().flex().items_center().gap(px(5.)).child(div().size(px(8.)).rounded(px(2.)).bg(p.line_strong)).child("Billed"))
            .child(div().flex().items_center().gap(px(5.)).child(div().size(px(8.)).rounded(px(2.)).bg(p.accent)).child("Collected"));
        let chart = card().child(card_header("Rent billed vs. collected", Some("Last six months".into()), legend)).child(bars.pb(px(16.)));

        // Delinquencies.
        let rows: Vec<Row> = m
            .delinquent
            .iter()
            .take(7)
            .filter_map(|(lid, bal)| {
                let l = self.db.lease(lid)?;
                let tid = l.tenant_id.clone();
                let pay = lid.clone();
                Some(
                    Row::new(
                        format!("dq-{lid}"),
                        vec![
                            stack(self.db.tenant_name(&l.tenant_id), self.db.unit_label(&l.unit_id)),
                            owed(self, *bal),
                            btn(SharedString::from(format!("dq-pay-{lid}")), "Record payment")
                                .on_click(cx.listener(move |ws, _, w, cx| {
                                    cx.stop_propagation();
                                    ws.record_payment(Some(pay.clone()), w, cx)
                                }))
                                .into_any_element(),
                        ],
                    )
                    .on_click(self.nav(Route::Resident(tid), cx)),
                )
            })
            .collect();
        let delinquent = card()
            .child(card_header("Residents who owe", Some(format!("{} total outstanding", self.money(m.outstanding)).into()), btn("dq-all", "View all").on_click(self.on(cx, |ws, w, cx| {
                ws.resident_filter = ResidentFilter::Owing;
                ws.go(Route::Residents, w, cx)
            }))))
            .child(table(vec![Col::flex("Resident", 3.), Col::fixed("Balance", 110.).right(), Col::fixed("", 150.).right()], rows, "Everyone is paid up."));

        // Expiring leases.
        let exp_rows: Vec<Row> = m
            .expiring
            .iter()
            .filter_map(|lid| {
                let l = self.db.lease(lid)?;
                let end = l.end?;
                let days = days_between(t, end);
                let id = lid.clone();
                Some(
                    Row::new(
                        format!("ex-{lid}"),
                        vec![
                            stack(self.db.tenant_name(&l.tenant_id), self.db.unit_label(&l.unit_id)),
                            div().flex().gap(px(6.)).items_center().child(text(fmt_date(end))).child(pill(format!("{days}d"), if days <= 30 { Tone::Bad } else { Tone::Warn })).into_any_element(),
                            btn(SharedString::from(format!("ex-renew-{lid}")), "Renew")
                                .on_click(cx.listener(move |ws, _, w, cx| {
                                    cx.stop_propagation();
                                    ws.renew_lease(id.clone(), w, cx)
                                }))
                                .into_any_element(),
                        ],
                    )
                    .on_click(self.nav(Route::Resident(l.tenant_id.clone()), cx)),
                )
            })
            .collect();
        let expiring = card().child(card_header("Leases ending within 60 days", None, div())).child(table(vec![Col::flex("Resident", 3.), Col::fixed("Ends", 150.), Col::fixed("", 80.).right()], exp_rows, "No leases end in the next 60 days."));

        // Open work orders.
        let wo_rows: Vec<Row> = m
            .open_work_orders
            .iter()
            .take(6)
            .filter_map(|wid| {
                let w = self.db.work_order(wid)?;
                let id = wid.clone();
                Some(
                    Row::new(format!("wo-{wid}"), vec![stack(w.title.clone(), self.db.unit_label(&w.unit_id)), priority_pill(w.priority).into_any_element(), muted(format!("{}d", days_between(w.opened, t).max(0))).into_any_element()])
                        .on_click(self.on(cx, move |ws, win, cx| ws.edit_work_order(id.clone(), win, cx))),
                )
            })
            .collect();
        let work = card()
            .child(card_header("Open work orders", None, btn("wo-all", "View all").on_click(self.nav(Route::Maintenance, cx))))
            .child(table(vec![Col::flex("Issue", 3.), Col::fixed("Priority", 90.), Col::fixed("Age", 50.).right()], wo_rows, "No open work orders."));

        let econ = if m.potential.is_positive() { m.leased_rent.0 * 100 / m.potential.0 } else { 0 };
        let snapshot = card().child(card_header("Rent roll snapshot", None, div())).child(
            div()
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(sum_line("Leased rent / month", self.money(m.leased_rent), false))
                .child(sum_line("Potential at market", self.money(m.potential), false))
                .child(sum_line("Security deposits held", self.money(m.deposits_held), false))
                .child(sum_line("Economic occupancy", format!("{econ}%"), true))
                .child(div().mt(px(8.)).child(meter(econ as f32 / 100., p.good))),
        );

        div()
            .child(header)
            .children(setup)
            .child(kpis)
            .children(late_callout)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .items_start()
                    .child(div().flex().flex_col().gap(px(16.)).grow(1.2).min_w(px(0.)).child(chart).child(delinquent))
                    .child(div().flex().flex_col().gap(px(16.)).grow(1.).min_w(px(0.)).child(expiring).child(work).child(snapshot)),
            )
            .into_any_element()
    }

    fn setup_checklist(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = pal();
        if self.db.demo {
            return None;
        }
        let steps: [(&str, bool, Route); 5] = [
            ("Add a property", !self.db.properties.is_empty(), Route::Properties),
            ("Add units", !self.db.units.is_empty(), Route::Properties),
            ("Add residents or import a rent roll", !self.db.leases.is_empty(), Route::Residents),
            ("Link owners to properties", !self.db.owners.is_empty() && self.db.properties.iter().all(|x| x.owner_id.is_some()), Route::Owners),
            ("Add vendors", !self.db.vendors.is_empty(), Route::Vendors),
        ];
        if steps.iter().all(|s| s.1) {
            return None;
        }
        let done = steps.iter().filter(|s| s.1).count();
        let mut list = div().flex().flex_wrap().gap(px(8.));
        for (i, (label, ok, route)) in steps.into_iter().enumerate() {
            list = list.child(
                div()
                    .id(SharedString::from(format!("setup-{i}")))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .px(px(11.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if ok { p.good_soft } else { p.line })
                    .bg(if ok { p.good_soft } else { p.surface })
                    .text_size(px(12.5))
                    .text_color(if ok { p.good } else { p.ink })
                    .cursor_pointer()
                    .hover(|s| s.border_color(p.accent))
                    .on_click(self.nav(route, cx))
                    .child(icon(if ok { IconName::CircleCheck } else { IconName::Square }, 13., if ok { p.good } else { p.faint }))
                    .child(label),
            );
        }
        Some(
            card()
                .mb(px(16.))
                .child(card_header("Finish setting up", Some(format!("{done} of 5 done").into()), btn("setup-import", "Import spreadsheet").icon(IconName::FileSpreadsheet).on_click(self.nav(Route::Import, cx))))
                .child(div().p(px(14.)).child(list)),
        )
    }

    pub fn render_welcome(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let option = |id: &str, name: IconName, title: &str, body: &str, cta: &str, primary: bool, click: Click| {
            div()
                .id(SharedString::from(id.to_string()))
                .flex()
                .items_start()
                .gap(px(16.))
                .p(px(20.))
                .rounded(px(12.))
                .bg(p.surface)
                .border_1()
                .border_color(if primary { p.accent } else { p.line })
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent).bg(p.surface_alt))
                .on_click(click)
                .child(div().size(px(42.)).rounded(px(10.)).bg(if primary { p.accent } else { p.accent_soft }).flex().items_center().justify_center().child(icon(name, 19., if primary { white() } else { p.accent })))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .flex_1().min_w(px(0.))
                        .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                        .child(div().text_size(px(13.)).line_height(px(19.)).text_color(p.muted).child(body.to_string()))
                        .child(div().mt(px(6.)).flex().items_center().gap(px(5.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(cta.to_string()).child(icon(IconName::ArrowRight, 12., p.accent))),
                )
        };
        let bullets = [
            (IconName::ShieldCheck, "Your data stays on this computer, backed up daily."),
            (IconName::Scale, "Owner statements, vendor bills and bank reconciliation."),
            (IconName::Printer, "Branded receipts and statements, printed in one click."),
        ];
        let mut points = div().flex().flex_col().gap(px(14.)).mt(px(32.));
        for (name, s) in bullets {
            points = points.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(14.))
                    .text_color(hex(0xffffff))
                    .child(div().size(px(28.)).flex_shrink_0().rounded(px(8.)).bg(hexa(0xffffff, 0.16)).flex().items_center().justify_center().child(icon(name, 15., hex(0xffffff))))
                    .child(div().flex_1().min_w(px(0.)).line_height(px(20.)).child(s)),
            );
        }
        div()
            .flex()
            .min_h(px(640.))
            .rounded(px(16.))
            .overflow_hidden()
            .border_1()
            .border_color(p.line)
            .child(
                div()
                    .w(px(440.))
                    .flex_shrink_0()
                    .bg(linear_gradient(150., linear_color_stop(hex(BRAND_FROM), 0.), linear_color_stop(hex(BRAND_TO), 1.)))
                    .p(px(44.))
                    .flex()
                    .flex_col()
                    .child(div().flex().items_center().gap(px(12.)).child(brand_mark(46.)).child(wordmark(26., hex(0xffffff))))
                    .child(div().mt(px(34.)).font_weight(FontWeight::BOLD).text_size(px(34.)).line_height(px(40.)).text_color(hex(0xffffff)).child("Property management, engineered for what's next."))
                    .child(div().mt(px(14.)).text_size(px(14.)).line_height(px(21.)).text_color(hexa(0xffffff, 0.82)).child("Rent, residents, maintenance and owner accounting in one place, on your own computer. No server, no subscription portal, no PhD required."))
                    .child(points)
                    .child(div().flex_1())
                    .child(div().text_size(px(11.5)).text_color(hexa(0xffffff, 0.72)).child(format!("NextLease {} · by Nexttek Solutions LLC", env!("CARGO_PKG_VERSION")))),
            )
            .child(
                div()
                    .flex_1().min_w(px(0.))
                    .bg(p.canvas)
                    .p(px(48.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(display("Let's set up your firm", 28.))
                    .child(div().mb(px(10.)).text_size(px(14.)).text_color(p.muted).child("Choose how to begin. You can always import more later."))
                    .child(option("w-create", IconName::Building2, "Create my portfolio", "Start clean with your company details and bank balance, then add properties, units and residents.", "Create portfolio", true, self.on(cx, |ws, w, cx| ws.setup_portfolio(false, w, cx))))
                    .child(option("w-import", IconName::FileSpreadsheet, "Import a spreadsheet", "Bring units, residents, deposits held and opening balances from Excel or another system. Check the totals before anything posts.", "Import rent roll", false, self.on(cx, |ws, w, cx| ws.setup_portfolio(true, w, cx))))
                    .child(option("w-demo", IconName::Sparkles, "Explore the demo", "A sample firm with 12 units, two owners, vendor bills and a year of history. Clear it when you're ready.", "Open sample portfolio", false, self.on(cx, |ws, w, cx| ws.load_demo(w, cx))))
                    .child(
                        div()
                            .mt(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .child("Moving from another computer?")
                            .child(Button::new("w-restore").small().ghost().icon(IconName::RotateCcw).label("Restore a backup").on_click(cx.listener(|ws, _, _, cx| ws.restore_backup(cx)))),
                    ),
            )
            .into_any_element()
    }
}

fn greeting() -> String {
    use chrono::Timelike;
    let h = chrono::Local::now().hour();
    match h {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
    .to_string()
}

pub fn priority_pill(p: Priority) -> Div {
    pill(
        p.label(),
        match p {
            Priority::Urgent => Tone::Bad,
            Priority::High => Tone::Warn,
            Priority::Normal => Tone::Info,
            Priority::Low => Tone::Neutral,
        },
    )
}

pub fn status_pill(s: WoStatus) -> Div {
    pill(
        s.label(),
        match s {
            WoStatus::Open => Tone::Warn,
            WoStatus::InProgress => Tone::Info,
            WoStatus::Waiting => Tone::Neutral,
            WoStatus::Completed => Tone::Good,
        },
    )
}

pub fn lease_pill(s: LeaseStatus) -> Div {
    pill(
        s.label(),
        match s {
            LeaseStatus::Active => Tone::Good,
            LeaseStatus::Future => Tone::Info,
            LeaseStatus::Ended => Tone::Neutral,
        },
    )
}
