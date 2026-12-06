//! Modal forms built from typed fields. The workspace owns the open form and
//! runs its submit handler with full access to the app state.
use super::theme::pal;
use super::workspace::Workspace;
use crate::core::dates::{fmt_date, iso, parse_date};
use crate::core::money::{Currency, Money};
use chrono::NaiveDate;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{IndexPath, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Opt {
    pub value: SharedString,
    pub label: SharedString,
}

impl SearchableListItem for Opt {
    type Value = SharedString;
    fn title(&self) -> SharedString {
        self.label.clone()
    }
    fn value(&self) -> &SharedString {
        &self.value
    }
}

pub fn opts<I, A, B>(items: I) -> Vec<Opt>
where
    I: IntoIterator<Item = (A, B)>,
    A: Into<SharedString>,
    B: Into<SharedString>,
{
    items.into_iter().map(|(v, l)| Opt { value: v.into(), label: l.into() }).collect()
}

pub type SelectBox = Entity<SelectState<Vec<Opt>>>;

#[derive(Clone)]
pub enum Control {
    Text(Entity<InputState>),
    Area(Entity<TextareaState>),
    Pick(SelectBox),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Money,
    Date,
    Number,
    Select,
    Area,
}

#[derive(Clone)]
pub struct Field {
    pub key: &'static str,
    pub label: SharedString,
    pub kind: Kind,
    pub required: bool,
    pub half: bool,
    pub hint: Option<SharedString>,
    pub control: Control,
}

impl Field {
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn half(mut self) -> Self {
        self.half = true;
        self
    }
    pub fn hint(mut self, h: impl Into<SharedString>) -> Self {
        self.hint = Some(h.into());
        self
    }
}

fn input(value: &str, placeholder: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let value = value.to_string();
    let placeholder = placeholder.to_string();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
}

pub fn text(key: &'static str, label: &str, value: &str, window: &mut Window, cx: &mut App) -> Field {
    Field { key, label: label.to_string().into(), kind: Kind::Text, required: false, half: false, hint: None, control: Control::Text(input(value, "", window, cx)) }
}

pub fn number(key: &'static str, label: &str, value: Option<f64>, window: &mut Window, cx: &mut App) -> Field {
    let v = value.map(|x| if x.fract() == 0.0 { format!("{}", x as i64) } else { x.to_string() }).unwrap_or_default();
    Field { key, label: label.to_string().into(), kind: Kind::Number, required: false, half: false, hint: None, control: Control::Text(input(&v, "", window, cx)) }
}

pub fn money(key: &'static str, label: &str, value: Option<Money>, window: &mut Window, cx: &mut App) -> Field {
    let v = value.map(|m| m.plain()).unwrap_or_default();
    Field { key, label: label.to_string().into(), kind: Kind::Money, required: false, half: false, hint: None, control: Control::Text(input(&v, "0.00", window, cx)) }
}

pub fn date(key: &'static str, label: &str, value: Option<NaiveDate>, window: &mut Window, cx: &mut App) -> Field {
    let v = value.map(iso).unwrap_or_default();
    Field { key, label: label.to_string().into(), kind: Kind::Date, required: false, half: false, hint: None, control: Control::Text(input(&v, "YYYY-MM-DD or 12/31/2026", window, cx)) }
}

pub fn area(key: &'static str, label: &str, value: &str, window: &mut Window, cx: &mut App) -> Field {
    let value = value.to_string();
    let state = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6).default_value(value));
    Field { key, label: label.to_string().into(), kind: Kind::Area, required: false, half: false, hint: None, control: Control::Area(state) }
}

pub fn select_box(options: Vec<Opt>, selected: &str, window: &mut Window, cx: &mut App) -> SelectBox {
    let ix = options.iter().position(|o| o.value.as_ref() == selected).map(IndexPath::new);
    let searchable = options.len() > 8;
    cx.new(|cx| SelectState::new(options, ix, window, cx).searchable(searchable))
}

pub fn select(key: &'static str, label: &str, options: Vec<Opt>, selected: &str, window: &mut Window, cx: &mut App) -> Field {
    Field {
        key,
        label: label.to_string().into(),
        kind: Kind::Select,
        required: false,
        half: false,
        hint: None,
        control: Control::Pick(select_box(options, selected, window, cx)),
    }
}

