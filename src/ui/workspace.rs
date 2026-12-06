//! The main window: chrome bar, section tabs, the current page, overlays.
use super::form::{self, FormModal, Opt, SelectBox};
use super::kit::*;
use super::theme::{hex, pal};
use super::{open_license_terms, BackUp, Dismiss, GoBack, LicenseTerms, OpenDataFolder, OpenSearch, OpenSettings, RecordPayment};
use crate::core::dates::*;
use crate::core::license::{self, LicenseMode};
use crate::core::store::Store;
use crate::core::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::SelectEvent;
use gpui_kit::component::Sizable;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Overview,
    Properties,
    Residents,
    Ledger,
    Maintenance,
    Vendors,
    Owners,
    Banking,
    Reports,
    Settings,
    Unit(Id),
    Resident(Id),
    Owner(Id),
    MoveOut(Id),
    Reconcile(Id),
    Import,
}

impl Route {
    pub fn section(&self) -> Route {
        match self {
            Route::Unit(_) => Route::Properties,
            Route::Resident(_) | Route::MoveOut(_) => Route::Residents,
            Route::Owner(_) => Route::Owners,
            Route::Reconcile(_) => Route::Banking,
            Route::Import => Route::Properties,
            r => r.clone(),
        }
    }
}

pub const SECTIONS: [(Route, &str, IconName); 9] = [
    (Route::Overview, "Overview", IconName::LayoutDashboard),
    (Route::Properties, "Properties", IconName::Building2),
    (Route::Residents, "Residents", IconName::Users),
    (Route::Ledger, "Ledger", IconName::Receipt),
    (Route::Maintenance, "Maintenance", IconName::Wrench),
    (Route::Vendors, "Vendors & bills", IconName::HardHat),
    (Route::Owners, "Owners", IconName::BriefcaseBusiness),
    (Route::Banking, "Banking", IconName::Landmark),
    (Route::Reports, "Reports", IconName::ChartColumn),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Scope,
    New,
}

pub struct ConfirmModal {
    pub title: SharedString,
    pub body: SharedString,
    pub yes: SharedString,
    pub danger: bool,
    pub on_yes: Rc<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>,
}

pub enum Modal {
    Form(FormModal),
    Confirm(ConfirmModal),
    Receipt(Id),
    Inspection(InspectionEditor),
}

pub struct InspectionEditor {
    pub id: Option<Id>,
    pub unit_id: Id,
    pub lease_id: Option<Id>,
    pub move_out_id: Option<Id>,
    pub kind: InspectionKind,
    pub date: Entity<InputState>,
    pub rows: Vec<(String, Condition, Entity<InputState>)>,
    pub notes: Entity<InputState>,
    pub photos: Vec<PathBuf>,
    pub error: Option<String>,
}

