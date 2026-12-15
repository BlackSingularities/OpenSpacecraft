//! Dział „Misje” w lewym panelu: wyszukiwanie, filtry i lista – osobno misje z trasą 3D i archiwum
//! statków. Plus okno zestawień (oś czasu, statystyki, porównanie) dla misji z tych samych filtrów.

use eframe::egui::{self, Color32, RichText};

use super::things::{self, Thing};
use super::{theme, toggle_chip, CATALOG_W, DETAILS_W, TIMELINE_H, TOP_BAR_H};
use crate::app::{App, Selection};
use crate::astro::time;
use crate::i18n::tr;
use crate::missions::{self, Kind, Status};

const ROW_H: f32 = 50.0;

#[derive(Clone, Copy)]
enum Entry {
    Mission(usize),
    Craft(usize),
}

impl Entry {
    fn pack(self) -> usize {
        match self {
            Entry::Mission(i) => i << 1,
            Entry::Craft(i) => (i << 1) | 1,
        }
    }
    fn unpack(p: usize) -> Entry {
        if p & 1 == 0 { Entry::Mission(p >> 1) } else { Entry::Craft(p >> 1) }
    }
}

fn status_code(s: Status) -> u8 {
    match s {
        Status::Active => 0,
        Status::Completed => 1,
        Status::Failed => 2,
    }
}

fn decade(jd: f64) -> i32 {
    time::year(jd).div_euclid(10) * 10
}

