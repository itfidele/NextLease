//! Development aid (feature `screenshots`): visit every screen and save PNGs.
//!
//! `NEXTLEASE_DATA_DIR=/tmp/ks NEXTLEASE_SCREENSHOT_DIR=/tmp/shots cargo run --features screenshots`
use super::workspace::{Route, Workspace};
use gpui_kit::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Step = (&'static str, Box<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>);

pub fn start(cx: &mut App) {
    let Some(dir) = std::env::var_os("NEXTLEASE_SCREENSHOT_DIR").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let only: Option<String> = std::env::var("NEXTLEASE_TOUR_ONLY").ok();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(1_500)).await;
        let steps: Vec<Step> = vec![
            ("00-welcome", Box::new(|_, _, _| {})),
            ("01-overview", Box::new(|ws, w, cx| ws.load_demo(w, cx))),
            ("02-properties", Box::new(|ws, w, cx| ws.go(Route::Properties, w, cx))),
            ("03-residents", Box::new(|ws, w, cx| ws.go(Route::Residents, w, cx))),
            ("04-ledger", Box::new(|ws, w, cx| ws.go(Route::Ledger, w, cx))),
            ("05-maintenance", Box::new(|ws, w, cx| ws.go(Route::Maintenance, w, cx))),
            ("06-vendors", Box::new(|ws, w, cx| ws.go(Route::Vendors, w, cx))),
            ("07-bills", Box::new(|ws, _, cx| {
                ws.vendors_bills = true;
                cx.notify();
            })),
            ("08-owners", Box::new(|ws, w, cx| ws.go(Route::Owners, w, cx))),
            ("09-owner-statement", Box::new(|ws, w, cx| {
                let id = ws.db.owners[0].id.clone();
                ws.go(Route::Owner(id), w, cx)
            })),
            ("10-banking", Box::new(|ws, w, cx| ws.go(Route::Banking, w, cx))),
            ("11-reconcile", Box::new(|ws, w, cx| {
                let id = ws.db.bank_accounts[0].id.clone();
                ws.go(Route::Reconcile(id), w, cx)
            })),
            ("12-reports", Box::new(|ws, w, cx| ws.go(Route::Reports, w, cx))),
            ("13-settings", Box::new(|ws, w, cx| ws.go(Route::Settings, w, cx))),
            ("14-unit-file", Box::new(|ws, w, cx| {
                let id = ws.db.units[0].id.clone();
                ws.go(Route::Unit(id), w, cx)
            })),
            ("15-unit-inspections", Box::new(|ws, w, cx| {
                let id = ws.db.move_outs[0].lease_id.clone();
                let unit = ws.db.lease(&id).unwrap().unit_id.clone();
                ws.go(Route::Unit(unit), w, cx);
                ws.unit_tab = crate::ui::workspace::UnitTab::Inspections;
            })),
            ("16-resident-file", Box::new(|ws, w, cx| {
                let id = ws.db.tenants[2].id.clone();
                ws.go(Route::Resident(id), w, cx)
            })),
            ("17-move-out-deposit", Box::new(|ws, w, cx| {
                let id = ws.db.move_outs[0].lease_id.clone();
                ws.go(Route::MoveOut(id), w, cx);
                if let Some(m) = &mut ws.move_out {
                    m.step = 3;
                }
            })),
            ("18-move-out-new", Box::new(|ws, w, cx| {
                let id = ws.db.leases[0].id.clone();
                ws.go(Route::MoveOut(id), w, cx)
            })),
            ("19-search", Box::new(|ws, w, cx| {
                ws.go(Route::Overview, w, cx);
                ws.open_palette(w, cx);
                ws.palette_input.update(cx, |s, cx| s.set_value("ma", w, cx));
            })),
            ("20-record-payment", Box::new(|ws, w, cx| {
                ws.palette_open = false;
                ws.record_payment(None, w, cx)
            })),
            ("21-receipt", Box::new(|ws, _, cx| {
                let id = ws.db.payments.iter().rev().find(|p| p.receipt_no.is_some()).unwrap().id.clone();
                ws.modal = Some(crate::ui::workspace::Modal::Receipt(id));
                cx.notify();
            })),
            ("22-inspection-editor", Box::new(|ws, w, cx| {
                ws.modal = None;
                let unit = ws.db.units[4].id.clone();
                ws.open_inspection(unit, None, crate::core::InspectionKind::MoveOut, None, None, w, cx)
            })),
            ("23-import", Box::new(|ws, w, cx| {
                ws.modal = None;
                ws.go(Route::Import, w, cx);
                if let Ok(p) = std::env::var("NEXTLEASE_TOUR_IMPORT") {
                    ws.load_import_file(PathBuf::from(p), cx);
                }
            })),
            ("24-scoped-overview", Box::new(|ws, w, cx| {
                ws.scope = Some(ws.db.properties[0].id.clone());
                ws.go(Route::Overview, w, cx)
            })),
            ("25-flow-payment", Box::new(|ws, w, cx| {
                ws.modal = None;
                ws.scope = None;
                let lid = ws.db.metrics(crate::core::today(), None).delinquent[0].0.clone();
                let before = ws.db.lease_balance(&lid);
                ws.record_payment(Some(lid.clone()), w, cx);
                ws.submit_form(w, cx);
                let ok = matches!(ws.modal, Some(crate::ui::workspace::Modal::Receipt(_)));
                eprintln!("flow: payment receipt_shown={ok} balance {} -> {}", before.plain(), ws.db.lease_balance(&lid).plain());
            })),
            ("26-flow-lease-error", Box::new(|ws, w, cx| {
                ws.modal = None;
                let unit = ws.db.units.iter().find(|u| u.label == "C").unwrap().id.clone();
                ws.new_lease(Some(unit), w, cx);
                ws.submit_form(w, cx);
                let err = match &ws.modal {
                    Some(crate::ui::workspace::Modal::Form(f)) => f.error.clone().map(|e| e.to_string()),
                    _ => None,
                };
                eprintln!("flow: lease without a name -> error {err:?}");
            })),
            ("27-flow-lease", Box::new(|ws, w, cx| {
                if let Some(crate::ui::workspace::Modal::Form(f)) = &ws.modal {
                    let c = f.field("name").unwrap().control.clone();
                    crate::ui::form::set_text(&c, "Test Resident", w, cx);
                }
                let before = ws.db.leases.len();
                ws.submit_form(w, cx);
                eprintln!("flow: lease created {} -> {} leases, route {:?}, modal open {}", before, ws.db.leases.len(), ws.route, ws.modal.is_some());
            })),
        ];
        for (name, step) in steps {
            let skip = only.as_ref().is_some_and(|o| !o.split(',').any(|x| name.starts_with(x)) && !name.starts_with("01"));
            let ok = cx.update(|cx| run(cx, &step));
            if !ok {
                eprintln!("tour: no window for {name}");
                break;
            }
            if skip {
                continue;
            }
            cx.background_executor().timer(Duration::from_millis(700)).await;
            cx.update(|cx| run(cx, &refresh));
            cx.background_executor().timer(Duration::from_millis(400)).await;
            cx.update(|cx| capture(name, &dir, cx));
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn refresh(_: &mut Workspace, w: &mut Window, _: &mut Context<Workspace>) {
    w.refresh();
}

fn workspace(cx: &mut App) -> Option<(AnyWindowHandle, Entity<Workspace>)> {
    let handle = *cx.windows().first()?;
    let root = handle.update(cx, |root, _, _| root).ok()?;
    let ws = root.downcast::<gpui_kit::base::Root>().ok()?.read(cx).view().clone().downcast::<Workspace>().ok()?;
    Some((handle, ws))
}

fn run(cx: &mut App, f: &dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> bool {
    let Some((handle, ws)) = workspace(cx) else { return false };
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| f(ws, window, cx))).is_ok()
}

fn capture(name: &str, dir: &Path, cx: &mut App) {
    let Some((handle, _)) = workspace(cx) else { return };
    match handle.update(cx, |_, window, _| window.render_to_image()) {
        Ok(Ok(image)) => {
            if let Err(e) = save_png(&dir.join(format!("{name}.png")), &image) {
                eprintln!("tour: cannot save {name}: {e}");
            }
        }
        Ok(Err(e)) => eprintln!("tour: cannot render {name}: {e}"),
        Err(e) => eprintln!("tour: no window for {name}: {e}"),
    }
}

fn save_png(path: &Path, image: &image::RgbaImage) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(image.as_raw()).map_err(|e| e.to_string())
}
