//! Archiwum: katalog statków kosmicznych i startów (Wikidata, NASA NSSDCA, Launch Library 2)
//! – zakładka w lewym panelu i karty szczegółów w prawym. Zdjęcia dociągane z sieci.

use eframe::egui::{self, Color32, RichText};

use super::card::{self, Facts};
use super::{fmt_mass, section, theme};
use crate::app::{App, Selection};
use crate::astro::time;
use crate::catalog::{self, Craft, Text};
use crate::i18n::tr;
use crate::missions;

const ROW_H: f32 = 46.0;

/* ── wiersz listy misji ──────────────────────────────────────────────── */

pub fn craft_row(ui: &mut egui::Ui, c: &Craft, sel: bool) -> egui::Response {
    let cat = catalog::get();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    theme::focus_ring(ui, &resp, rect, 10.0);
    let p = ui.painter();
    let bg = if sel { theme::BRASS_DIM } else if resp.hovered() { Color32::from_white_alpha(16) } else { Color32::TRANSPARENT };
    p.rect_filled(rect, 10.0, bg);
    // archiwum: neutralne kółko (misje z trasą 3D mają kolor rodzaju)
    let gc = if c.has_desc() { theme::paper_2() } else { theme::paper_3() };
    p.circle_filled(rect.left_center() + egui::vec2(18.0, 0.0), 14.0, Color32::from_white_alpha(10));
    let glyph = if c.has_desc() { theme::icon::BOOK_OPEN_TEXT } else { theme::icon::CUBE };
    p.text(rect.left_center() + egui::vec2(18.0, 0.0), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(14.0), gc);
    let clip = egui::Rect::from_min_max(rect.min + egui::vec2(40.0, 0.0), rect.max - egui::vec2(8.0, 0.0));
    let pc = ui.painter_at(clip);
    pc.text(rect.left_top() + egui::vec2(40.0, 6.0), egui::Align2::LEFT_TOP, cat.craft_name(c), egui::FontId::proportional(14.0), theme::paper_2());
    let mut sub = format!("{} · {}", c.t0.as_deref().map(|t| &t[..t.len().min(10)]).unwrap_or("—"), c.id);
    let country = c.country();
    if !country.is_empty() {
        sub += &format!(" · {country}");
    }
    if c.parts > 0 {
        sub += &tf!(" · +{} części", c.parts);
    }
    pc.text(rect.left_bottom() + egui::vec2(40.0, -7.0), egui::Align2::LEFT_BOTTOM, sub, egui::FontId::proportional(11.5), theme::paper_3());
    resp
}

/* ── wspólne ──────────────────────────────────────────────────────────── */

/// Opis z oznaczeniem języka oryginału i podziałem na akapity (śródtytuły „## ”).
fn long_text(ui: &mut egui::Ui, t: &Text) {
    if !t.translated {
        ui.label(RichText::new(format!("{} {}", theme::icon::TRANSLATE, tr("Opis w oryginale (angielski) – tłumaczenie w przygotowaniu."))).small().color(theme::WARN));
    }
    for para in t.text.split("\n\n") {
        if let Some(h) = para.strip_prefix("## ") {
            ui.add_space(4.0);
            ui.label(RichText::new(h).strong().color(theme::BRASS));
        } else {
            ui.add(egui::Label::new(RichText::new(para).color(theme::paper_2())).wrap());
        }
    }
}

fn sources(ui: &mut egui::Ui, links: &[(&str, String)]) {
    card::heading(ui, "Źródła");
    ui.horizontal_wrapped(|ui| {
        for (label, url) in links {
            ui.hyperlink_to(format!("{} {}", theme::icon::ARROW_SQUARE_OUT, label), url);
        }
    });
}