/// Kraje misji z bazy, od najczęstszego.
fn countries() -> Vec<(String, usize)> {
    let mut v: Vec<(String, usize)> = Vec::new();
    for m in &missions::db().missions {
        match v.iter_mut().find(|x| x.0 == m.country) {
            Some(x) => x.1 += 1,
            None => v.push((m.country.clone(), 1)),
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

/// Lista po filtrach: `scope` 0 – misje z trasą 3D, 1 – archiwum.
fn build_list(app: &App, scope: u8) -> Vec<Entry> {
    let f = &app.prefs.mf;
    let db = missions::db();
    let s = app.search.trim().to_lowercase();
    let terms: Vec<&str> = s.split_whitespace().collect();
    let hit = |hay: &[&str]| terms.iter().all(|t| hay.iter().any(|h| h.to_lowercase().contains(t)));
    let mut v: Vec<(f64, String, Entry)> = Vec::new();
    for (i, m) in db.missions.iter().enumerate().filter(|_| scope == 0) {
        if (!app.prefs.kinds.is_empty() && !app.prefs.kinds.contains(&m.kind))
            || (f.crew == 1 && !m.crewed())
            || (f.crew == 2 && m.crewed())
            || (!f.status.is_empty() && !f.status.contains(&status_code(m.status)))
            || (!f.countries.is_empty() && !f.countries.contains(&m.country))
            || (!f.decades.is_empty() && !f.decades.contains(&decade(m.launch_jd)))
        {
            continue;
        }
        let crew = m.crew.join(" ");
        let country = m.country_name();
        let veh = m.vehicle().map(|v| v.name.as_str()).unwrap_or("");
        if !hit(&[m.name.as_str(), m.agency.as_str(), country.as_str(), &m.launch[..4], crew.as_str(), veh, m.summary()]) {
            continue;
        }
        v.push((m.launch_jd, m.name.to_lowercase(), Entry::Mission(i)));
    }
    // archiwum nie zna rodzaju ani stanu misji – te filtry go nie dotyczą
    if scope == 1 {
        let arch = crate::catalog::get();
        for (i, c) in arch.crafts.iter().enumerate() {
            if c.parent.is_some() || arch.mission_of_cospar(&c.id).is_some() {
                continue;
            }
            let crewed = c.types.iter().any(|t| t == "human spaceflight" || t.contains("crewed"));
            if (f.crew == 1 && !crewed) || (f.crew == 2 && crewed) {
                continue;
            }
            if !f.countries.is_empty() && !c.cc.iter().any(|x| f.countries.contains(x)) {
                continue;
            }
            if !f.decades.is_empty() && !c.jd.is_some_and(|jd| f.decades.contains(&decade(jd))) {
                continue;
            }
            if terms.iter().all(|t| c.search.contains(t) || c.t0.as_deref().is_some_and(|d| d.starts_with(t))) {
                v.push((c.jd.unwrap_or(f64::MAX), arch.craft_name(c).to_lowercase(), Entry::Craft(i)));
            }
        }
    }
    match f.sort {
        1 => v.sort_by(|a, b| b.0.total_cmp(&a.0)),
        2 => v.sort_by(|a, b| a.1.cmp(&b.1)),
        _ => v.sort_by(|a, b| a.0.total_cmp(&b.0)),
    }
    v.into_iter().map(|x| x.2).collect()
}

/// Ile filtrów jest włączonych.
fn active_filters(app: &App) -> usize {
    let f = &app.prefs.mf;
    let common = (f.crew != 0) as usize + f.countries.len() + f.decades.len();
    if app.prefs.scope == 0 { common + app.prefs.kinds.len() + f.status.len() } else { common }
}

/// Dział „Misje” w lewym panelu.
pub fn panel(app: &mut App, ui: &mut egui::Ui) {
    let w = CATALOG_W - 28.0;
    let key = format!("{:?}|{}|{:?}", app.prefs.mf, app.search.to_lowercase(), app.prefs.kinds);
    if app.archive_list.as_ref().is_none_or(|(k, _)| *k != key) {
        let v = build_list(app, 0).into_iter().chain(build_list(app, 1));
        app.archive_list = Some((key, v.map(|e| e.pack()).collect()));
    }
    let all: Vec<Entry> = app.archive_list.as_ref().map(|x| x.1.iter().map(|&p| Entry::unpack(p)).collect()).unwrap_or_default();
    let n3d = all.iter().filter(|e| matches!(e, Entry::Mission(_))).count();
    ui.scope(|ui| {
        ui.set_max_width(w);
        super::catalog::search_box(ui, &mut app.search, "Nazwa, agencja, kraj, rok, rakieta, załoga…");
        ui.add_space(2.0);
        let items = [tf!("Z trasą 3D ({})", n3d), tf!("Archiwum ({})", super::group((all.len() - n3d) as i64))];
        things::segments(ui, &mut app.prefs.scope, &items);
        theme::para(ui, if app.prefs.scope == 0 { "Te loty odtworzysz na mapie od startu do końca." } else { "Karty statków z danymi i opisem, bez trasy 3D." });
        ui.allocate_ui_with_layout(egui::vec2(w, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let n = active_filters(app);
            let label = if n > 0 { tf!("Filtry ({})", n) } else { tr("Filtry").to_string() };
            if ui.add(egui::Button::new(format!("{}  {label}", theme::icon::FUNNEL)).selected(app.filters_open)).clicked() {
                app.filters_open = !app.filters_open;
            }
            if app.prefs.scope == 0 && ui.add(egui::Button::new(theme::ic(theme::icon::CHART_BAR_HORIZONTAL, "Zestawienia")).selected(app.missions_open)).on_hover_text(tr("Oś czasu, statystyki i porównanie misji z tej listy")).clicked() {
                app.missions_open = !app.missions_open;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let names = [tr("najstarsze"), tr("najnowsze"), tr("wg nazwy")];
                egui::ComboBox::from_id_salt("kolejnosc-misji").width(96.0).selected_text(names[app.prefs.mf.sort.min(2) as usize]).show_ui(ui, |ui| {
                    for (k, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut app.prefs.mf.sort, k as u8, *n);
                    }
                });
            });
        });
    });
    if app.filters_open {
        let h = (ui.available_height() * 0.55).max(160.0);
        egui::ScrollArea::vertical().id_salt("filtry-misji").auto_shrink([false, true]).max_height(h).show(ui, |ui| {
            ui.set_max_width(w);
            filters(app, ui);
        });
        ui.separator();
    }
    let list: Vec<Entry> = if app.prefs.scope == 0 { all[..n3d].to_vec() } else { all[n3d..].to_vec() };
    rows(app, ui, &list, w);
}

/// Okno zestawień: oś czasu, statystyki albo porównanie misji z bieżących filtrów.
pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.missions_open {
        return;
    }
    let screen = ctx.content_rect();
    let left = if app.prefs.catalog_open { CATALOG_W } else { 0.0 };
    // gdy obok szczegółów brakuje miejsca, okno kładzie się na nich
    let right = if super::details::open(app) && screen.width() - left - DETAILS_W > 640.0 { DETAILS_W } else { 0.0 };
    let x0 = screen.left() + left + 12.0;
    let x1 = screen.right() - 12.0 - right;
    let w = (x1 - x0).clamp(560.0, 1180.0);
    let h = (screen.height() - TOP_BAR_H - TIMELINE_H - 22.0).max(320.0);
    let rect = egui::Rect::from_min_size(egui::pos2(x0 + ((x1 - x0) - w).max(0.0) / 2.0, screen.top() + TOP_BAR_H + 10.0), egui::vec2(w, h));
    app.glass.push((rect, 1.0));
    egui::Area::new(egui::Id::new("okno-misje")).fixed_pos(rect.min).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::new()
            .fill(theme::POPUP_FILL.to_opaque())
            .corner_radius(16)
            .stroke(egui::Stroke::new(1.0_f32, theme::glass_edge()))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(w - 32.0);
                ui.set_height(h - 32.0);
                let ms: Vec<usize> = build_list(app, 0).into_iter().filter_map(|e| if let Entry::Mission(i) = e { Some(i) } else { None }).collect();
                if things::panel_header(ui, Thing::Mission, "Zestawienia misji", &tf!("Liczba misji: {}. Wybierasz je filtrami w dziale Misje.", ms.len())) {
                    app.missions_open = false;
                }
                let mut view = app.prefs.mf.view.clamp(1, 3) - 1;
                things::segments(ui, &mut view, &[tr("Oś czasu").to_string(), tr("Statystyki").to_string(), tr("Porównanie").to_string()]);
                app.prefs.mf.view = view + 1;
                ui.add_space(4.0);
                if ms.is_empty() && view != 2 {
                    ui.label(RichText::new(tr("Żadna misja nie pasuje do filtrów.")).color(theme::paper_3()));
                    return;
                }
                match view {
                    0 => super::mission_views::timeline(app, ui, &ms, h - 150.0),
                    1 => super::mission_views::stats(ui, &ms, h - 150.0),
                    _ => super::mission_views::compare(app, ui, &ms, h - 150.0),
                }
            });
    });
}

