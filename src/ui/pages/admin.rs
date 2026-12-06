//! Reports, settings and spreadsheet import.
use super::actions::currency_opts;
use crate::core::dates::*;
use crate::core::license::LicenseMode;
use crate::core::*;
use crate::ui::form;
use crate::ui::kit::*;
use crate::ui::theme::pal;
use crate::ui::workspace::*;
use chrono::{Datelike, NaiveDate};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

type ReportFn = fn(&Db, NaiveDate) -> Vec<Vec<String>>;

impl Workspace {
    pub fn render_reports(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let t = today();
        let reports: [(IconName, &str, &str, &str, ReportFn); 8] = [
            (IconName::ClipboardList, "Rent roll", "Every unit with resident, term, rent, deposit held and balance.", "rent-roll", |db, t| csvio::rent_roll(db, t)),
            (IconName::CircleAlert, "Delinquency", "Residents with a balance owed, largest first.", "delinquency", |db, t| csvio::delinquency(db, t)),
            (IconName::CalendarClock, "Lease expirations", "Active leases ending in the next 120 days.", "lease-expirations", |db, t| csvio::expirations(db, t)),
            (IconName::Wrench, "Work order log", "All work orders with vendor, status and cost.", "work-orders", |db, _| csvio::work_orders(db)),
            (IconName::Receipt, "All transactions", "Every charge, payment and refund, for your bookkeeper.", "transactions", |db, _| csvio::transactions(db)),
            (IconName::TrendingUp, "Income by property", "Collections per property for the last six months.", "income-by-property", |db, t| csvio::income_csv(db, t)),
            (IconName::HardHat, "Vendor payments", "What each vendor was paid this year (1099 preparation).", "vendor-payments", |db, t| csvio::vendor_payments(db, t.year())),
            (IconName::PiggyBank, "Deposits held", "Security deposits required and held, by lease.", "deposits-held", |db, t| csvio::deposits_held(db, t)),
        ];
        let mut grid = div().flex().flex_wrap().gap(px(12.)).mb(px(20.));
        for (i, (name, title, body, file, f)) in reports.into_iter().enumerate() {
            grid = grid.child(
                div()
                    .w(px(330.))
                    .grow(1.)
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.line)
                    .flex()
                    .gap(px(14.))
                    .child(div().size(px(36.)).flex_shrink_0().rounded(px(9.)).bg(p.sunken).flex().items_center().justify_center().child(icon(name, 16., p.ink2)))
                    .child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(3.)).child(div().font_weight(FontWeight::SEMIBOLD).child(title)).child(muted(body).text_size(px(12.5))))
                    .child(btn(SharedString::from(format!("rpt-{i}")), "CSV").icon(IconName::Download).on_click(cx.listener(move |ws, _, w, cx| {
                        let rows = f(&ws.db, today());
                        ws.export_csv(&format!("{file}-{}.csv", iso(today())), rows, w, cx)
                    }))),
            );
        }
        grid = grid.child(
            div()
                .id("rpt-owners")
                .w(px(330.))
                .grow(1.)
                .p(px(16.))
                .rounded(px(10.))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent.opacity(0.3))
                .flex()
                .gap(px(14.))
                .cursor_pointer()
                .on_click(self.nav(Route::Owners, cx))
                .child(div().size(px(36.)).flex_shrink_0().rounded(px(9.)).bg(p.surface).flex().items_center().justify_center().child(icon(IconName::BriefcaseBusiness, 16., p.accent)))
                .child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(3.)).child(div().font_weight(FontWeight::SEMIBOLD).child("Owner statements")).child(muted("Monthly PDF statements per owner, with fees and payouts.").text_size(px(12.5))))
                .child(icon(IconName::ArrowRight, 14., p.accent)),
        );
        // Collections by property with repairs and net.
        let (months, data) = csvio::income_by_property(&self.db, t);
        let mut head = div().flex().px(px(8.)).py(px(8.)).bg(p.surface_alt).border_b_1().border_color(p.line).child(div().grow(2.).px(px(10.)).child(small_caps("Property")));
        for m in &months {
            head = head.child(div().w(px(92.)).flex().justify_end().px(px(10.)).child(small_caps(&fmt_period_short(m))));
        }
        head = head.child(div().w(px(110.)).flex().justify_end().px(px(10.)).child(small_caps("6-mo total"))).child(div().w(px(100.)).flex().justify_end().px(px(10.)).child(small_caps("Repairs"))).child(div().w(px(110.)).flex().justify_end().px(px(10.)).child(small_caps("Net")));
        let mut tbl = div().flex().flex_col().child(head);
        for (name, vals) in &data {
            let total: Money = vals.iter().sum();
            let prop_id = self.db.properties.iter().find(|x| &x.name == name).map(|x| x.id.clone()).unwrap_or_default();
            let repairs: Money = self
                .db
                .work_orders
                .iter()
                .filter(|w| self.db.unit(&w.unit_id).is_some_and(|u| u.property_id == prop_id) && w.closed.is_some_and(|c| months.contains(&period_of(c))))
                .filter_map(|w| w.cost)
                .sum();
            let mut row = div().flex().items_center().px(px(8.)).py(px(10.)).border_b_1().border_color(p.line).text_size(px(13.)).child(div().grow(2.).px(px(10.)).font_weight(FontWeight::MEDIUM).child(name.clone()));
            for v in vals {
                row = row.child(figure(self.money(*v)).w(px(92.)).flex().justify_end().px(px(10.)));
            }
            row = row
                .child(figure(self.money(total)).w(px(110.)).flex().justify_end().px(px(10.)).font_weight(FontWeight::SEMIBOLD))
                .child(figure(self.money(repairs)).w(px(100.)).flex().justify_end().px(px(10.)).text_color(p.muted))
                .child(figure(self.money(total - repairs)).w(px(110.)).flex().justify_end().px(px(10.)).font_weight(FontWeight::SEMIBOLD));
            tbl = tbl.child(row);
        }
        div()
            .child(page_header("Reports", "Exports open in Excel or Numbers. Every report reflects the data at the moment you export it.", div()))
            .child(grid)
            .child(card().child(card_header("Collections by property", Some("Last six months, rent and charges received".into()), div())).child(div().id("income-scroll").overflow_x_scroll().child(tbl)))
            .into_any_element()
    }

    // ---------- settings ----------

    pub fn prepare_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.db.settings.clone();
        let fields = vec![
            form::text("company", "Company name", &s.company, window, cx).required(),
            form::text("address", "Office address", &s.address, window, cx),
            form::text("phone", "Phone", &s.phone, window, cx).half(),
            form::text("email", "Email", &s.email, window, cx).half(),
            form::select("currency", "Currency", currency_opts(), &s.currency, window, cx).half(),
            form::number("rent_day", "Rent due day (1–28)", Some(s.rent_day as f64), window, cx).half(),
            form::number("grace", "Grace period (days)", Some(s.grace_days as f64), window, cx).half(),
            form::money("late_fee", "Late fee (flat)", Some(s.late_fee), window, cx).half(),
            form::number("mgmt", "Default management fee %", Some(s.mgmt_fee_bps as f64 / 100.), window, cx).half(),
            form::number("renewal", "Default renewal increase %", Some(s.renewal_bps as f64 / 100.), window, cx).half(),
        ];
        let key = cx.new(|cx| InputState::new(window, cx).placeholder("NXL-… or KPM-…"));
        let sub = cx.subscribe_in(&key, window, |_, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        sub.detach();
        self.settings = Some(SettingsForm { fields, license_key: key });
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(sf) = &self.settings else { return };
        let v = match form::values_of(&sf.fields, cx) {
            Ok(v) => v,
            Err(e) => {
                self.toast_err(e, cx);
                return;
            }
        };
        let mgmt = v.num("mgmt").unwrap_or(0.).clamp(0., 100.);
        let renewal = v.num("renewal").unwrap_or(0.).clamp(0., 100.);
        self.commit("Settings saved", cx, |db| {
            let s = &mut db.settings;
            s.company = v.str("company");
            s.address = v.str("address");
            s.phone = v.str("phone");
            s.email = v.str("email");
            s.currency = v.str("currency");
            s.rent_day = (v.num("rent_day").unwrap_or(1.) as u32).clamp(1, 28);
            s.grace_days = v.num("grace").unwrap_or(0.).max(0.) as u32;
            s.late_fee = v.money("late_fee").max(Money::ZERO);
            s.mgmt_fee_bps = (mgmt * 100.).round() as u32;
            s.renewal_bps = (renewal * 100.).round() as u32;
            Ok(())
        });
    }

    pub fn render_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        if self.settings.is_none() {
            self.prepare_settings(window, cx);
        }
        let sf = self.settings.as_ref().unwrap();
        let cur = self.cur();
        let (profile, rules) = sf.fields.split_at(4);
        let key = sf.license_key.clone();
        let company = card()
            .child(card_header("Company profile", Some("Printed on receipts, resident statements and owner statements.".into()), div()))
            .child(div().p(px(18.)).child(form::render_fields(profile, cx, &cur)));
        let rent_rules = card()
            .child(card_header("Rent & fee rules", Some("Late fees apply after the due day plus the grace period.".into()), div()))
            .child(div().p(px(18.)).flex().flex_col().gap(px(16.)).child(form::render_fields(rules, cx, &cur)).child(div().child(btn_primary("set-save", "Save settings").on_click(cx.listener(|ws, _, _, cx| ws.save_settings(cx))))));
        let license = match &self.license {
            LicenseMode::Licensed(l) => div().flex().flex_col().gap(px(12.)).child(pill("Licensed", Tone::Good)).child(facts(vec![
                ("Licensed to", text(l.firm.clone()).into_any_element()),
                ("Plan", text(format!("{} · {} seat(s)", l.plan, l.seats)).into_any_element()),
                ("Expires", text(l.exp.clone().and_then(|e| parse_date(&e)).map(fmt_date).unwrap_or_else(|| "Never".into())).into_any_element()),
            ])),
            LicenseMode::Trial { days_left } => div().flex().child(pill(format!("Trial · {days_left} day(s) left"), Tone::Info)),
            LicenseMode::Expired { reason } => div().flex().gap(px(8.)).items_center().child(pill("Read-only", Tone::Bad)).child(muted(reason.clone())),
        };
        let licensed = matches!(self.license, LicenseMode::Licensed(_));
        let terms = btn("lic-terms", "View license terms").on_click(|_, window, cx| crate::ui::open_license_terms(window, cx));
        let license_card = card().child(card_header("License", None, terms)).child(
            div().p(px(18.)).flex().flex_col().gap(px(14.)).child(license).when(!licensed, |d| {
                d.child(div().flex().gap(px(8.)).child(div().flex_1().child(Input::new(&key))).child(btn_primary("lic-activate", "Activate").on_click(cx.listener(move |ws, _, _, cx| {
                    let k = key.read(cx).value().to_string();
                    ws.activate_license(k, cx)
                }))))
                .child(muted("Keys are checked offline. When a trial ends, the app becomes read-only and every record stays.").text_size(px(12.)))
            }),
        );
        let dir = self.store.dir.clone();
        let data = card().child(card_header("Data & backups", None, div())).child(
            div()
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(muted(format!("Stored on this computer at {}. Saves are atomic, and a backup is made automatically each day (the last 30 are kept).", dir.display())).text_size(px(12.5)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(btn("data-backup", "Back up now…").icon(IconName::Database).on_click(cx.listener(|ws, _, w, cx| ws.backup_now(w, cx))))
                        .child(btn("data-restore", "Restore from backup…").icon(IconName::RotateCcw).on_click(cx.listener(|ws, _, _, cx| ws.restore_backup(cx))))
                        .child(btn("data-folder", "Open data folder").icon(IconName::FolderOpen).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&format!("file://{}", dir.display()))))),
                )
                .child(muted("A backup file carries every record plus attached photos and documents, so it restores the same portfolio on another computer.").text_size(px(12.)))
                .child(div().h(px(1.)).bg(p.line))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(btn("data-demo", "Load sample data").on_click(cx.listener(|ws, _, _, cx| {
                            ws.confirm("Load sample data", "Replaces all current data with the sample portfolio. Use this for demos only.", "Load sample", true, |ws, w, cx| ws.load_demo(w, cx), cx)
                        })))
                        .child(Button::new("data-erase").small().danger().outline().label("Erase all data").on_click(cx.listener(|ws, _, _, cx| ws.erase_all(cx)))),
                ),
        );
        div()
            .child(page_header("Settings", "Firm profile, rent rules, license and data.", div()))
            .child(div().flex().gap(px(16.)).items_start().child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(16.)).child(company).child(rent_rules)).child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(16.)).child(license_card).child(data)))
            .into_any_element()
    }

    // ---------- import ----------

    pub fn prepare_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = period_start(&period_of(today()));
        let v = iso(first);
        let go_live = cx.new(|cx| InputState::new(window, cx).default_value(v));
        let sub = cx.subscribe_in(&go_live, window, |ws, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                ws.reparse_import(cx);
            }
        });
        sub.detach();
        self.import = Some(ImportState { file: None, text: String::new(), go_live, plan: None });
    }

    fn reparse_import(&mut self, cx: &mut Context<Self>) {
        let Some(st) = &self.import else { return };
        if st.text.is_empty() {
            return;
        }
        let go_live = parse_date(&st.go_live.read(cx).value()).unwrap_or_else(today);
        let plan = csvio::parse_rent_roll(&st.text, &self.db, go_live);
        if let Some(st) = &mut self.import {
            st.plan = Some(plan);
        }
        cx.notify();
    }

    fn choose_import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Import".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |ws, cx| ws.load_import_file(path, cx));
        })
        .detach();
    }

    pub fn load_import_file(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).to_string();
                if let Some(st) = &mut self.import {
                    st.file = Some(path);
                    st.text = text;
                }
                self.reparse_import(cx);
            }
            Err(e) => self.toast_err(format!("Cannot read the file: {e}"), cx),
        }
    }

    fn post_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plan) = self.import.as_ref().and_then(|s| s.plan.clone()) else { return };
        if let Some(n) = self.commit("", cx, |db| {
            let n = csvio::apply_import(&plan, db)?;
            db.post_rent(today());
            Ok(n)
        }) {
            self.import = None;
            self.toast(format!("Imported {} unit(s) and {n} lease(s)", plan.rows.len()), cx);
            self.go(Route::Properties, window, cx);
        }
    }

    pub fn render_import(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(st) = &self.import else { return div().into_any_element() };
        let go_live_input = st.go_live.clone();
        let go_live = parse_date(&go_live_input.read(cx).value());
        let file = st.file.as_ref().and_then(|f| f.file_name()).and_then(|n| n.to_str()).map(String::from);
        let plan = st.plan.clone();
        let crumbs = breadcrumb(vec![("Properties".into(), Some(self.nav(Route::Properties, cx))), ("Import spreadsheet".into(), None)]);
        let header = page_header("Import a rent roll", "Bring in units, residents, deposits held and opening balances, then check the totals before anything posts.", div());
        let steps = card()
            .child(card_header("1 · Prepare the file", Some("One row per unit. Leave the resident columns blank for vacant units.".into()), btn("imp-template", "Download template").icon(IconName::Download).on_click(cx.listener(|ws, _, w, cx| ws.save_file("nextlease-rent-roll-template.csv".into(), csvio::template(), w, cx)))))
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(muted(format!("Recognised columns: {}, Balance owed. Common names like \"Resident\", \"Move-in\" or \"Security deposit\" also work.", csvio::TEMPLATE_HEADERS.join(", "))).text_size(px(12.5)))
                    .child(
                        div()
                            .flex()
                            .gap(px(16.))
                            .items_end()
                            .child(div().w(px(240.)).flex().flex_col().gap(px(5.)).child(small_caps("Go-live month")).child(Input::new(&go_live_input)).child(muted(go_live.map(|d| format!("Rent posts from {}", fmt_period(&period_of(d)))).unwrap_or_else(|| "Enter a date".into())).text_size(px(11.5))))
                            .child(div().flex_1().child(muted("Enter each resident's balance owed before the go-live month. Earlier rent isn't re-posted, so totals match your old system.").text_size(px(12.5))))
                            .child(btn_primary("imp-choose", if file.is_some() { "Choose another file…" } else { "Choose CSV file…" }).icon(IconName::Upload).on_click(cx.listener(|ws, _, w, cx| ws.choose_import_file(w, cx)))),
                    ),
            );
        let preview: AnyElement = match plan {
            None => card().child(empty_state(IconName::FileSpreadsheet, "No file chosen", "Export your rent roll from Excel, Google Sheets or your old software as CSV.", div())).into_any_element(),
            Some(plan) => {
                let tiles = div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(kpi("imp-props", "New properties", plan.new_properties.to_string(), format!("{} new owner(s)", plan.new_owners), None, None))
                    .child(kpi("imp-units", "Units", plan.rows.len().to_string(), format!("{} new", plan.new_units), None, None))
                    .child(kpi("imp-leases", "Leases", plan.leases.to_string(), "residents created", None, None))
                    .child(kpi("imp-rent", "Monthly rent", self.money(plan.monthly_rent), "on imported leases", None, None))
                    .child(kpi("imp-dep", "Deposits held", self.money(plan.deposits), "recorded as held", None, None))
                    .child(kpi("imp-bal", "Opening balances", self.money(plan.balances), "owed before go-live", None, None));
                let issues = |list: &[String], tone: Tone, title: &str| {
                    (!list.is_empty()).then(|| {
                        let (bg, fg) = tone.colors();
                        let mut d = div().p(px(14.)).rounded(px(10.)).bg(bg).flex().flex_col().gap(px(4.)).child(div().font_weight(FontWeight::SEMIBOLD).text_color(fg).child(format!("{title} ({})", list.len())));
                        for e in list.iter().take(12) {
                            d = d.child(div().text_size(px(12.5)).child(e.clone()));
                        }
                        if list.len() > 12 {
                            d = d.child(muted(format!("…and {} more", list.len() - 12)).text_size(px(12.)));
                        }
                        d
                    })
                };
                let rows = plan
                    .rows
                    .iter()
                    .take(60)
                    .map(|r| {
                        Row::new(
                            format!("imp-{}", r.line),
                            vec![
                                muted(r.line.to_string()).into_any_element(),
                                stack(r.property.clone(), r.owner.clone()),
                                text(r.unit.clone()).into_any_element(),
                                if r.tenant.is_empty() { pill("Vacant", Tone::Warn).into_any_element() } else { stack(r.tenant.clone(), format!("{} – {}", r.start.map(fmt_date).unwrap_or_else(|| "go-live".into()), r.end.map(fmt_date).unwrap_or_else(|| "MTM".into()))) },
                                figure(if r.tenant.is_empty() { self.money(r.market_rent) } else { self.money(r.rent) }).into_any_element(),
                                figure(self.money(r.deposit)).into_any_element(),
                                figure(self.money(r.balance)).when(r.balance.is_positive(), |d| d.text_color(p.bad)).into_any_element(),
                            ],
                        )
                    })
                    .collect();
                let ok = plan.ok();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(tiles)
                    .children(issues(&plan.errors, Tone::Bad, "Fix these rows first"))
                    .children(issues(&plan.warnings, Tone::Warn, "Check these"))
                    .child(
                        card()
                            .child(card_header(format!("2 · Review {}", file.clone().unwrap_or_default()), Some(format!("{} row(s){}", plan.rows.len(), if plan.rows.len() > 60 { ", first 60 shown" } else { "" }).into()), div()))
                            .child(table(vec![Col::fixed("Row", 50.), Col::flex("Property", 2.), Col::fixed("Unit", 80.), Col::flex("Resident", 2.5), Col::fixed("Rent", 100.).right(), Col::fixed("Deposit", 100.).right(), Col::fixed("Balance", 100.).right()], rows, "No rows.")),
                    )
                    .child(
                        callout(
                            if ok { Tone::Good } else { Tone::Bad },
                            if ok { IconName::CircleCheck } else { IconName::CircleAlert },
                            div().child(if ok {
                                format!("Ready: {} leases, {} monthly rent, {} deposits held and {} in opening balances. Rent posts from {}.", plan.leases, self.money(plan.monthly_rent), self.money(plan.deposits), self.money(plan.balances), fmt_period(&period_of(plan.go_live)))
                            } else {
                                "Fix the errors in the file and choose it again. Nothing has been imported.".to_string()
                            }),
                            Button::new("imp-post").primary().label("Post import").disabled(!ok).on_click(cx.listener(|ws, _, w, cx| ws.post_import(w, cx))),
                        ),
                    )
                    .into_any_element()
            }
        };
        div().child(crumbs).child(header).child(div().flex().flex_col().gap(px(16.)).child(steps).child(preview)).into_any_element()
    }
}