pub struct Toast {
    pub id: u64,
    pub text: SharedString,
    pub error: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResidentFilter {
    Active,
    Owing,
    Ending,
    Upcoming,
    Past,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnitFilter {
    All,
    Leased,
    Vacant,
    MakeReady,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WoFilter {
    Open,
    Completed,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BillFilter {
    Unpaid,
    Paid,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnitTab {
    Leases,
    Ledger,
    Inspections,
    WorkOrders,
    Documents,
}

pub struct ReconState {
    pub account: Id,
    pub date: Entity<InputState>,
    pub balance: Entity<InputState>,
    pub selected: HashSet<(BankItemKind, Id)>,
}

pub struct MoveOutState {
    pub lease: Id,
    pub step: usize,
    pub date: Entity<InputState>,
    pub notice: Entity<InputState>,
    pub forwarding: Entity<InputState>,
    pub ded_desc: Entity<InputState>,
    pub ded_amount: Entity<InputState>,
    pub ded_kind: SelectBox,
    pub refund_method: SelectBox,
    pub task: Entity<InputState>,
}

pub struct ImportState {
    pub file: Option<PathBuf>,
    pub text: String,
    pub go_live: Entity<InputState>,
    pub plan: Option<csvio::ImportPlan>,
}

pub struct SettingsForm {
    pub fields: Vec<form::Field>,
    pub license_key: Entity<InputState>,
}

pub struct Workspace {
    pub db: Db,
    pub store: Store,
    pub license: LicenseMode,
    pub load_error: Option<String>,
    pub route: Route,
    pub history: Vec<Route>,
    pub scope: Option<Id>,
    pub focus: FocusHandle,
    pub modal: Option<Modal>,
    pub menu: Option<Menu>,
    pub toasts: Vec<Toast>,
    toast_seq: u64,
    pub palette_open: bool,
    pub palette_input: Entity<InputState>,
    pub palette_index: usize,
    pub search: Entity<InputState>,
    pub ledger_search: Entity<InputState>,
    pub resident_filter: ResidentFilter,
    pub unit_filter: UnitFilter,
    pub wo_filter: WoFilter,
    pub bill_filter: BillFilter,
    pub vendors_bills: bool,
    pub ledger_lease: Option<Id>,
    pub ledger_activity: bool,
    pub ledger_period: String,
    pub owner_period: String,
    pub bank_account: Option<Id>,
    pub unit_tab: UnitTab,
    pub resident_lease: Option<Id>,
    pub recon: Option<ReconState>,
    pub move_out: Option<MoveOutState>,
    pub import: Option<ImportState>,
    pub settings: Option<SettingsForm>,
    pub saved_at: Option<chrono::DateTime<chrono::Local>>,
    pub last_backup: Option<String>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = Store::new();
        let _ = std::fs::create_dir_all(&store.dir);
        let state = license::load_state(&store.dir);
        let license = license::status(&state, chrono::Utc::now());
        let (db, load_error) = match store.load() {
            Ok(Some(db)) => (db, None),
            Ok(None) => (Db::default(), None),
            Err(e) => (Db::default(), Some(e)),
        };
        let _ = store.daily_backup();
        let last_backup = store.latest_auto_backup();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let palette_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search residents, units, properties, vendors, owners…"));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search by name, unit, email or phone"));
        let ledger_search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a resident"));
        let subs = vec![
            // Follow the system's light or dark appearance as it changes.
            cx.observe_window_appearance(window, |_, window, cx| {
                super::theme::apply(window.appearance(), Some(window), cx);
                cx.notify();
            }),
            cx.subscribe_in(&palette_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    this.palette_index = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.palette_activate(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&search, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&ledger_search, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let period = period_of(today());
        let mut ws = Workspace {
            bank_account: db.default_bank_id(),
            db,
            store,
            license,
            load_error,
            route: Route::Overview,
            history: vec![],
            scope: None,
            focus,
            modal: None,
            menu: None,
            toasts: vec![],
            toast_seq: 0,
            palette_open: false,
            palette_input,
            palette_index: 0,
            search,
            ledger_search,
            resident_filter: ResidentFilter::Active,
            unit_filter: UnitFilter::All,
            wo_filter: WoFilter::Open,
            bill_filter: BillFilter::Unpaid,
            vendors_bills: false,
            ledger_lease: None,
            ledger_activity: false,
            ledger_period: period.clone(),
            owner_period: add_months_period(&period, -1),
            unit_tab: UnitTab::Leases,
            resident_lease: None,
            recon: None,
            move_out: None,
            import: None,
            settings: None,
            saved_at: None,
            last_backup,
            _subs: subs,
        };
        if let Some(e) = ws.load_error.clone() {
            ws.toast_err(format!("{e}. Restore a backup from Settings; nothing will be saved until then."), cx);
        } else if ws.db.onboarded && !ws.license.read_only() {
            // Post any rent that came due since the app was last opened.
            let mut next = ws.db.clone();
            if next.post_rent(today()) > 0 && ws.store.save(&next).is_ok() {
                ws.db = next;
            }
        }
        ws
    }

    pub fn cur(&self) -> Currency {
        Currency::new(&self.db.settings.currency)
    }

    pub fn money(&self, m: Money) -> String {
        self.cur().fmt(m)
    }

    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    // ---------- saving ----------

    /// Applies a change to a copy of the data, saves it, and only then makes it current.
    pub fn try_commit<T>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Db) -> Result<T, String>) -> Result<T, String> {
        if self.license.read_only() {
            return Err("Read-only: activate a license in Settings to make changes. Your records are safe.".into());
        }
        if self.load_error.is_some() {
            return Err("The data file could not be read. Restore a backup in Settings first.".into());
        }
        let mut next = self.db.clone();
        let out = f(&mut next)?;
        self.store.save(&next).map_err(|e| format!("Save failed: {e}"))?;
        self.db = next;
        self.saved_at = Some(chrono::Local::now());
        // First save of the day also takes the daily backup (a new install has none yet).
        let stamp = format!("nextlease-{}.json", iso(today()));
        if self.last_backup.as_deref() != Some(stamp.as_str()) && self.store.daily_backup().is_ok() {
            self.last_backup = self.store.latest_auto_backup();
        }
        cx.notify();
        Ok(out)
    }

    pub fn commit<T>(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>, f: impl FnOnce(&mut Db) -> Result<T, String>) -> Option<T> {
        match self.try_commit(cx, f) {
            Ok(v) => {
                let msg = msg.into();
                if !msg.is_empty() {
                    self.toast(msg, cx);
                }
                Some(v)
            }
            Err(e) => {
                self.toast_err(e, cx);
                None
            }
        }
    }

    pub fn toast(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.push_toast(msg.into(), false, cx);
    }

    pub fn toast_err(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.push_toast(msg.into(), true, cx);
    }

    fn push_toast(&mut self, text: SharedString, error: bool, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toasts.push(Toast { id, text, error });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(if error { 6000 } else { 3200 })).await;
            let _ = this.update(cx, |this, cx| {
                this.toasts.retain(|t| t.id != id);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---------- navigation ----------

    pub fn go(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        if route != self.route {
            self.history.push(self.route.clone());
            if self.history.len() > 40 {
                self.history.remove(0);
            }
        }
        self.enter(route, window, cx);
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.history.pop().unwrap_or_else(|| self.route.section());
        self.enter(target, window, cx);
    }

    fn enter(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.palette_open = false;
        match &route {
            Route::Settings => self.prepare_settings(window, cx),
            Route::Reconcile(acct) => self.prepare_recon(acct.clone(), window, cx),
            Route::MoveOut(lease) => self.prepare_move_out(lease.clone(), window, cx),
            Route::Import if self.import.is_none() => self.prepare_import(window, cx),
            Route::Resident(_) => self.resident_lease = None,
            Route::Unit(_) => self.unit_tab = UnitTab::Leases,
            _ => {}
        }
        self.route = route;
        cx.notify();
    }

    pub fn nav(&self, route: Route, cx: &mut Context<Self>) -> Click {
        Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| this.go(route.clone(), window, cx)))
    }

    pub fn on(&self, cx: &mut Context<Self>, f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Click {
        Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| f(this, window, cx)))
    }

    // ---------- modals ----------

    pub fn open_form(&mut self, mut form: FormModal, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.palette_open = false;
        let mut subs = Vec::new();
        for f in &form.fields {
            match &f.control {
                form::Control::Pick(state) => {
                    let key = f.key;
                    subs.push(cx.subscribe_in(state, window, move |this, _, ev: &SelectEvent<Vec<Opt>>, window, cx| {
                        let SelectEvent::Confirm(Some(value)) = ev else { return };
                        let handler = match &this.modal {
                            Some(Modal::Form(f)) => f.on_pick.clone(),
                            _ => None,
                        };
                        if let Some(h) = handler {
                            h(this, key, value.as_ref(), window, cx);
                        }
                        cx.notify();
                    }));
                }
                form::Control::Text(state) => {
                    subs.push(cx.subscribe_in(state, window, |this, _, ev: &InputEvent, window, cx| match ev {
                        InputEvent::PressEnter { .. } => this.submit_form(window, cx),
                        InputEvent::Change => cx.notify(),
                        _ => {}
                    }));
                }
                form::Control::Area(_) => {}
            }
        }
        if let Some(form::Control::Text(first)) = form.fields.first().map(|f| f.control.clone()) {
            first.update(cx, |s, cx| s.focus(window, cx));
        }
        form._subs = subs;
        self.modal = Some(Modal::Form(form));
        cx.notify();
    }

    pub fn submit_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Form(form)) = &self.modal else { return };
        let handler = form.on_submit.clone();
        let values = match form.values(cx) {
            Ok(v) => v,
            Err(e) => {
                if let Some(Modal::Form(form)) = &mut self.modal {
                    form.error = Some(e.into());
                }
                cx.notify();
                return;
            }
        };
        // The form steps aside so the handler can open a follow-up (e.g. a receipt).
        let taken = self.modal.take();
        if let Err(e) = handler(self, &values, window, cx) {
            self.modal = taken;
            if let Some(Modal::Form(form)) = &mut self.modal {
                form.error = Some(e.into());
            }
        }
        cx.notify();
    }