/// Źródła danych programu z licencjami: (nazwa, adres, co daje, licencja, adres licencji).
const DATA_SOURCES: &[(&str, &str, &str, &str, &str)] = &[
    ("NASA/JPL Horizons", "https://ssd.jpl.nasa.gov/horizons/", "trajektorie sond", "domena publiczna", "https://www.nasa.gov/nasa-brand-center/images-and-media/"),
    ("JPL Small-Body Database", "https://ssd.jpl.nasa.gov/tools/sbdb_lookup.html", "planetoidy i komety", "domena publiczna", "https://www.nasa.gov/nasa-brand-center/images-and-media/"),
    ("VSOP87 · ELP-2000/82", "https://cdsarc.cds.unistra.fr/viz-bin/cat/VI/81", "ruch planet i Księżyca (Bretagnon, Francou; Meeus)", "dane naukowe", ""),
    ("Orbiter (Martin Schweiger)", "https://github.com/orbitersim/orbiter", "parametry ciał, obrót, tekstury", "MIT", "https://github.com/orbitersim/orbiter/blob/main/LICENSE"),
    ("Yale Bright Star Catalogue", "http://tdc-www.harvard.edu/catalogs/bsc5.html", "gwiazdy", "dane naukowe", ""),
    ("CelesTrak", "https://celestrak.org/", "SATCAT, elementy orbit GP (SGP4)", "publiczne", "https://celestrak.org/webmaster.php"),
    ("GCAT (Jonathan McDowell)", "https://planet4589.org/space/gcat/", "orbity robocze misji, chwile rozdzielenia, wymiary rakiet", "CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/"),
    ("Wikidata", "https://www.wikidata.org/", "archiwum: nazwy, daty, operatorzy, masa, zdjęcia", "CC0 1.0", "https://creativecommons.org/publicdomain/zero/1.0/"),
    ("NASA NSSDCA Master Catalog", "https://nssdc.gsfc.nasa.gov/nmc/", "archiwum: pełne opisy statków", "domena publiczna", "https://www.nasa.gov/nasa-brand-center/images-and-media/"),
    ("Launch Library 2 (The Space Devs)", "https://thespacedevs.com/llapi", "historia startów, załogi, dokowania i lądowania, opisy i zdjęcia startów; nadchodzące starty pobierane na bieżąco", "z podaniem źródła", "https://thespacedevs.com/"),
    ("Wikimedia Commons", "https://commons.wikimedia.org/", "zdjęcia statków i naszywki misji (autor i licencja przy każdym)", "licencje wolne (różne)", "https://commons.wikimedia.org/wiki/Commons:Licensing"),
    ("Wikipedia", "https://www.wikipedia.org/", "krótkie opisy części misji (z odnośnikiem do artykułu)", "CC BY-SA 4.0", "https://creativecommons.org/licenses/by-sa/4.0/"),
    ("NASA 3D Resources", "https://github.com/nasa/NASA-3D-Resources", "modele 3D statków (pobierane przy zbliżeniu)", "zasady NASA dla mediów", "https://www.nasa.gov/nasa-brand-center/images-and-media/"),
];

/// Lista źródeł danych z licencjami (Ustawienia, Archiwum).
pub fn sources_and_licenses(ui: &mut egui::Ui) {
    for (name, url, what, lic, lic_url) in DATA_SOURCES {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.hyperlink_to(RichText::new(*name).small().strong(), *url);
            ui.label(RichText::new(format!("– {} ·", tr(what))).small().color(theme::paper_3()));
            if lic_url.is_empty() {
                ui.label(RichText::new(tr(lic)).small().color(theme::paper_2()));
            } else {
                ui.hyperlink_to(RichText::new(tr(lic)).small(), *lic_url);
            }
        });
    }
    theme::para(ui, "Tłumaczenia opisów na polski: OpenSpacecraft. Zdjęcia z sieci są podpisane autorem i licencją; bez znanej licencji nie są pokazywane.");
}

fn terms(list: &[String]) -> String {
    let cat = catalog::get();
    list.iter().map(|t| cat.term(t)).collect::<Vec<_>>().join(", ")
}

/// Zdjęcie w całości, naszywka i odnośniki do źródeł – koniec widoku „O misji”.
pub fn mission_sources(ui: &mut egui::Ui, mission_id: &str) {
    let cat = catalog::get();
    let m = missions::index_of(mission_id).map(|i| &missions::db().missions[i]);
    let Some(c) = cat.craft_of_mission(mission_id).map(|i| &cat.crafts[i]) else { return };
    if let Some(url) = c.photo_url().filter(|u| !crate::photos::failed(u)) {
        let mut credit = c.photo_credit();
        if let Some(m) = m {
            credit.caption = m.photo_caption();
            if let Some(a) = &m.photo_author {
                credit.author = Some(a.clone());
            }
        }
        card::heading(ui, "Zdjęcie");
        crate::photos::show(ui, &url, Some(&credit));
    }
    patch_credit(ui, c);
    sources(ui, &c.sources());
}

