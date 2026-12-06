//! Small building blocks shared by every screen.
use super::theme::{pal, tabular};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;

pub type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Good,
    Warn,
    Bad,
    Info,
    Accent,
}

impl Tone {
    pub fn colors(self) -> (Hsla, Hsla) {
        let p = pal();
        match self {
            Tone::Neutral => (p.sunken, p.ink2),
            Tone::Good => (p.good_soft, p.good),
            Tone::Warn => (p.warn_soft, p.warn),
            Tone::Bad => (p.bad_soft, p.bad),
            Tone::Info => (p.info_soft, p.info),
            Tone::Accent => (p.accent_soft, p.accent_ink),
        }
    }
}

/// Weighted flex column helper.
pub trait Grow: Styled + Sized {
    fn grow(mut self, weight: f32) -> Self {
        let s = self.style();
        s.flex_grow = Some(weight);
        s.flex_shrink = Some(1.);
        s.flex_basis = Some(relative(0.).into());
        self
    }
}
impl<T: Styled> Grow for T {}

pub fn icon(name: IconName, size: f32, color: Hsla) -> Div {
    div().flex_shrink_0().text_size(px(size)).text_color(color).child(name)
}

pub fn text(s: impl Into<SharedString>) -> Div {
    div().child(s.into())
}

pub fn muted(s: impl Into<SharedString>) -> Div {
    div().text_color(pal().muted).child(s.into())
}

pub fn small_caps(s: &str) -> Div {
    div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(pal().muted).child(s.to_uppercase())
}

pub fn figure(s: impl Into<SharedString>) -> Div {
    div().font_features(tabular()).whitespace_nowrap().child(s.into())
}

pub fn display(s: impl Into<SharedString>, size: f32) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).text_size(px(size)).line_height(px(size * 1.2)).text_color(pal().ink).child(s.into())
}

pub fn pill(s: impl Into<SharedString>, tone: Tone) -> Div {
    let (bg, fg) = tone.colors();
    div()
        .flex()
        .flex_shrink_0()
        .self_center()
        .items_center()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(s.into())
}

pub fn dot(color: Hsla) -> Div {
    div().size(px(7.)).rounded(px(99.)).bg(color).flex_shrink_0()
}

/// White panel with a hairline border.
pub fn card() -> Div {
    let p = pal();
    div().flex().flex_col().bg(p.surface).border_1().border_color(p.line).rounded(px(10.)).overflow_hidden()
}

pub fn card_header(title: impl Into<SharedString>, sub: Option<SharedString>, actions: impl IntoElement) -> Div {
    let p = pal();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(18.))
        .py(px(13.))
        .border_b_1()
        .border_color(p.line)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .min_w(px(0.))
                .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.ink).child(title.into()))
                .children(sub.map(|s| div().text_size(px(12.)).text_color(p.muted).child(s))),
        )
        .child(div().flex().items_center().gap(px(6.)).child(actions))
}

pub fn page_header(title: impl Into<SharedString>, sub: impl Into<SharedString>, actions: impl IntoElement) -> Div {
    let p = pal();
    div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(16.))
        .mb(px(20.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .min_w(px(0.))
                .child(display(title, 28.))
                .child(div().text_size(px(13.)).text_color(p.muted).child(sub.into())),
        )
        .child(div().flex().items_center().gap(px(8.)).flex_shrink_0().child(actions))
}

/// `Properties / Maple Court / 101` with clickable ancestors.
pub fn breadcrumb(parts: Vec<(SharedString, Option<Click>)>) -> Div {
    let p = pal();
    let n = parts.len();
    let mut row = div().flex().items_center().gap(px(6.)).mb(px(10.)).text_size(px(12.5));
    for (i, (label, click)) in parts.into_iter().enumerate() {
        let last = i + 1 == n;
        let mut el = div().id(ElementId::Name(format!("crumb-{i}").into())).text_color(if last { p.ink2 } else { p.muted }).child(label);
        if let Some(click) = click {
            el = el.cursor_pointer().hover(|s| s.text_color(p.accent)).on_click(click);
        }
        row = row.child(el);
        if !last {
            row = row.child(icon(IconName::ChevronRight, 12., p.faint));
        }
    }
    row
}