    pub fn confirm(
        &mut self,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
        yes: impl Into<SharedString>,
        danger: bool,
        on_yes: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        self.modal = Some(Modal::Confirm(ConfirmModal { title: title.into(), body: body.into(), yes: yes.into(), danger, on_yes: Rc::new(on_yes) }));
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        cx.notify();
    }

    // ---------- files ----------

    /// Asks where to save, then writes the bytes.
    pub fn save_file(&mut self, name: String, bytes: Vec<u8>, window: &mut Window, cx: &mut Context<Self>) {
        let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir);
        let path = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else { return };
            let result = crate::core::store::write_atomic(&path, &bytes);
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.toast(format!("Saved {}", path.file_name().and_then(|n| n.to_str()).unwrap_or("file")), cx),
                Err(e) => this.toast_err(e, cx),
            });
        })
        .detach();
    }

    /// Writes a document to the data folder and opens it in the system
    /// viewer, where it can be printed.
    pub fn open_document(&mut self, name: &str, bytes: Option<Vec<u8>>, cx: &mut Context<Self>) {
        let Some(bytes) = bytes else {
            self.toast_err("Nothing to print.", cx);
            return;
        };
        match self.store.write_document(name, &bytes) {
            Ok(path) => {
                if std::env::var_os("NEXTLEASE_NO_OPEN").is_none() {
                    cx.open_url(&format!("file://{}", path.display()));
                }
                self.toast(format!("Opened {name} for printing"), cx);
            }
            Err(e) => self.toast_err(e, cx),
        }
    }

    pub fn export_csv(&mut self, name: &str, rows: Vec<Vec<String>>, window: &mut Window, cx: &mut Context<Self>) {
        self.save_file(name.to_string(), csvio::to_csv(&rows), window, cx);
    }

    // ---------- command palette ----------

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.db.onboarded {
            return;
        }
        self.menu = None;
        self.palette_open = true;
        self.palette_index = 0;
        self.palette_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    fn palette_items(&self, cx: &App) -> Vec<(IconName, String, String, PaletteTarget)> {
        let q = self.palette_input.read(cx).value().to_string();
        let mut items = Vec::new();
        for h in self.db.search(&q, today(), 12) {
            let icon = match h.kind {
                HitKind::Resident => IconName::UserRound,
                HitKind::Unit => IconName::DoorOpen,
                HitKind::Property => IconName::Building2,
                HitKind::Vendor => IconName::HardHat,
                HitKind::Owner => IconName::BriefcaseBusiness,
                HitKind::WorkOrder => IconName::Wrench,
            };
            items.push((icon, h.title.clone(), format!("{} · {}", h.kind.label(), h.subtitle), PaletteTarget::Hit(h.kind, h.id)));
        }
        let ql = q.trim().to_lowercase();
        for (i, (label, icon)) in PALETTE_ACTIONS.iter().enumerate() {
            if ql.is_empty() || label.to_lowercase().contains(&ql) {
                items.push((*icon, label.to_string(), "Action".into(), PaletteTarget::Action(i)));
            }
        }
        items
    }

    fn palette_activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.palette_items(cx);
        let Some((_, _, _, target)) = items.into_iter().nth(self.palette_index) else { return };
        self.palette_open = false;
        self.run_palette(target, window, cx);
    }

    fn run_palette(&mut self, target: PaletteTarget, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        match target {
            PaletteTarget::Hit(kind, id) => match kind {
                HitKind::Resident => self.go(Route::Resident(id), window, cx),
                HitKind::Unit => self.go(Route::Unit(id), window, cx),
                HitKind::Property => {
                    self.scope = Some(id);
                    self.go(Route::Properties, window, cx)
                }
                HitKind::Owner => self.go(Route::Owner(id), window, cx),
                HitKind::Vendor => {
                    self.vendors_bills = false;
                    self.go(Route::Vendors, window, cx)
                }
                HitKind::WorkOrder => self.edit_work_order(id, window, cx),
            },
            PaletteTarget::Action(i) => match i {
                0 => self.record_payment(None, window, cx),
                1 => self.new_lease(None, window, cx),
                2 => self.new_work_order(None, window, cx),
                3 => self.new_property(window, cx),
                4 => self.new_owner(window, cx),
                5 => self.new_bill(None, window, cx),
                6 => self.go(Route::Import, window, cx),
                7 => self.backup_now(window, cx),
                8 => self.assess_late_fees(cx),
                _ => self.go(Route::Settings, window, cx),
            },
        }
        cx.notify();
    }

    pub fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
        cx.notify();
    }

    pub fn escape(&mut self, cx: &mut Context<Self>) {
        if self.palette_open {
            self.palette_open = false;
        } else if self.menu.is_some() {
            self.menu = None;
        } else if self.modal.is_some() {
            self.modal = None;
        }
        cx.notify();
    }

    // ---------- shell ----------

    fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal();
        let onboarded = self.db.onboarded;
        let scope_label = self.scope().map(|id| self.db.property_name(id)).unwrap_or_else(|| "All properties".into());
        let mac = cfg!(target_os = "macos");
        div()
            .flex()
            .items_center()
            .h(px(56.))
            .flex_shrink_0()
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.line)
            .pl(px(if mac { 86. } else { 18. }))
            .pr(px(16.))
            .gap(px(14.))
            .child(
                div()
                    .id("brand")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(brand_mark(30.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(wordmark(17., p.chrome_ink))
                            .child(div().text_size(px(8.5)).font_weight(FontWeight::MEDIUM).text_color(p.chrome_muted).child(spaced("PROPERTY MANAGEMENT"))),
                    ),
            )
            .when(onboarded, |bar| {
                bar.child(
                    div()
                        .id("scope")
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .ml(px(8.))
                        .px(px(10.))
                        .h(px(32.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(p.chrome_line)
                        .text_size(px(12.5))
                        .text_color(p.chrome_ink)
                        .cursor_pointer()
                        .hover(|s| s.bg(p.chrome_raised))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::Scope, cx)))
                        .child(icon(IconName::Building2, 13., if self.scope.is_some() { p.accent } else { p.chrome_muted }))
                        .child(div().max_w(px(180.)).truncate().child(scope_label))
                        .child(icon(IconName::ChevronDown, 12., p.chrome_muted)),
                )
                .child(
                    div()
                        .id("search-trigger")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w(px(340.))
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(7.))
                        .bg(p.chrome_raised)
                        .text_size(px(12.5))
                        .text_color(p.chrome_muted)
                        .cursor_pointer()
                        .hover(|s| s.bg(p.sunken))
                        .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                        .child(icon(IconName::Search, 13., p.chrome_muted))
                        .child(div().flex_1().child("Search residents, units, vendors…"))
                        .child(kbd(if mac { "⌘K" } else { "Ctrl K" })),
                )
            })
            .child(div().id("drag").flex_1().h_full().on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()))
            .when(onboarded, |bar| {
                bar.child(
                    div()
                        .id("new-menu")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(11.))
                        .h(px(32.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(p.chrome_line)
                        .text_size(px(12.5))
                        .text_color(p.chrome_ink)
                        .cursor_pointer()
                        .hover(|s| s.bg(p.chrome_raised))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(Menu::New, cx)))
                        .child(icon(IconName::Plus, 13., p.chrome_ink))
                        .child("New"),
                )
                .child(
                    div()
                        .id("record-payment")
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .px(px(13.))
                        .h(px(32.))
                        .rounded(px(7.))
                        .bg(p.accent)
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(hex(0xffffff))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.accent_hover))
                        .on_click(cx.listener(|this, _, window, cx| this.record_payment(None, window, cx)))
                        .child(icon(IconName::HandCoins, 14., hex(0xffffff)))
                        .child("Record payment"),
                )
            })
    }

    fn section_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal();
        let section = self.route.section();
        let tab = |route: Route, label: &'static str, name: IconName, cx: &mut Context<Self>| {
            let active = section == route;
            div()
                .id(SharedString::from(format!("tab-{label}")))
                .flex()
                .items_center()
                .gap(px(7.))
                .h_full()
                .px(px(10.))
                .border_b_2()
                .border_color(if active { p.accent } else { hexa_clear() })
                .text_size(px(13.))
                .text_color(if active { p.ink } else { p.muted })
                .when(active, |d| d.font_weight(FontWeight::SEMIBOLD))
                .cursor_pointer()
                .hover(|s| s.text_color(p.ink))
                .on_click(self.nav(route, cx))
                .child(icon(name, 14., if active { p.accent } else { p.faint }))
                .child(label)
        };
        let mut bar = div().flex().items_center().h(px(44.)).flex_shrink_0().px(px(18.)).gap(px(2.)).bg(p.surface).border_b_1().border_color(p.line);
        for (route, label, name) in SECTIONS {
            bar = bar.child(tab(route, label, name, cx));
        }
        bar.child(div().flex_1()).child(tab(Route::Settings, "Settings", IconName::Settings, cx))
    }

    fn banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = pal();
        let bar = |tone: Tone, name: IconName, body: String, action: Option<(&str, Click)>| {
            let (bg, fg) = tone.colors();
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(24.))
                .py(px(8.))
                .bg(bg)
                .border_b_1()
                .border_color(fg.opacity(0.2))
                .text_size(px(12.5))
                .text_color(p.ink)
                .child(icon(name, 14., fg))
                .child(div().flex_1().child(body))
                .children(action.map(|(label, click)| {
                    div()
                        .id("banner-action")
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .cursor_pointer()
                        .on_click(click)
                        .child(label.to_string())
                        .child(icon(IconName::ArrowRight, 12., fg))
                }))
                .into_any_element()
        };
        if !self.db.onboarded {
            return None;
        }
        match &self.license {
            LicenseMode::Expired { reason } => {
                return Some(bar(Tone::Bad, IconName::Lock, format!("Read-only. {reason}. Your records are safe and can still be viewed, printed and exported."), Some(("Enter license key", self.nav(Route::Settings, cx)))))
            }
            LicenseMode::Trial { days_left } if *days_left <= 7 => {
                return Some(bar(Tone::Warn, IconName::Clock, format!("Free trial: {days_left} day(s) left."), Some(("Enter license key", self.nav(Route::Settings, cx)))))
            }
            _ => {}
        }
        if self.db.demo {
            return Some(bar(
                Tone::Info,
                IconName::Sparkles,
                "You're exploring a sample portfolio. Changes stay on this computer.".into(),
                Some(("Start my real portfolio", self.on(cx, |this, _, cx| this.leave_demo(cx)))),
            ));
        }
        None
    }

    fn status_bar(&self) -> impl IntoElement {
        let p = pal();
        let (dot_color, lic) = match &self.license {
            LicenseMode::Licensed(l) => (p.good, format!("Licensed to {} · {} seat(s)", l.firm, l.seats)),
            LicenseMode::Trial { days_left } => (p.warn, format!("Trial · {days_left} day(s) left")),
            LicenseMode::Expired { .. } => (p.bad, "Read-only".to_string()),
        };
        let saved = match self.saved_at {
            Some(t) => format!("All changes saved · {}", t.format("%-I:%M %p")),
            None => "Saved on this computer".into(),
        };
        let backup = self
            .last_backup
            .as_deref()
            .and_then(|n| n.strip_prefix("nextlease-").or_else(|| n.strip_prefix("keystone-"))?.strip_suffix(".json").and_then(parse_date))
            .map(|d| format!("Auto-backup {}", fmt_date(d)))
            .unwrap_or_else(|| "Auto-backup daily".into());
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .h(px(28.))
            .flex_shrink_0()
            .px(px(18.))
            .bg(p.surface_alt)
            .border_t_1()
            .border_color(p.line)
            .text_size(px(11.5))
            .text_color(p.muted)
            .child(div().flex().items_center().gap(px(6.)).child(dot(dot_color)).child(lic))
            .child(div().flex().items_center().gap(px(6.)).child(icon(IconName::CircleCheck, 12., p.good)).child(saved))
            .child(div().flex().items_center().gap(px(6.)).child(icon(IconName::ShieldCheck, 12., p.faint)).child(backup))
            .child(div().flex_1())
            .child(div().max_w(px(260.)).truncate().child(self.db.settings.company.clone()))
            .child("·")
            .child(format!("NextLease v{}", env!("CARGO_PKG_VERSION")))
    }

    fn menu_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu?;
        let p = pal();
        let item = |id: String, name: IconName, label: String, active: bool, click: Click| {
            div()
                .id(SharedString::from(id))
                .flex()
                .items_center()
                .gap(px(9.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(6.))
                .text_size(px(13.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.accent_soft).text_color(p.accent_ink))
                .hover(|s| s.bg(p.hover))
                .on_click(click)
                .child(icon(name, 14., if active { p.accent } else { p.muted }))
                .child(label)
        };
        let mut list = div().flex().flex_col().p(px(5.)).gap(px(1.));
        let left = match menu {
            Menu::Scope => {
                list = list.child(item("scope-all".into(), IconName::Building, "All properties".into(), self.scope.is_none(), self.on(cx, |this, _, cx| {
                    this.scope = None;
                    this.menu = None;
                    cx.notify();
                })));
                for prop in &self.db.properties {
                    let id = prop.id.clone();
                    let units = self.db.units.iter().filter(|u| u.property_id == prop.id).count();
                    list = list.child(item(format!("scope-{}", prop.id), IconName::Building2, format!("{}  ·  {units} units", prop.name), self.scope.as_deref() == Some(&prop.id), self.on(cx, move |this, _, cx| {
                        this.scope = Some(id.clone());
                        this.menu = None;
                        cx.notify();
                    })));
                }
                if cfg!(target_os = "macos") { 262. } else { 194. }
            }
            Menu::New => {
                let entries: [(IconName, &str, fn(&mut Workspace, &mut Window, &mut Context<Workspace>)); 7] = [
                    (IconName::KeyRound, "New lease", |w, win, cx| w.new_lease(None, win, cx)),
                    (IconName::Wrench, "New work order", |w, win, cx| w.new_work_order(None, win, cx)),
                    (IconName::FileText, "New vendor bill", |w, win, cx| w.new_bill(None, win, cx)),
                    (IconName::Building2, "Add property", |w, win, cx| w.new_property(win, cx)),
                    (IconName::BriefcaseBusiness, "Add owner", |w, win, cx| w.new_owner(win, cx)),
                    (IconName::HardHat, "Add vendor", |w, win, cx| w.new_vendor(win, cx)),
                    (IconName::FileSpreadsheet, "Import spreadsheet", |w, win, cx| w.go(Route::Import, win, cx)),
                ];
                for (i, (name, label, f)) in entries.into_iter().enumerate() {
                    list = list.child(item(format!("new-{i}"), name, label.into(), false, self.on(cx, move |this, win, cx| {
                        this.menu = None;
                        f(this, win, cx)
                    })));
                }
                -1.
            }
        };
        let panel = div()
            .absolute()
            .top(px(50.))
            .w(px(260.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(10.))
            .shadow_lg()
            .occlude()
            .child(list);
        let panel = if left >= 0. { panel.left(px(left)) } else { panel.right(px(150.)) };
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("menu-scrim")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            cx.notify();
                        })),
                )
                .child(panel)
                .into_any_element(),
        )
    }

    fn palette_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.palette_open {
            return None;
        }
        let p = pal();
        let items = self.palette_items(cx);
        let n = items.len();
        let index = self.palette_index.min(n.saturating_sub(1));
        let mut list = div().id("palette-list").flex().flex_col().max_h(px(380.)).overflow_y_scroll().p(px(6.));
        if n == 0 {
            list = list.child(div().p(px(18.)).text_size(px(13.)).text_color(p.muted).child("No matches. Try a name, unit number, email or phone."));
        }
        for (i, (name, title, sub, target)) in items.into_iter().enumerate() {
            let active = i == index;
            list = list.child(
                div()
                    .id(SharedString::from(format!("pal-{i}")))
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(active, |d| d.bg(p.accent_soft))
                    .hover(|s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, window, cx| this.run_palette(target.clone(), window, cx)))
                    .child(
                        div()
                            .size(px(28.))
                            .rounded(px(7.))
                            .bg(if active { p.surface } else { p.sunken })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(name, 14., if active { p.accent } else { p.ink2 })),
                    )
                    .child(stack(title, sub))
                    .child(div().flex_1())
                    .when(active, |d| d.child(icon(IconName::CornerDownLeft, 13., p.muted))),
            );
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .pt(px(90.))
                .child(
                    div()
                        .id("palette-scrim")
                        .absolute()
                        .inset_0()
                        .bg(p.scrim)
                        .occlude()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.palette_open = false;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("palette")
                        .w(px(600.))
                        .max_h(px(470.))
                        .flex()
                        .flex_col()
                        .bg(p.surface)
                        .rounded(px(12.))
                        .shadow_lg()
                        .occlude()
                        .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                            "down" => {
                                this.palette_index = (this.palette_index + 1).min(n.saturating_sub(1));
                                cx.stop_propagation();
                                cx.notify();
                            }
                            "up" => {
                                this.palette_index = this.palette_index.saturating_sub(1);
                                cx.stop_propagation();
                                cx.notify();
                            }
                            "escape" => {
                                this.palette_open = false;
                                window.focus(&this.focus, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }
                            _ => {}
                        }))
                        .child(
                            div()
                                .p(px(10.))
                                .border_b_1()
                                .border_color(p.line)
                                .child(Input::new(&self.palette_input).large().appearance(false).prefix(icon(IconName::Search, 16., p.muted))),
                        )
                        .child(list)
                        .child(
                            div()
                                .flex()
                                .gap(px(14.))
                                .px(px(14.))
                                .py(px(8.))
                                .border_t_1()
                                .border_color(p.line)
                                .text_size(px(11.5))
                                .text_color(p.muted)
                                .child("↑↓ to move")
                                .child("↵ to open")
                                .child("esc to close"),
                        ),
                )
                .into_any_element(),
        )
    }

    fn modal_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = pal();
        let (panel, width): (AnyElement, f32) = match self.modal.as_ref()? {
            Modal::Form(f) => (self.render_form(f, cx).into_any_element(), f.width),
            Modal::Confirm(c) => (self.render_confirm(c, cx).into_any_element(), 460.),
            Modal::Receipt(id) => (self.render_receipt(id.clone(), cx), 520.),
            Modal::Inspection(_) => (self.render_inspection_editor(window, cx), 700.),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("modal-scrim")
                        .absolute()
                        .inset_0()
                        .bg(p.scrim)
                        .occlude()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            if !matches!(this.modal, Some(Modal::Inspection(_))) {
                                this.close_modal(cx);
                            }
                        })),
                )
                .child(
                    div()
                        .id("modal")
                        .w(px(width))
                        .max_h(relative(0.9))
                        .flex()
                        .flex_col()
                        .bg(p.surface)
                        .rounded(px(14.))
                        .shadow_lg()
                        .occlude()
                        .overflow_hidden()
                        .child(panel),
                )
                .into_any_element(),
        )
    }

    pub fn modal_head(&self, title: SharedString, subtitle: Option<SharedString>, cx: &mut Context<Self>) -> Div {
        let p = pal();
        div()
            .flex()
            .items_start()
            .justify_between()
            .px(px(22.))
            .pt(px(20.))
            .pb(px(14.))
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(display(title, 20.))
                    .children(subtitle.map(|s| div().text_size(px(12.5)).text_color(p.muted).child(s))),
            )
            .child(
                div()
                    .id("modal-close")
                    .size(px(28.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.sunken))
                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                    .child(icon(IconName::X, 15., p.muted)),
            )
    }

    pub fn modal_foot(&self, error: Option<SharedString>, actions: impl IntoElement) -> Div {
        let p = pal();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(22.))
            .py(px(14.))
            .border_t_1()
            .border_color(p.line)
            .bg(p.surface_alt)
            .child(div().flex_1().text_size(px(12.5)).text_color(p.bad).children(error))
            .child(div().flex().gap(px(8.)).child(actions))
    }

    fn render_form(&self, f: &FormModal, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.cur();
        div()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .child(self.modal_head(f.title.clone(), f.subtitle.clone(), cx))
            .child(div().id("form-body").flex_1().min_h(px(0.)).overflow_y_scroll().px(px(22.)).py(px(18.)).child(form::render_fields(&f.fields, cx, &cur)))
            .child(
                self.modal_foot(
                    f.error.clone(),
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(Button::new("form-cancel").label("Cancel").on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))))
                        .child(Button::new("form-submit").primary().label(f.submit_label.clone()).on_click(cx.listener(|this, _, window, cx| this.submit_form(window, cx)))),
                ),
            )
    }

    fn render_confirm(&self, c: &ConfirmModal, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal();
        let handler = c.on_yes.clone();
        let yes = Button::new("confirm-yes").label(c.yes.clone()).on_click(cx.listener(move |this, _, window, cx| {
            this.modal = None;
            handler(this, window, cx);
            cx.notify();
        }));
        div()
            .flex()
            .flex_col()
            .child(self.modal_head(c.title.clone(), None, cx))
            .child(div().px(px(22.)).py(px(18.)).text_size(px(13.5)).line_height(px(20.)).text_color(p.ink2).child(c.body.clone()))
            .child(
                self.modal_foot(
                    None,
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(Button::new("confirm-no").label("Cancel").on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))))
                        .child(if c.danger { yes.danger() } else { yes.primary() }),
                ),
            )
    }

    fn toasts_view(&self) -> impl IntoElement {
        let p = pal();
        let mut stack = div().absolute().bottom(px(42.)).left_0().right_0().flex().flex_col().items_center().gap(px(8.));
        for t in &self.toasts {
            stack = stack.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .max_w(px(560.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(9.))
                    .bg(if t.error { p.bad } else { p.contrast_bg })
                    .shadow_lg()
                    .text_size(px(13.))
                    .text_color(if t.error { hex(0xffffff) } else { p.contrast_ink })
                    .child(icon(if t.error { IconName::CircleAlert } else { IconName::CircleCheck }, 14., if t.error { hex(0xffffff) } else { p.good }))
                    .child(t.text.clone()),
            );
        }
        stack
    }

    pub fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.db.onboarded {
            return self.render_welcome(cx);
        }
        match self.route.clone() {
            Route::Overview => self.render_overview(cx),
            Route::Properties => self.render_properties(cx),
            Route::Residents => self.render_residents(cx),
            Route::Ledger => self.render_ledger(cx),
            Route::Maintenance => self.render_maintenance(cx),
            Route::Vendors => self.render_vendors(cx),
            Route::Owners => self.render_owners(cx),
            Route::Banking => self.render_banking(cx),
            Route::Reports => self.render_reports(cx),
            Route::Settings => self.render_settings(window, cx),
            Route::Unit(id) => self.render_unit(&id, cx),
            Route::Resident(id) => self.render_resident(&id, cx),
            Route::Owner(id) => self.render_owner(&id, cx),
            Route::MoveOut(id) => self.render_move_out(&id, window, cx),
            Route::Reconcile(id) => self.render_reconcile(&id, cx),
            Route::Import => self.render_import(cx),
        }
    }
}