fn patch_credit(ui: &mut egui::Ui, c: &Craft) {
    if let Some(p) = catalog::get().patch(c) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(tr("Naszywka:")).small().color(theme::paper_3()));
            ui.hyperlink_to(RichText::new(p.line()).small(), p.page());
        });
    }
}

/// Obiekty ze startu i pełny opis z NSSDCA – koniec widoku „Statek”.
pub fn mission_extra(app: &mut App, ui: &mut egui::Ui, mission_id: &str) {
    let cat = catalog::get();
    let Some(i) = cat.craft_of_mission(mission_id) else { return };
    let c = &cat.crafts[i];
    launch_objects(app, ui, &c.id);
    if let Some(d) = cat.craft_desc(c) {
        card::heading(ui, "Pełny opis (NASA NSSDCA)");
        long_text(ui, &d);
    }
}

/// Wszystkie obiekty z jednego startu wg SATCAT (CelesTrak): ładunki, człony rakiety, odłamki –
/// z informacją, czy krążą w chwili symulacji i kiedy spłonęły. Klik pokazuje obiekt na orbicie.
pub fn launch_objects(app: &mut App, ui: &mut egui::Ui, desig: &str) {
    let desig = desig.get(..8).unwrap_or(desig);
    let cat = app.sats.current();
    let mut objs: Vec<&crate::sats::SatObj> = cat.objs.iter().filter(|o| o.intl.starts_with(desig)).collect();
    if objs.is_empty() {
        if app.sats.busy() {
            card::heading(ui, "Obiekty z tego startu");
            ui.label(RichText::new(tr("Pobieranie katalogu CelesTrak…")).small().color(theme::paper_3()));
        }
        return;
    }
    objs.sort_by(|a, b| a.intl.cmp(&b.intl));
    let jd = app.clock.jd;
    let now = time::now();
    let count = |k: crate::sats::ObjType| objs.iter().filter(|o| o.kind == k).count();
    let in_orbit_now = objs.iter().filter(|o| o.decay_jd.is_none()).count();
    card::heading(ui, &tf!("Wszystko z tego startu: {}", objs.len()));
    ui.add(egui::Label::new(
        RichText::new(tf!(
            "{} ładunków · {} członów rakiety · {} odłamków · {} wciąż na orbicie",
            count(crate::sats::ObjType::Payload),
            count(crate::sats::ObjType::RocketBody),
            count(crate::sats::ObjType::Debris),
            in_orbit_now
        ))
        .small()
        .color(theme::paper_2()),
    ).wrap());
    let shown = if objs.len() > 60 { 60 } else { objs.len() };
    let mut pick: Option<(u32, f64)> = None;
    for o in &objs[..shown] {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::click());
        let sel = app.selection == Selection::Sat(o.norad);
        let p = ui.painter();
        p.rect_filled(rect, 8.0, if sel { theme::BRASS_DIM } else if resp.hovered() { Color32::from_white_alpha(16) } else { Color32::TRANSPARENT });
        let col = o.kind.color(o.active);
        let kc = Color32::from_rgb((col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8);
        let alive = o.alive_at(jd);
        let dot = rect.left_center() + egui::vec2(12.0, 0.0);
        if alive {
            p.circle_filled(dot, 4.5, kc);
        } else {
            p.circle_stroke(dot, 4.5, egui::Stroke::new(1.2_f32, kc));
        }
        let clip = rect.shrink2(egui::vec2(4.0, 0.0));
        let pc = ui.painter_at(clip);
        pc.text(rect.left_top() + egui::vec2(26.0, 3.0), egui::Align2::LEFT_TOP, &o.name, egui::FontId::proportional(13.0), if alive { theme::PAPER } else { theme::paper_2() });
        let status = match o.decay_jd {
            Some(d) if d <= now => tf!("spłonął {}", time::fmt_date(d)),
            _ => tr("na orbicie").to_string(),
        };
        pc.text(rect.left_bottom() + egui::vec2(26.0, -3.0), egui::Align2::LEFT_BOTTOM, format!("{} · {} · NORAD {} · {}", o.intl, o.kind.label(), o.norad, status), egui::FontId::proportional(11.0), theme::paper_3());
        if resp.on_hover_text(tr("Pokaż obiekt na orbicie")).clicked() {
            pick = Some((o.norad, if alive { jd } else if o.decay_jd.is_none_or(|d| d > now) { now } else { o.launch_jd + 0.05 }));
        }
    }
    if objs.len() > shown {
        if ui.link(tf!("…i {} kolejnych – pokaż wszystkie w dziale Satelity", objs.len() - shown)).clicked() {
            app.sat_search = desig.to_string();
            app.prefs.tab = crate::app::Tab::Satellites;
            app.prefs.catalog_open = true;
        }
    }
    if let Some((n, t)) = pick {
        app.clock.jd = t;
        app.select_part(n);
    }
}