/// Raw values read from a form, with typed accessors.
pub struct Values(pub HashMap<&'static str, String>);

impl Values {
    pub fn str(&self, key: &str) -> String {
        self.0.get(key).cloned().unwrap_or_default()
    }
    pub fn opt(&self, key: &str) -> Option<String> {
        Some(self.str(key)).filter(|s| !s.is_empty())
    }
    pub fn money(&self, key: &str) -> Money {
        Money::parse(&self.str(key)).unwrap_or_default()
    }
    pub fn date(&self, key: &str) -> Option<NaiveDate> {
        parse_date(&self.str(key))
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        self.str(key).replace(',', "").trim().parse().ok()
    }
}

pub type Submit = Rc<dyn Fn(&mut Workspace, &Values, &mut Window, &mut Context<Workspace>) -> Result<(), String>>;
pub type OnPick = Rc<dyn Fn(&mut Workspace, &'static str, &str, &mut Window, &mut Context<Workspace>)>;

pub struct FormModal {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub submit_label: SharedString,
    pub fields: Vec<Field>,
    pub error: Option<SharedString>,
    pub on_submit: Submit,
    pub on_pick: Option<OnPick>,
    pub width: f32,
    pub _subs: Vec<Subscription>,
}

impl FormModal {
    pub fn new(title: impl Into<SharedString>, submit: impl Into<SharedString>, fields: Vec<Field>, on_submit: Submit) -> Self {
        FormModal {
            title: title.into(),
            subtitle: None,
            submit_label: submit.into(),
            fields,
            error: None,
            on_submit,
            on_pick: None,
            width: 540.,
            _subs: vec![],
        }
    }
    pub fn subtitle(mut self, s: impl Into<SharedString>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    pub fn on_pick(mut self, f: OnPick) -> Self {
        self.on_pick = Some(f);
        self
    }

    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }

    /// Reads and validates every field.
    pub fn values(&self, cx: &App) -> Result<Values, String> {
        values_of(&self.fields, cx)
    }
}

pub type SettingsFields = Vec<Field>;

/// Reads and validates a set of fields.
pub fn values_of(fields: &[Field], cx: &App) -> Result<Values, String> {
    {
        let mut out = HashMap::new();
        for f in fields {
            let v = read(&f.control, cx);
            let label = f.label.trim_end_matches(" *").to_string();
            if f.required && v.trim().is_empty() {
                return Err(format!("{label} is required."));
            }
            if !v.trim().is_empty() {
                match f.kind {
                    Kind::Money if Money::parse(&v).is_none() => return Err(format!("{label}: \"{v}\" is not an amount.")),
                    Kind::Date if parse_date(&v).is_none() => return Err(format!("{label}: \"{v}\" is not a date.")),
                    Kind::Number if v.replace(',', "").trim().parse::<f64>().is_err() => return Err(format!("{label}: \"{v}\" is not a number.")),
                    _ => {}
                }
            }
            out.insert(f.key, v.trim().to_string());
        }
        Ok(Values(out))
    }
}

pub fn read(control: &Control, cx: &App) -> String {
    match control {
        Control::Text(s) => s.read(cx).value().to_string(),
        Control::Area(s) => s.read(cx).value().to_string(),
        Control::Pick(s) => s.read(cx).selected_value().map(|v| v.to_string()).unwrap_or_default(),
    }
}

pub fn set_text(control: &Control, value: &str, window: &mut Window, cx: &mut App) {
    if let Control::Text(s) = control {
        let value = value.to_string();
        s.update(cx, |s, cx| s.set_value(value, window, cx));
    }
}

/// Live interpretation shown under date and money fields.
fn live_hint(f: &Field, cx: &App, currency: &Currency) -> Option<(SharedString, bool)> {
    let v = read(&f.control, cx);
    if v.trim().is_empty() {
        return f.hint.clone().map(|h| (h, false));
    }
    match f.kind {
        Kind::Date => Some(match parse_date(&v) {
            Some(d) => (format!("{} · {}", d.format("%A"), fmt_date(d)).into(), false),
            None => ("Not a date yet".into(), true),
        }),
        Kind::Money => Some(match Money::parse(&v) {
            Some(m) => (currency.fmt(m).into(), false),
            None => ("Not an amount".into(), true),
        }),
        _ => f.hint.clone().map(|h| (h, false)),
    }
}

pub fn render_control(control: &Control) -> AnyElement {
    match control {
        Control::Text(s) => Input::new(s).into_any_element(),
        Control::Area(s) => Textarea::new(s).into_any_element(),
        Control::Pick(s) => Select::new(s).menu_max_h(px(280.)).into_any_element(),
    }
}

pub fn render_field(f: &Field, cx: &App, currency: &Currency) -> Div {
    let p = pal();
    let hint = live_hint(f, cx, currency);
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .flex_1()
        .min_w(px(0.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink2)
                .child(if f.required { format!("{} *", f.label) } else { f.label.to_string() }),
        )
        .child(render_control(&f.control))
        .children(hint.map(|(h, bad)| div().text_size(px(11.5)).text_color(if bad { p.bad } else { p.muted }).child(h)))
}

/// Body of the form: fields laid out in rows, pairing `half` fields.
pub fn render_fields(fields: &[Field], cx: &App, currency: &Currency) -> Div {
    let mut body = div().flex().flex_col().gap(px(14.));
    let mut i = 0;
    while i < fields.len() {
        let f = &fields[i];
        if f.half && fields.get(i + 1).is_some_and(|n| n.half) {
            body = body.child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(render_field(f, cx, currency))
                    .child(render_field(&fields[i + 1], cx, currency)),
            );
            i += 2;
        } else {
            body = body.child(render_field(f, cx, currency));
            i += 1;
        }
    }
    body
}

pub fn small_input(state: &Entity<InputState>) -> Input {
    Input::new(state).small()
}