#[derive(Clone)]
enum PaletteTarget {
    Hit(HitKind, Id),
    Action(usize),
}

const PALETTE_ACTIONS: [(&str, IconName); 10] = [
    ("Record a payment", IconName::HandCoins),
    ("New lease", IconName::KeyRound),
    ("New work order", IconName::Wrench),
    ("Add property", IconName::Building2),
    ("Add owner", IconName::BriefcaseBusiness),
    ("New vendor bill", IconName::FileText),
    ("Import spreadsheet", IconName::FileSpreadsheet),
    ("Back up now", IconName::Database),
    ("Assess late fees", IconName::Clock),
    ("Settings", IconName::Settings),
];

fn hexa_clear() -> Hsla {
    super::theme::hexa(0xffffff, 0.)
}

/// The NextLease mark: a node "N" on the brand gradient (assets/brand/mark.svg).
pub fn brand_mark(size: f32) -> Img {
    img("brand/mark.svg").size(px(size)).flex_shrink_0()
}

/// `NextLease`: "Next" set light, "Lease" set bold, like the Nexttek wordmarks.
pub fn wordmark(size: f32, color: Hsla) -> Div {
    div()
        .flex()
        .items_baseline()
        .text_size(px(size))
        .line_height(px(size * 1.15))
        .text_color(color)
        .child(div().font_weight(FontWeight::NORMAL).child("Next"))
        .child(div().font_weight(FontWeight::BOLD).child("Lease"))
}