fn filters(app: &mut App, ui: &mut egui::Ui) {
    let chips = |ui: &mut egui::Ui, body: &mut dyn FnMut(&mut egui::Ui)| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            body(ui);
        });
    };
    let db = missions::db();
    // załoga
    super::section(ui, "Załoga");
    let crewed = db.missions.iter().filter(|m| m.crewed()).count();
    chips(ui, &mut |ui| {
        for (code, label, n) in [(0u8, tr("wszystkie"), 0), (1, tr("załogowe"), crewed), (2, tr("bezzałogowe"), db.missions.len() - crewed)] {
            let text = if n > 0 && app.prefs.scope == 0 { format!("{label}  {n}") } else { label.to_string() };
            if toggle_chip(ui, &text, None, app.prefs.mf.crew == code, theme::BRASS).clicked() {
                app.prefs.mf.crew = code;
            }
        }
    });
    // cel i stan zna tylko baza misji 3D
    if app.prefs.scope == 0 {
        super::section(ui, "Cel lotu");
        chips(ui, &mut |ui| {
            // „załogowe” są już wyżej, w filtrze załogi
            for k in Kind::ALL.into_iter().filter(|k| *k != Kind::Crewed) {
                let on = app.prefs.kinds.contains(&k);
                if toggle_chip(ui, k.label(), Some(k.icon()), on, theme::BRASS).clicked() {
                    if on {
                        app.prefs.kinds.retain(|x| *x != k);
                    } else {
                        app.prefs.kinds.push(k);
                    }
                }
            }
        });
        // stan
        super::section(ui, "Stan");
        chips(ui, &mut |ui| {
            for st in [Status::Active, Status::Completed, Status::Failed] {
                let code = status_code(st);
                let on = app.prefs.mf.status.contains(&code);
                if toggle_chip(ui, st.label(), None, on, theme::BRASS).clicked() {
                    if on {
                        app.prefs.mf.status.retain(|x| *x != code);
                    } else {
                        app.prefs.mf.status.push(code);
                    }
                }
            }
        });
    }
    // kraj
    super::section(ui, "Kraj");
    chips(ui, &mut |ui| {
        for (c, n) in countries() {
            let on = app.prefs.mf.countries.contains(&c);
            let name = missions::country_name(&c);
            let text = if app.prefs.scope == 0 { format!("{name}  {n}") } else { name.to_string() };
            if toggle_chip(ui, &text, None, on, theme::BRASS).clicked() {
                if on {
                    app.prefs.mf.countries.retain(|x| *x != c);
                } else {
                    app.prefs.mf.countries.push(c);
                }
            }
        }
    });
    // dekada
    super::section(ui, "Dekada startu");
    chips(ui, &mut |ui| {
        let last = decade(time::now());
        let mut d = 1950;
        while d <= last {
            let on = app.prefs.mf.decades.contains(&d);
            if toggle_chip(ui, &tf!("{}–{}", d, d + 9), None, on, theme::BRASS).clicked() {
                if on {
                    app.prefs.mf.decades.retain(|x| *x != d);
                } else {
                    app.prefs.mf.decades.push(d);
                }
            }
            d += 10;
        }
    });
    ui.add_space(8.0);
    let any = active_filters(app) > 0;
    if ui.add_enabled(any, egui::Button::new(theme::ic(theme::icon::FUNNEL_X, "Wyczyść filtry"))).clicked() {
        let f = &mut app.prefs.mf;
        f.crew = 0;
        f.status.clear();
        f.countries.clear();
        f.decades.clear();
        app.prefs.kinds.clear();
    }
}