/// Górna część karty satelity: do czego należy (misja, start), zdjęcie i krótki opis z archiwum.
pub fn sat_extra(app: &mut App, ui: &mut egui::Ui, norad: u32) {
    let cat = catalog::get();
    if let Some(mi) = app.mission_of_norad(norad) {
        let m = &missions::db().missions[mi];
        if ui.add(theme::primary(&theme::ic(theme::icon::ARROW_BEND_UP_LEFT, &tf!("Część misji {}", m.name)))).clicked() {
            app.select_mission(mi, false);
            app.scroll_to_selected = true;
        }
    } else if let Some(i) = cat.craft_by_norad(norad) {
        if let Some(main) = cat.crafts[i].parent {
            let mc = &cat.crafts[main];
            if ui.button(theme::ic(theme::icon::ARROW_BEND_UP_LEFT, &tf!("Część startu {}", cat.craft_name(mc)))).clicked() {
                app.open_craft(main);
            }
        }
    }
    let Some(i) = cat.craft_by_norad(norad) else { return };
    let c = &cat.crafts[i];
    if let Some(s) = cat.craft_short(c) {
        theme::para(ui, s.text);
    }
}

/// Dolna część karty satelity: pełne dane archiwum.
pub fn sat_archive(app: &mut App, ui: &mut egui::Ui, norad: u32) {
    let cat = catalog::get();
    match cat.craft_by_norad(norad) {
        Some(i) => craft_body(app, ui, i, false),
        None => {
            let intl = app.sats.current().find(norad).map(|o| o.intl.clone()).unwrap_or_default();
            if intl.len() >= 8 {
                launch_objects(app, ui, &intl);
            }
        }
    }
}

/* ── karta statku ─────────────────────────────────────────────────────── */

pub fn craft(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let cat = catalog::get();
    let Some(c) = cat.crafts.get(i) else { return };
    if c.m.is_none() {
        theme::para(ui, "Karta z archiwum: dane i opis. Ten statek nie ma trasy 3D.");
    }
    if let Some(s) = cat.craft_short(c) {
        theme::para(ui, s.text);
    }

    craft_body(app, ui, i, true);
}

/// Fakty, start, obiekty ze startu, opis i źródła statku z archiwum.
fn craft_body(app: &mut App, ui: &mut egui::Ui, i: usize, ids: bool) {
    let cat = catalog::get();
    let Some(c) = cat.crafts.get(i) else { return };
    card::heading(ui, if ids { "Najważniejsze dane" } else { "Z archiwum" });
    let mut f = Facts::new();
    if ids {
        f.add("COSPAR", &c.id);
        f.add("Katalog NORAD", c.norad.map(|n| n.to_string()).unwrap_or_default());
        f.add("Start", c.jd.map(time::fmt_datetime).unwrap_or_default());
    }
    f.add("Koniec", c.end_jd.map(time::fmt_datetime).unwrap_or_default());
    f.add("Kraj", c.country());
    f.add("Operator", c.op.join(", "));
    f.add("Producent", c.maker.join(", "));
    f.add("Rakieta nośna", c.veh.clone().unwrap_or_default());
    f.add("Miejsce startu", c.site.clone().unwrap_or_default());
    f.add("Masa statku", c.mass.map(fmt_mass).unwrap_or_default());
    f.add("Moc", c.power.clone().unwrap_or_default());
    f.add("Dziedziny", terms(&c.disc));
    f.add("Inne nazwy", c.alt.join(", "));
    f.show(ui);
    if let Some(li) = c.launch.as_deref().and_then(|l| cat.launch(l)) {
        if theme::row_button(ui, theme::icon::ROCKET_LAUNCH, &tf!("Start rakiety: {}", cat.launches[li].name), false).clicked() {
            app.selection = Selection::Launch(li);
        }
    }
    launch_objects(app, ui, &c.id);
    if let Some(d) = cat.craft_desc(c) {
        card::heading(ui, "Opis");
        long_text(ui, &d);
    }
    if let Some(url) = c.photo_url().filter(|u| !crate::photos::failed(u)) {
        card::heading(ui, "Zdjęcie");
        crate::photos::show(ui, &url, Some(&c.photo_credit()));
    }
    patch_credit(ui, c);
    sources(ui, &c.sources());
}