/// Letter-spaced small caps, as in the Nexttek descriptor line.
pub fn spaced(s: &str) -> String {
    s.chars().map(|c| if c == ' ' { "\u{2002}".to_string() } else { c.to_string() }).collect::<Vec<_>>().join("\u{2009}")
}

/// The firm's own monogram for receipts and statements it hands out.
pub fn firm_monogram(company: &str, size: f32) -> Div {
    let p = pal();
    let initials: String = company.split_whitespace().filter(|w| w.chars().next().is_some_and(|c| c.is_alphanumeric())).filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    div()
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(size * 0.26))
        .bg(p.contrast_bg)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.4))
        .font_weight(FontWeight::BOLD)
        .text_color(p.contrast_ink)
        .child(if initials.is_empty() { "•".to_string() } else { initials })
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal();
        let onboarded = self.db.onboarded;
        let page = self.page(window, cx);
        let banner = self.banner(cx);
        let menu = self.menu_overlay(cx);
        let palette = self.palette_overlay(cx);
        let modal = self.modal_overlay(window, cx);
        div()
            .key_context("Workspace")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenSearch, window, cx| this.open_palette(window, cx)))
            .on_action(cx.listener(|this, _: &RecordPayment, window, cx| {
                if this.db.onboarded {
                    this.record_payment(None, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.go(Route::Settings, window, cx)))
            .on_action(cx.listener(|_, _: &LicenseTerms, window, cx| open_license_terms(window, cx)))
            .on_action(cx.listener(|this, _: &BackUp, window, cx| this.backup_now(window, cx)))
            .on_action(cx.listener(|this, _: &OpenDataFolder, _, cx| {
                let dir = this.store.dir.clone();
                cx.open_url(&format!("file://{}", dir.display()));
            }))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.escape(cx)))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.back(window, cx)))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(p.canvas)
            .text_color(p.ink)
            .text_size(px(13.5))
            .child(self.top_bar(cx))
            .when(onboarded, |d| d.child(self.section_bar(cx)))
            .children(banner)
            .child(
                div()
                    .id("page-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(div().px(px(32.)).pt(px(26.)).pb(px(48.)).max_w(px(1480.)).w_full().mx_auto().child(page)),
            )
            .child(self.status_bar())
            .children(menu)
            .children(palette)
            .children(modal)
            .child(self.toasts_view())
    }
}

/// A light button used in tables and card headers.
pub fn btn(id: impl Into<ElementId>, label: &str) -> Button {
    Button::new(id).small().outline().label(label.to_string())
}

pub fn btn_primary(id: impl Into<ElementId>, label: &str) -> Button {
    Button::new(id).small().primary().label(label.to_string())
}

pub fn btn_icon(id: impl Into<ElementId>, name: IconName, tip: &str) -> Button {
    Button::new(id).small().ghost().icon(name).tooltip(tip.to_string())
}