fn rows(app: &mut App, ui: &mut egui::Ui, list: &[Entry], width: f32) {
    let scroll = std::mem::take(&mut app.scroll_to_selected);
    let sel_row = list.iter().position(|e| match (e, app.selection) {
        (Entry::Mission(i), Selection::Mission(j)) => *i == j,
        (Entry::Craft(i), Selection::Craft(j)) => *i == j,
        _ => false,
    });
    let mut area = egui::ScrollArea::vertical().id_salt("lista-misji").auto_shrink([false, false]);
    if let (true, Some(r)) = (scroll, sel_row) {
        area = area.vertical_scroll_offset((r as f32 * (ROW_H + ui.spacing().item_spacing.y) - 160.0).max(0.0));
    }
    if list.is_empty() {
        ui.add_space(20.0);
        ui.label(RichText::new(tr("Żadna misja nie pasuje do filtrów.")).color(theme::paper_3()));
        return;
    }
    area.show_rows(ui, ROW_H, list.len(), |ui, range| {
        ui.set_max_width(width);
        for r in range {
            match list[r] {
                Entry::Mission(i) => mission_row(app, ui, i),
                Entry::Craft(i) => {
                    let c = &crate::catalog::get().crafts[i];
                    let sel = app.selection == Selection::Craft(i) || matches!(app.selection, Selection::Sat(n) if Some(n) == c.norad);
                    let resp = ui.allocate_ui(egui::vec2(width, ROW_H), |ui| super::archive::craft_row(ui, c, sel)).inner;
                    if resp.clicked() {
                        app.open_craft(i);
                    }
                }
            }
        }
    });
}

fn mission_row(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let m = &missions::db().missions[i];
    let sel = app.selection == Selection::Mission(i);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    theme::focus_ring(ui, &resp, rect, 10.0);
    let p = ui.painter();
    p.rect_filled(rect, 10.0, if sel { theme::BRASS_DIM } else if resp.hovered() { Color32::from_white_alpha(16) } else { Color32::TRANSPARENT });
    // naszywka misji zamiast ikony rodzaju; w czasie przewijania nie zaczynamy nowych pobrań
    let c = rect.left_center() + egui::vec2(20.0, 0.0);
    let still = ui.input(|i| i.smooth_scroll_delta.y.abs() < 1.0);
    let patch = crate::catalog::get().patch_of_mission(&m.id).map(|x| x.thumb(120)).and_then(|url| {
        match if still { crate::photos::get(ui.ctx(), &url) } else { crate::photos::peek(&url)? } {
            crate::photos::Photo::Ready(t) => Some(t),
            _ => None,
        }
    });
    match patch {
        Some(t) => {
            let size = t.size_vec2() * (36.0 / t.size_vec2().max_elem().max(1.0));
            p.image(t.id(), egui::Rect::from_center_size(c, size), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            let kc = Thing::Mission.color();
            p.circle_filled(c, 15.0, kc.gamma_multiply(0.18));
            p.text(c, egui::Align2::CENTER_CENTER, m.kind.icon(), egui::FontId::proportional(16.0), kc);
        }
    }
    // stan tylko wtedy, gdy mówi coś ważnego: misja trwa albo się nie udała
    let status = match m.status {
        Status::Active => Some(theme::OK),
        Status::Failed => Some(theme::SIGNAL),
        Status::Completed => None,
    };
    let mut right = rect.right() - 10.0;
    if let Some(c) = status {
        let r = p.text(egui::pos2(right, rect.top() + 9.0), egui::Align2::RIGHT_TOP, m.status.label(), egui::FontId::proportional(11.5), c);
        right = r.left() - 8.0;
    }
    ui.painter_at(rect.with_max_x(right)).text(rect.left_top() + egui::vec2(44.0, 7.0), egui::Align2::LEFT_TOP, &m.name, egui::FontId::proportional(15.0), theme::PAPER);
    let sub = format!("{}, {}, {}", m.kind.single(), &m.launch[..4], tr(&m.agency));
    ui.painter_at(rect.shrink2(egui::vec2(8.0, 0.0))).text(rect.left_bottom() + egui::vec2(44.0, -7.0), egui::Align2::LEFT_BOTTOM, sub, egui::FontId::proportional(12.0), theme::paper_3());
    if resp.on_hover_text(tr("Pokaż misję. Odtworzysz ją przyciskiem w szczegółach po prawej.")).clicked() {
        app.select_mission(i, false);
    }
}