/* ── karta startu ─────────────────────────────────────────────────────── */

pub fn launch(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let cat = catalog::get();
    let Some(l) = cat.launches.get(i) else { return };
    if l.mission.as_ref().is_some_and(|m| *m != l.name) {
        ui.label(RichText::new(&l.name).color(theme::paper_2()));
    }
    if let Some(d) = cat.launch_desc(l) {
        long_text(ui, &d);
    }
    card::heading(ui, "Dane startu");
    let mut f = Facts::new();
    f.add("Data", time::fmt_datetime(l.jd));
    f.add("Rakieta nośna", l.rocket.clone().unwrap_or_default());
    f.add("Operator startu", l.provider.clone().unwrap_or_default());
    f.add("Rodzaj", l.kind.as_deref().map(|k| cat.term(k)).unwrap_or_default());
    f.add("Kosmodrom", l.site.clone().unwrap_or_default());
    f.add("Stanowisko", l.pad.clone().unwrap_or_default());
    f.add("Kraj", l.cc.as_deref().map(missions::country_name).unwrap_or_default());
    if let (Some(a), Some(b)) = (l.lat, l.lon) {
        f.add("Współrzędne", format!("{a:.3}°, {b:.3}°"));
    }
    f.add("Orbita docelowa", l.orbit.as_deref().map(|o| cat.term(o)).unwrap_or_default());
    f.add("Przyczyna awarii", l.fail.clone().unwrap_or_default());
    f.show(ui);
    if let Some(d) = l.desig.clone() {
        let before = app.sats.current().objs.iter().any(|o| o.intl.starts_with(&d));
        if before {
            launch_objects(app, ui, &d);
        } else {
            let pays = cat.payloads(&d);
            if !pays.is_empty() {
                card::heading(ui, "Wyniesione obiekty");
                for k in pays.into_iter().take(40) {
                    let c = &cat.crafts[k];
                    if theme::row_button(ui, theme::icon::CUBE, &format!("{}  {}", c.id, cat.craft_name(c)), false).clicked() {
                        app.selection = Selection::Craft(k);
                    }
                }
            }
        }
    }
    if let Some(url) = &l.img {
        card::heading(ui, "Zdjęcie");
        crate::photos::show(ui, url, Some(&l.photo_credit()));
    }
    sources(ui, &[("Launch Library 2 (The Space Devs)", l.source_url())]);
}

/// Starty z katalogu w danym roku (lista w zakładce „Starty”).
pub fn launches_of_year(app: &mut App, ui: &mut egui::Ui, a: f64, b: f64) {
    let cat = catalog::get();
    let from = cat.launches.partition_point(|l| l.jd < a);
    let to = cat.launches.partition_point(|l| l.jd < b);
    if from >= to {
        return;
    }
    section(ui, &tf!("Wszystkie starty roku ({})", to - from));
    for i in from..to {
        let l = &cat.launches[i];
        let glyph = match l.success() {
            Some(false) => theme::icon::X_CIRCLE,
            _ => theme::icon::ROCKET,
        };
        let text = format!("{}  ·  {}", &l.t[5..10], l.name);
        if theme::row_button(ui, glyph, &text, app.selection == Selection::Launch(i)).clicked() {
            app.selection = Selection::Launch(i);
        }
    }
}