/// A figure tile. Clickable tiles drill down to the full list.
pub fn kpi(id: &str, label: &str, value: impl Into<SharedString>, sub: impl Into<SharedString>, value_color: Option<Hsla>, click: Option<Click>) -> Stateful<Div> {
    let p = pal();
    let clickable = click.is_some();
    let mut tile = div()
        .id(SharedString::from(format!("kpi-{id}")))
        .flex()
        .flex_col()
        .gap(px(6.))
        .grow(1.)
        .min_w(px(150.))
        .p(px(16.))
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(small_caps(label))
                .when(clickable, |d| d.child(icon(IconName::ArrowUpRight, 13., p.faint))),
        )
        .child(
            figure(value)
                .text_size(px(25.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(value_color.unwrap_or(p.ink)),
        )
        .child(div().text_size(px(12.)).text_color(p.muted).child(sub.into()));
    if let Some(click) = click {
        tile = tile.cursor_pointer().hover(|s| s.border_color(p.accent)).on_click(click);
    }
    tile
}

#[derive(Clone, Copy)]
pub enum Width {
    Flex(f32),
    Fixed(f32),
}

pub struct Col {
    pub label: SharedString,
    pub width: Width,
    pub right: bool,
}

impl Col {
    pub fn flex(label: &str, w: f32) -> Col {
        Col { label: label.to_string().into(), width: Width::Flex(w), right: false }
    }
    pub fn fixed(label: &str, w: f32) -> Col {
        Col { label: label.to_string().into(), width: Width::Fixed(w), right: false }
    }
    pub fn right(mut self) -> Col {
        self.right = true;
        self
    }
}

pub struct Row {
    pub id: SharedString,
    pub cells: Vec<AnyElement>,
    pub click: Option<Click>,
    pub tint: Option<Hsla>,
}

impl Row {
    pub fn new(id: impl Into<SharedString>, cells: Vec<AnyElement>) -> Row {
        Row { id: id.into(), cells, click: None, tint: None }
    }
    pub fn on_click(mut self, click: Click) -> Row {
        self.click = Some(click);
        self
    }
    pub fn tint(mut self, c: Hsla) -> Row {
        self.tint = Some(c);
        self
    }
}

fn cell(col: &Col, content: AnyElement) -> Div {
    let d = match col.width {
        Width::Flex(w) => div().grow(w).min_w(px(0.)),
        Width::Fixed(w) => div().w(px(w)).flex_shrink_0(),
    };
    let d = d.flex().items_center().px(px(10.));
    if col.right { d.justify_end() } else { d }.child(content)
}

pub fn table(cols: Vec<Col>, rows: Vec<Row>, empty: &str) -> Div {
    let p = pal();
    if rows.is_empty() {
        return div().p(px(28.)).flex().justify_center().text_color(p.muted).text_size(px(13.)).child(empty.to_string());
    }
    let mut t = div().flex().flex_col().w_full();
    let mut head = div().flex().w_full().px(px(8.)).py(px(8.)).bg(p.surface_alt).border_b_1().border_color(p.line);
    for c in &cols {
        head = head.child(cell(c, small_caps(&c.label).into_any_element()));
    }
    t = t.child(head);
    let n = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        let mut row = div()
            .id(ElementId::Name(r.id.clone()))
            .flex()
            .w_full()
            .items_center()
            .min_h(px(42.))
            .px(px(8.))
            .py(px(6.))
            .text_size(px(13.))
            .text_color(p.ink)
            .when(i + 1 < n, |d| d.border_b_1().border_color(p.line))
            .when_some(r.tint, |d, c| d.bg(c));
        for (c, content) in cols.iter().zip(r.cells) {
            row = row.child(cell(c, content));
        }
        if let Some(click) = r.click {
            row = row.cursor_pointer().hover(|s| s.bg(p.hover)).on_click(click);
        }
        t = t.child(row);
    }
    t
}

/// Two-line cell: bold title over a muted detail.
pub fn stack(title: impl Into<SharedString>, detail: impl Into<SharedString>) -> AnyElement {
    let p = pal();
    let detail: SharedString = detail.into();
    div()
        .flex()
        .flex_col()
        .min_w(px(0.))
        .child(div().font_weight(FontWeight::MEDIUM).truncate().child(title.into()))
        .when(!detail.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(p.muted).truncate().child(detail)))
        .into_any_element()
}

pub fn segmented(id: &str, options: Vec<(SharedString, bool, Click)>) -> Div {
    let p = pal();
    let mut bar = div().flex().self_start().items_center().p(px(3.)).gap(px(2.)).bg(p.sunken).rounded(px(8.));
    for (i, (label, active, click)) in options.into_iter().enumerate() {
        bar = bar.child(
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .px(px(12.))
                .py(px(5.))
                .rounded(px(6.))
                .text_size(px(12.5))
                .cursor_pointer()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active { p.ink } else { p.muted })
                .when(active, |d| d.bg(p.surface).shadow_sm())
                .when(!active, |d| d.hover(|s| s.text_color(p.ink)))
                .on_click(click)
                .child(label),
        );
    }
    bar
}

/// `‹  November 2026  ›`
pub fn month_switcher(id: &str, label: String, prev: Click, next: Click) -> Div {
    let p = pal();
    let arrow = |key: &str, name: IconName, click: Click| {
        div()
            .id(SharedString::from(format!("{id}-{key}")))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|s| s.bg(p.sunken))
            .on_click(click)
            .child(icon(name, 14., p.ink2))
    };
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(4.))
        .py(px(2.))
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(px(8.))
        .child(arrow("prev", IconName::ChevronLeft, prev))
        .child(div().min_w(px(130.)).flex().justify_center().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(label))
        .child(arrow("next", IconName::ChevronRight, next))
}

pub fn empty_state(name: IconName, title: &str, detail: &str, actions: impl IntoElement) -> Div {
    let p = pal();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.))
        .py(px(44.))
        .px(px(24.))
        .child(
            div()
                .size(px(44.))
                .rounded(px(12.))
                .bg(p.accent_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(name, 20., p.accent)),
        )
        .child(display(title.to_string(), 19.))
        .child(div().max_w(px(420.)).text_center().text_size(px(13.)).text_color(p.muted).child(detail.to_string()))
        .child(div().mt(px(6.)).flex().gap(px(8.)).child(actions))
}

/// Label/value grid used on files and statements.
pub fn facts(pairs: Vec<(&str, AnyElement)>) -> Div {
    let p = pal();
    let mut d = div().flex().flex_col().gap(px(9.));
    for (k, v) in pairs {
        d = d.child(
            div()
                .flex()
                .items_start()
                .gap(px(12.))
                .text_size(px(13.))
                .child(div().w(px(150.)).flex_shrink_0().text_color(p.muted).child(k.to_string()))
                .child(div().flex_1().min_w(px(0.)).child(v)),
        );
    }
    d
}

/// A summary line: label on the left, figure on the right.
pub fn sum_line(label: impl Into<SharedString>, value: impl Into<SharedString>, strong: bool) -> Div {
    let p = pal();
    div()
        .flex()
        .justify_between()
        .items_center()
        .py(px(5.))
        .text_size(if strong { px(14.) } else { px(13.) })
        .when(strong, |d| d.border_t_1().border_color(p.ink).pt(px(8.)).mt(px(4.)))
        .child(div().text_color(if strong { p.ink } else { p.ink2 }).when(strong, |d| d.font_weight(FontWeight::SEMIBOLD)).child(label.into()))
        .child(figure(value).when(strong, |d| d.font_weight(FontWeight::BOLD)))
}

pub fn callout(tone: Tone, name: IconName, body: impl IntoElement, actions: impl IntoElement) -> Div {
    let (bg, fg) = tone.colors();
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .py(px(12.))
        .rounded(px(10.))
        .bg(bg)
        .border_1()
        .border_color(fg.opacity(0.25))
        .child(icon(name, 16., fg))
        .child(div().flex_1().text_size(px(13.)).text_color(pal().ink).child(body))
        .child(div().flex().gap(px(8.)).child(actions))
}

/// Numbered workflow steps.
pub fn stepper(steps: &[&str], current: usize, done: &[bool], clicks: Vec<Click>) -> Div {
    let p = pal();
    let mut row = div().flex().items_center().gap(px(6.)).mb(px(18.));
    for (i, (label, click)) in steps.iter().zip(clicks).enumerate() {
        let active = i == current;
        let complete = done.get(i).copied().unwrap_or(false);
        let (bg, fg) = if active {
            (p.ink, p.surface)
        } else if complete {
            (p.good_soft, p.good)
        } else {
            (p.sunken, p.muted)
        };
        row = row.child(
            div()
                .id(SharedString::from(format!("step-{i}")))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(8.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.surface).border_1().border_color(p.line))
                .hover(|s| s.bg(p.surface))
                .on_click(click)
                .child(
                    div()
                        .size(px(20.))
                        .rounded(px(99.))
                        .bg(bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(fg)
                        .child(if complete && !active { "✓".to_string() } else { (i + 1).to_string() }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(if active { p.ink } else { p.muted })
                        .when(active, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(label.to_string()),
                ),
        );
        if i + 1 < steps.len() {
            row = row.child(div().w(px(18.)).h(px(1.)).bg(p.line_strong));
        }
    }
    row
}

/// Horizontal progress meter.
pub fn meter(fraction: f32, color: Hsla) -> Div {
    let p = pal();
    div()
        .h(px(6.))
        .w_full()
        .rounded(px(99.))
        .bg(p.sunken)
        .child(div().h_full().rounded(px(99.)).bg(color).w(relative(fraction.clamp(0., 1.))))
}

pub fn kbd(s: &str) -> Div {
    let p = pal();
    div()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.chrome_line)
        .text_size(px(11.))
        .text_color(p.chrome_muted)
        .child(s.to_string())
}

pub fn checkbox(checked: bool) -> Div {
    let p = pal();
    div()
        .size(px(16.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(if checked { p.ink } else { p.line_strong })
        .bg(if checked { p.ink } else { p.surface })
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |d| d.child(icon(IconName::Check, 11., p.surface)))
}
