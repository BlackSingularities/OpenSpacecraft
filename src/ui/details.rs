//! Karta zaznaczonej rzeczy (prawa strona). Każda rzecz ma ten sam układ: obraz z nazwą i naszywką,
//! najważniejsze teraz, trzy widoki treści i na dole działania. Elementy układu są w `card.rs`.

use eframe::egui::{self, Color32, Rect, RichText};
use glam::DVec3;

use super::card::{self, Act, Art, Facts, Hero};
use super::things::{self, Thing};
use super::{fmt_km, fmt_mass, fmt_speed, theme, TIMELINE_H, TOP_BAR_H};
use crate::app::{App, Focus, PosSource, Selection};
use crate::astro::bodies::{self, Kind as BKind, EARTH, MOON, SUN};
use crate::astro::{time, C};
use crate::catalog;
use crate::i18n::tr;
use crate::missions::{self, traj, Kind, Mission, Status, TrajSpec};

pub fn open(app: &App) -> bool {
    app.selection != Selection::None
}

pub fn details(app: &mut App, ctx: &egui::Context) {
    if !open(app) {
        return;
    }
    let screen = ctx.content_rect();
    let margin = 12.0;
    let top = screen.top() + TOP_BAR_H + margin;
    let height = (screen.bottom() - TIMELINE_H - margin - top).max(220.0);
    let rect = Rect::from_min_size(egui::pos2(screen.right() - card::W - margin, top), egui::vec2(card::W, height));
    egui::Area::new(egui::Id::new("szczegoly")).fixed_pos(rect.min).order(egui::Order::Middle).show(ctx, |ui| {
        ui.set_min_size(rect.size());
        ui.painter().add(egui::Shadow { offset: [0, 6], blur: 26, spread: 0, color: Color32::from_black_alpha(130) }.as_shape(rect, 18));
        ui.painter().rect_filled(rect, 18.0, card::fill());
        // zdarzenia myszy nad kartą nie trafiają do widoku 3D
        ui.interact(rect, ui.id().with("tlo-karty"), egui::Sense::click_and_drag());
        let st = ui.style_mut();
        st.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        st.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.5));
        st.spacing.item_spacing.y = 6.0;
        // pasek przewijania leży na marginesie treści, a obraz sięga krawędzi
        st.spacing.scroll.floating_allocated_width = 0.0;
        let acts = actions(app);
        let dock_h = if acts.is_empty() { 0.0 } else { card::DOCK_H };
        let body_rect = Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.bottom() - dock_h));
        let mut close = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            ui.set_clip_rect(body_rect);
            egui::ScrollArea::vertical().id_salt(("karta", scroll_key(app))).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(card::W);
                close = header(app, ui);
                egui::Frame::new().inner_margin(egui::Margin { left: card::PAD as i8, right: card::PAD as i8, top: 8, bottom: 18 }).show(ui, |ui| {
                    ui.set_width(card::W - 2.0 * card::PAD);
                    match app.selection {
                        Selection::Mission(i) => mission(app, ui, i),
                        Selection::Sat(n) => satellite(app, ui, n),
                        Selection::Body(b) => body(app, ui, b),
                        Selection::Craft(c) => super::archive::craft(app, ui, c),
                        Selection::Launch(l) => super::archive::launch(app, ui, l),
                        Selection::None => {}
                    }
                });
            });
        });
        ui.painter().rect_stroke(rect, 18.0, egui::Stroke::new(1.0_f32, theme::glass_edge()), egui::StrokeKind::Inside);
        if dock_h > 0.0 {
            let dock = Rect::from_min_max(egui::pos2(rect.left(), body_rect.bottom()), rect.max);
            let acts: Vec<Act> = acts.iter().map(|a| a.1.clone_static()).collect();
            if let Some(k) = card::dock(ui, dock, &acts) {
                let what = actions(app)[k].0;
                run(app, what);
            }
        }
        if close {
            app.selection = Selection::None;
        }
    });
}

/// Każda rzecz i każdy widok misji pamięta własne przewinięcie.
fn scroll_key(app: &App) -> u64 {
    match app.selection {
        Selection::None => 0,
        Selection::Mission(i) => 1 + i as u64 * 8 + ((app.mission_tab as u64) << 40),
        Selection::Sat(n) => 2 + n as u64 * 8,
        Selection::Body(b) => 3 + b as u64 * 8,
        Selection::Craft(c) => 4 + c as u64 * 8,
        Selection::Launch(l) => 5 + l as u64 * 8,
    }
}

/* ── działania na dolnym pasku ────────────────────────────────────────── */

#[derive(Clone, Copy)]
enum Do {
    Play(usize),
    ShowCraft(usize),
    GoEnd(usize),
    Liftoff(usize),
    Director(usize),
    TrackSat(u32),
    GoTo(f64),
    OpenMission(usize),
    OpenCraft(usize),
    ViewBody(usize),
}

impl Act {
    fn clone_static(&self) -> Act {
        Act { icon: self.icon, text: self.text, hint: self.hint, on: self.on }
    }
}

fn act(what: Do, icon: &'static str, text: &'static str, hint: &'static str) -> (Do, Act) {
    (what, Act { icon, text, hint, on: false })
}

fn actions(app: &App) -> Vec<(Do, Act)> {
    use theme::icon;
    let jd = app.clock.jd;
    let cat = catalog::get();
    match app.selection {
        Selection::None => Vec::new(),
        Selection::Mission(i) => {
            let m = &missions::db().missions[i];
            let mut v = vec![act(Do::Play(i), icon::PLAY, "Odtwórz lot", "Kamera leci na miejsce startu, potem krótkie odliczanie. Czas przyspiesza stopniowo.")];
            if m.live_at(jd) {
                v.push(act(Do::ShowCraft(i), icon::CROSSHAIR, "Statek", "Kamera podąża za statkiem (F)"));
            } else if m.end_jd.is_some() {
                v.push(act(Do::GoEnd(i), icon::FLAG_CHECKERED, "Finał", "Przejdź do ostatniej godziny misji"));
            }
            if crate::rocket::plan(i).is_some() {
                v.push(act(Do::Liftoff(i), icon::ROCKET, "Rakieta", "Start z bliska: człony i osłony odpadają w chwilach z przebiegu misji"));
            }
            let mut d = act(Do::Director(i), icon::FILM_SLATE, "Reżyser", "Program sam prowadzi odtwarzanie: zwalnia i zbliża kamerę przy odłączeniach, lądowaniach i manewrach, przyspiesza w rejsie. Przeciągnięcie albo przybliżenie myszą wstrzymuje go na chwilę.");
            d.1.on = app.director;
            v.push(d);
            v
        }
        Selection::Sat(n) => {
            let cat = app.sats.current();
            match cat.find(n) {
                Some(o) if o.alive_at(jd) || o.launch_jd <= 0.0 => vec![act(Do::TrackSat(n), icon::CROSSHAIR, "Śledź obiekt", "Kamera podąża za obiektem (F)")],
                Some(o) => vec![act(Do::GoTo(o.launch_jd + 0.5), icon::CLOCK, "Przejdź do startu", "Zegar przeskoczy do chwili, gdy obiekt wszedł na orbitę")],
                None => Vec::new(),
            }
        }
        Selection::Body(b) => vec![act(Do::ViewBody(b), icon::CROSSHAIR, "Pokaż z bliska", "Kamera podlatuje do ciała")],
        Selection::Craft(c) => {
            let Some(k) = cat.crafts.get(c) else { return Vec::new() };
            if let Some(mi) = k.m.as_deref().and_then(missions::index_of) {
                vec![act(Do::OpenMission(mi), icon::PLAY, "Pokaż misję w 3D", "Misja z trasą od startu do końca")]
            } else if k.norad.is_some_and(|n| app.sats.current().find(n).is_some()) {
                vec![act(Do::OpenCraft(c), icon::GLOBE_HEMISPHERE_WEST, "Pokaż na orbicie", "Obiekt z katalogu satelitów na jego orbicie")]
            } else {
                Vec::new()
            }
        }
        Selection::Launch(l) => {
            let Some(k) = cat.launches.get(l) else { return Vec::new() };
            let mission = k.desig.as_deref().and_then(|d| cat.mission_of_cospar(d)).and_then(missions::index_of);
            let mut v = Vec::new();
            if let Some(mi) = mission {
                v.push(act(Do::OpenMission(mi), icon::PLAY, "Pokaż misję w 3D", "Misja z trasą od startu do końca"));
                v.push(act(Do::GoTo(k.jd), icon::CLOCK_COUNTER_CLOCKWISE, "Data", "Przejdź do chwili startu"));
            } else {
                v.push(act(Do::GoTo(k.jd), icon::CLOCK_COUNTER_CLOCKWISE, "Przejdź do chwili startu", "Zegar przeskoczy do tej daty"));
            }
            v
        }
    }
}

fn run(app: &mut App, what: Do) {
    match what {
        Do::Play(i) => app.select_mission(i, true),
        Do::ShowCraft(i) => {
            let d = app.mission_view_dist(i);
            app.set_focus(Focus::Mission(i), Some(d));
        }
        Do::GoEnd(i) => {
            app.playback = None;
            app.clock.playing = false;
            app.clock.jd = missions::db().missions[i].end_jd.unwrap_or(app.clock.jd) - 1.0 / 24.0;
        }
        Do::Liftoff(i) => {
            if let Some(r) = crate::rocket::plan(i) {
                app.watch_launch(i, r.length_m as f64);
            }
        }
        Do::Director(i) => {
            let m = &missions::db().missions[i];
            app.director = !app.director;
            if app.director {
                if m.live_at(app.clock.jd) {
                    app.clock.playing = true;
                } else {
                    app.select_mission(i, true);
                }
                app.director_hold = 0.0;
            } else {
                app.clock.rate = crate::app::default_rate(m);
            }
        }
        Do::TrackSat(n) => app.select_sat(n),
        Do::GoTo(jd) => {
            app.clock.jd = jd;
            app.clock.playing = false;
        }
        Do::OpenMission(i) => {
            app.select_mission(i, false);
            app.scroll_to_selected = true;
        }
        Do::OpenCraft(c) => app.open_craft(c),
        Do::ViewBody(b) => app.select_body(b),
    }
}

/* ── obraz i nazwa ────────────────────────────────────────────────────── */

/// Zdjęcie statku z katalogu jako obraz karty.
pub fn craft_art(c: &catalog::Craft) -> Art<'_> {
    match c.photo_url().filter(|u| !crate::photos::failed(u)) {
        Some(url) => Art::Photo(url, c.photo_credit()),
        None => Art::None,
    }
}

/// Orbita misji albo ciało, do którego leci – gdy nie ma zdjęcia.
fn mission_art(app: &App, i: usize, jd: f64) -> Art<'static> {
    let m = &missions::db().missions[i];
    let target = |id: &str| bodies::find(id).map(Art::Body).unwrap_or(Art::None);
    match &m.traj {
        TrajSpec::Orbit { body, peri_km, apo_km, inc } => {
            let Some(b) = bodies::find(body) else { return Art::None };
            let h = 5.0 / 86_400.0;
            let rel = |t: f64| app.mission_position(i, t).map(|x| x.0 - bodies::position(b, t));
            if let (Some(a), Some(p), Some(c)) = (rel(jd - h), rel(jd), rel(jd + h)) {
                let v = (c - a) / 10.0;
                let gm = bodies::get(b).gm;
                // w czasie wznoszenia orbity jeszcze nie ma
                if v.length_squared() / 2.0 < gm / p.length() && jd > m.launch_jd + 0.02 && p.length() > bodies::get(b).radius * 1.01 {
                    return Art::Orbit(b, p, v, true);
                }
            }
            let (r, v) = card::nominal_orbit(b, *peri_km, *apo_km, *inc);
            Art::Orbit(b, r, v, false)
        }
        TrajSpec::Lunar { .. } => target("moon"),
        TrajSpec::Helio { legs, fin } => {
            let f = fin.as_ref().and_then(|f| f.orbit.as_ref().map(|o| o.body.as_str()).or(f.surface.as_ref().map(|s| s.body.as_str())));
            let id = f.or_else(|| legs.iter().skip(1).rev().filter_map(|l| l.body.as_deref()).find(|b| *b != "earth"));
            target(id.unwrap_or("sun"))
        }
        TrajSpec::Lagrange { .. } => target("earth"),
        TrajSpec::Trailing { .. } => target("sun"),
    }
}

fn header(app: &App, ui: &mut egui::Ui) -> bool {
    let jd = app.clock.jd;
    let cat = catalog::get();
    let Some((thing, kind)) = things::of_selection(app) else { return false };
    let hero = match app.selection {
        Selection::None => return false,
        Selection::Mission(i) => {
            let m = &missions::db().missions[i];
            let craft = cat.craft_of_mission(&m.id).map(|k| &cat.crafts[k]);
            let art = match craft.and_then(|c| c.photo_url().filter(|u| !crate::photos::failed(u)).map(|u| (u, c))) {
                Some((url, c)) => {
                    let mut credit = c.photo_credit();
                    credit.caption = m.photo_caption();
                    if let Some(a) = &m.photo_author {
                        credit.author = Some(a.clone());
                    }
                    Art::Photo(url, credit)
                }
                None => mission_art(app, i, jd),
            };
            // w locie i przed startem tyka zegar misji; po locie zostaje czas jego trwania
            let state = if m.live_at(jd) || jd < m.launch_jd {
                Some((card::mission_clock(jd, m.launch_jd), theme::PAPER))
            } else if m.status == Status::Failed {
                Some((m.status.label().to_string(), theme::SIGNAL))
            } else {
                None
            };
            Hero { art, patch: cat.patch_of_mission(&m.id), thing, kind: kind.into(), title: m.name.clone(), sub: format!("{}, {}", tr(&m.agency), m.country_name()), state }
        }
        Selection::Sat(n) => {
            let sats = app.sats.current();
            let Some(o) = sats.find(n) else {
                return card::hero(ui, &Hero { art: Art::None, patch: None, thing, kind: kind.into(), title: n.to_string(), sub: tr("Obiekt niedostępny w katalogu.").into(), state: None }, jd);
            };
            let craft = cat.craft_by_norad(n).map(|k| &cat.crafts[k]);
            let alive = o.alive_at(jd) || o.launch_jd <= 0.0;
            let h = 5.0 / 86_400.0;
            let pos = |t: f64| o.position(t, &sats.gp).map(|x| x.0);
            let art = match craft.map(craft_art) {
                Some(a @ Art::Photo(..)) => a,
                _ => match (pos(jd - h), pos(jd), pos(jd + h)) {
                    (Some(a), Some(p), Some(c)) if alive => Art::Orbit(EARTH, p, (c - a) / 10.0, true),
                    _ if o.apo_km > 0.0 => {
                        let (r, v) = card::nominal_orbit(EARTH, o.peri_km, o.apo_km, o.inc_deg);
                        Art::Orbit(EARTH, r, v, false)
                    }
                    _ => Art::None,
                },
            };
            let state = if !alive {
                o.decay_jd.filter(|d| *d <= jd).map(|d| (tf!("spłonął {}", super::fmt_long_date(d)), theme::PAPER))
            } else if o.launch_jd > 0.0 {
                Some((tf!("{} na orbicie", time::fmt_duration(jd - o.launch_jd)), theme::PAPER))
            } else {
                None
            };
            let owner = if o.owner.is_empty() { String::new() } else { format!(", {}", o.owner_name()) };
            Hero { art, patch: craft.and_then(|c| cat.patch(c)), thing, kind: kind.into(), title: o.name.clone(), sub: format!("{}{owner}", o.class.label()), state }
        }
        Selection::Body(b) => {
            let x = bodies::get(b);
            let sub = match x.parent {
                Some(p) if p != SUN => tf!("krąży wokół: {}", bodies::get(p).name()),
                Some(_) => tr("krąży wokół Słońca").to_string(),
                None => tr("środek Układu Słonecznego").to_string(),
            };
            let art = if x.kind == BKind::Point { Art::None } else { Art::Body(b) };
            Hero { art, patch: None, thing, kind: kind.into(), title: x.name().to_string(), sub, state: None }
        }
        Selection::Craft(k) => {
            let Some(c) = cat.crafts.get(k) else { return true };
            let country = c.country();
            let types = c.types.iter().take(2).map(|t| cat.term(t)).collect::<Vec<_>>().join(", ");
            let sub = [types, country].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            Hero { art: craft_art(c), patch: cat.patch(c), thing, kind: kind.into(), title: cat.craft_name(c).to_string(), sub, state: None }
        }
        Selection::Launch(k) => {
            let Some(l) = cat.launches.get(k) else { return true };
            let craft = l.desig.as_deref().and_then(|d| cat.payloads(d).first().copied()).map(|i| &cat.crafts[i]);
            let art = match (&l.img, craft) {
                (Some(u), _) => Art::Photo(u.clone(), l.photo_credit()),
                (None, Some(c)) => craft_art(c),
                _ => Art::None,
            };
            let state = match l.success() {
                Some(false) => Some((tr("Start nieudany").to_string(), theme::SIGNAL)),
                _ => None,
            };
            let sub = [l.rocket.clone(), Some(super::fmt_long_date(l.jd))].into_iter().flatten().collect::<Vec<_>>().join(", ");
            Hero { art, patch: craft.and_then(|c| cat.patch(c)), thing, kind: kind.into(), title: l.mission.clone().unwrap_or_else(|| l.name.clone()), sub, state }
        }
    };
    card::hero(ui, &hero, jd)
}

/* ── misja ────────────────────────────────────────────────────────────── */

fn mission(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let m = &missions::db().missions[i];
    let jd = app.clock.jd;
    now_line(ui, m, i, jd);
    // kształt lotu liczony raz, gdy trasa jest gotowa
    let key = egui::Id::new(("profil-lotu", i));
    let shape = ui.data(|d| d.get_temp::<std::sync::Arc<Vec<(f32, f32)>>>(key)).unwrap_or_else(|| {
        let s = std::sync::Arc::new(card::profile(m, |t| app.mission_position(i, t).map(|p| (p.0 - bodies::position(EARTH, t)).length())));
        if app.trajs.get(i).is_some() {
            ui.data_mut(|d| d.insert_temp(key, s.clone()));
        }
        s
    });
    if let Some(t) = card::ribbon(ui, m, jd, &shape) {
        jump(app, i, t);
    }
    let live = telemetry(app, i);
    if !live.is_empty() {
        ui.add_space(4.0);
        card::gauges(ui, &live);
    } else if app.trajs.get(i).is_none() {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0));
            ui.label(RichText::new(tr("Liczenie trajektorii…")).color(theme::paper_3()));
        });
    }
    app.mission_tab = app.mission_tab.min(2);
    card::tabs(ui, &mut app.mission_tab, &["O misji", "Przebieg", "Statek"]);
    match app.mission_tab {
        1 => log(app, ui, i),
        2 => craft(app, ui, i),
        _ => about(app, ui, i),
    }
}

fn jump(app: &mut App, i: usize, jd: f64) {
    app.playback = None;
    app.clock.jd = jd;
    app.clock.playing = false;
    if app.focus != Focus::Mission(i) {
        let d = app.mission_view_dist(i);
        app.set_focus(Focus::Mission(i), Some(d));
    }
}

/// Co się dzieje w wybranej chwili i co będzie dalej.
fn now_line(ui: &mut egui::Ui, m: &Mission, i: usize, jd: f64) {
    let para = |ui: &mut egui::Ui, text: String, size: f32, color: Color32, strong: bool| {
        let t = RichText::new(text).size(size).color(color);
        ui.add(egui::Label::new(if strong { t.strong() } else { t }).wrap());
    };
    if jd < m.launch_jd {
        para(ui, tf!("Start za {}", time::fmt_duration(m.launch_jd - jd)), 16.0, theme::PAPER, true);
        return;
    }
    if !m.live_at(jd) {
        let len = m.end_jd.map(|e| time::fmt_duration(e - m.launch_jd)).unwrap_or_default();
        para(ui, tf!("Misja trwała {}", len), 16.0, theme::PAPER, true);
        return;
    }
    let Some(e) = m.phase_at(jd) else { return };
    para(ui, e.text().to_string(), 16.0, theme::PAPER, true);
    let mut sub = tf!("{} temu", time::fmt_duration(jd - e.jd));
    if let Some(n) = m.events.iter().find(|x| x.jd > jd) {
        sub += &format!(". {}", tf!("Dalej: {} (za {})", n.text(), time::fmt_duration(n.jd - jd)));
    }
    para(ui, sub, 13.0, theme::paper_2(), false);
    if let Some(r) = crate::rocket::plan(i) {
        let falling = r.falling_parts(jd);
        if !falling.is_empty() {
            let names: Vec<&str> = falling.iter().map(|&k| m.parts[k].name()).collect();
            para(ui, format!("{}  {}", theme::icon::ARROW_FAT_LINES_DOWN, tf!("Odpada: {}", names.join(", "))), 13.0, theme::WARN, false);
        }
    }
}

/// Odczyty na żywo: (podpis, wartość).
fn telemetry(app: &App, i: usize) -> Vec<(String, String)> {
    let m = &missions::db().missions[i];
    let jd = app.clock.jd;
    let mut v: Vec<(String, String)> = Vec::new();
    if jd < m.launch_jd {
        return v;
    }
    let Some((p, _)) = app.mission_position(i, jd) else { return v };
    let h = 2.0 / 86_400.0;
    let vel = match (app.mission_position(i, jd + h), app.mission_position(i, jd - h)) {
        (Some((a, _)), Some((b, _))) => (a - b) / 4.0,
        _ => DVec3::ZERO,
    };
    let near = traj::nearest_body(p, jd);
    let de = (p - bodies::position(EARTH, jd)).length();
    if near != SUN {
        let b = bodies::get(near);
        let alt = (p - bodies::position(near, jd)).length() - b.radius;
        v.push((tf!("wysokość, {}", b.name()), fmt_km(alt.max(0.0) / 1000.0)));
        v.push((tf!("prędkość, {}", b.name()), fmt_speed((vel - bodies::velocity(near, jd)).length())));
    } else {
        v.push((tr("od Słońca").into(), fmt_km(p.length() / 1000.0)));
        v.push((tr("prędkość względem Słońca").into(), fmt_speed(vel.length())));
    }
    if near != EARTH {
        v.push((tr("od Ziemi").into(), fmt_km(de / 1000.0)));
        let lt = de / C;
        v.push((tr("sygnał z Ziemi leci").into(), if lt < 60.0 { tf!("{:.2} s", lt) } else { time::fmt_duration(lt / 86_400.0) }));
    } else {
        if !matches!(m.traj, TrajSpec::Orbit { .. }) {
            v.push((tr("od Księżyca").into(), fmt_km((p - bodies::position(MOON, jd)).length() / 1000.0)));
        }
        // czas od startu jest na zdjęciu; tu – ile trwa okrążenie Ziemi
        if let TrajSpec::Orbit { peri_km, apo_km, .. } = &m.traj {
            let a = bodies::get(EARTH).radius + (peri_km + apo_km) * 500.0;
            v.push((tr("jedno okrążenie").into(), tf!("{:.1} min", std::f64::consts::TAU * (a.powi(3) / bodies::get(EARTH).gm).sqrt() / 60.0)));
            v.push((tr("okrążeń od startu").into(), super::group(((m.end_jd.map_or(jd, |e| jd.min(e)) - m.launch_jd) * 86_400.0 / (std::f64::consts::TAU * (a.powi(3) / bodies::get(EARTH).gm).sqrt())) as i64)));
        }
    }
    v
}

/// „O misji”: opis, osiągnięcia, załoga, dane i źródła.
fn about(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let m = &missions::db().missions[i];
    let cat = catalog::get();
    let craft = cat.craft_of_mission(&m.id).map(|k| &cat.crafts[k]);
    ui.add(egui::Label::new(RichText::new(m.summary()).color(theme::PAPER)).wrap());
    let pl = crate::i18n::current() == "pl";
    if m.wiki.iter().any(|l| (l == "pl") == pl) {
        let url = craft.and_then(|c| if pl { c.wiki_pl.as_ref().or(c.wiki_en.as_ref()) } else { c.wiki_en.as_ref() });
        if let Some(u) = url {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.hyperlink_to(RichText::new("Wikipedia").small(), u);
                ui.hyperlink_to(RichText::new("CC BY-SA 4.0").small(), "https://creativecommons.org/licenses/by-sa/4.0/");
            });
        }
    }
    if !m.achievements().is_empty() {
        card::heading(ui, "Osiągnięcia");
        for a in m.achievements() {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(theme::icon::STAR_FOUR).color(Thing::Mission.color()));
                ui.add(egui::Label::new(a).wrap());
            });
        }
    }
    if !m.crew.is_empty() {
        card::heading(ui, "Załoga");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for c in &m.crew {
                super::chip(ui, &format!("{}  {c}", theme::icon::USER), Color32::from_white_alpha(16), theme::PAPER);
            }
        });
    }
    card::heading(ui, "Najważniejsze dane");
    let mut f = Facts::new();
    f.add("Start", time::fmt_datetime(m.launch_jd));
    if let Some(e) = m.end_jd {
        f.add("Koniec", time::fmt_datetime(e));
        f.add("Czas trwania", time::fmt_duration(e - m.launch_jd));
    }
    if let TrajSpec::Orbit { peri_km, apo_km, inc, .. } = &m.traj {
        f.add("Orbita", format!("{peri_km:.0} × {apo_km:.0} km"));
        f.add("Nachylenie", tf!("{:.2}°", inc));
    }
    if let Some(kg) = m.mass_kg {
        f.add("Masa statku", fmt_mass(kg));
    }
    if let Some(s) = m.site() {
        f.add("Miejsce startu", &s.name);
    }
    if let Some((_, source)) = app.mission_position(i, app.clock.jd) {
        f.add(
            "Skąd znamy położenie",
            match source {
                PosSource::Horizons => tr("JPL Horizons – rzeczywista trajektoria"),
                PosSource::Model => tr("model fizyczny (łuki Keplera, przybliżenie)"),
                PosSource::Sgp4 => tr("CelesTrak – elementy orbity (SGP4)"),
                PosSource::Satcat => tr("CelesTrak SATCAT – orbita z katalogu (położenie na orbicie umowne)"),
            },
        );
    }
    f.show(ui);
    super::archive::mission_sources(ui, &m.id);
}

/// „Przebieg”: wydarzenia pogrupowane dniami, z czasem od startu.
fn log(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let m = &missions::db().missions[i];
    let jd = app.clock.jd;
    if m.events.len() < 2 {
        theme::para(ui, "Katalogi podają tylko datę startu tej misji.");
    }
    let next = m.events.iter().position(|e| e.jd > jd);
    let mut day = String::new();
    for (k, e) in m.events.iter().enumerate() {
        let d = super::fmt_long_date(e.jd);
        if d != day {
            card::heading(ui, &d);
            day = d;
        }
        let w = ui.available_width();
        let past = e.jd <= jd;
        let current = next.map(|n| n == k + 1).unwrap_or(false) && past;
        let left = 66.0;
        let g = ui.painter().layout(e.text().to_string(), egui::FontId::proportional(14.5), if past { theme::PAPER } else { theme::paper_2() }, w - left - 44.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, g.size().y + 30.0), egui::Sense::click());
        let row = rect.expand2(egui::vec2(8.0, 0.0));
        theme::focus_ring(ui, &resp, row, 10.0);
        let p = ui.painter();
        if current {
            p.rect_filled(row, 10.0, Thing::Mission.color().gamma_multiply(0.16));
        } else if resp.hovered() {
            p.rect_filled(row, 10.0, Color32::from_white_alpha(14));
        }
        let hm = time::fmt_datetime(e.jd);
        let hm = hm.split(' ').nth(1).unwrap_or("").to_string();
        // dzienna dokładność w katalogach – godzina 00:00 nic nie znaczy
        if hm != "00:00" {
            p.text(rect.left_top() + egui::vec2(0.0, 7.0), egui::Align2::LEFT_TOP, hm, egui::FontId::proportional(14.5), if past { theme::PAPER } else { theme::paper_3() });
        }
        let gold = Thing::Mission.color();
        p.text(rect.left_top() + egui::vec2(left - 10.0, 7.0), egui::Align2::LEFT_TOP, e.icon(), egui::FontId::proportional(17.0), if past { gold } else { gold.gamma_multiply(0.5) });
        p.galley(rect.left_top() + egui::vec2(left + 18.0, 6.0), g.clone(), theme::PAPER);
        let met = if k == 0 { tr("chwila zero").to_string() } else { tf!("{} po starcie", time::fmt_duration(e.jd - m.launch_jd)) };
        p.text(rect.left_top() + egui::vec2(left + 18.0, g.size().y + 9.0), egui::Align2::LEFT_TOP, met, egui::FontId::proportional(12.0), theme::paper_3());
        if resp.on_hover_text(tr("Przejdź do tej chwili")).clicked() {
            jump(app, i, e.jd);
        }
    }
}

/// „Statek”: skład zestawu, model 3D, rakieta, obiekty ze startu i pełny opis z archiwum.
fn craft(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let m = &missions::db().missions[i];
    let jd = app.clock.jd;
    if crate::models::has_model(&m.id) {
        match crate::models::for_mission(&m.id, jd) {
            Some(mr) if m.live_at(jd) => {
                ui.horizontal(|ui| {
                    if ui.button(theme::ic(theme::icon::CUBE, "Model 3D z bliska")).on_hover_text(tr("Kamera zbliża się do statku – model pobiera się przy pierwszym użyciu")).clicked() {
                        let _ = crate::models::get(&mr.url(), ui.ctx());
                        app.set_focus(Focus::Mission(i), Some(mr.size_m as f64 * 2.6));
                    }
                    if crate::models::loading(&mr.url()) {
                        ui.add(egui::Spinner::new().size(13.0));
                    }
                    ui.hyperlink_to(RichText::new("NASA 3D Resources").small(), mr.page());
                });
            }
            _ => theme::para(ui, "Model 3D dostępny w czasie lotu statku"),
        }
    }
    if !m.parts.is_empty() {
        parts(app, ui, i, jd);
    }
    if let Some(v) = m.vehicle() {
        card::heading(ui, &v.name);
        ui.add(egui::Label::new(RichText::new(v.summary()).color(theme::paper_2())).wrap());
        let mut f = Facts::new();
        f.add("Wysokość rakiety", tf!("{:.0} m", v.height_m));
        f.add("Masa startowa", tf!("{} t", super::group(v.mass_t.round() as i64)));
        if let Some(l) = v.leo_t {
            f.add("Udźwig na niską orbitę", tf!("{} t", l));
        }
        if let (Some(n), Some(s)) = (v.launches, v.successes) {
            f.add("Udane starty", tf!("{} z {}", s, n));
        }
        f.show(ui);
    }
    if let Some(n) = app.mission_norad(i) {
        if let Some(o) = app.sats.current().find(n) {
            card::heading(ui, "Obiekt na orbicie");
            let state = match o.decay_jd {
                Some(d) if d <= jd => tf!("spłonął w atmosferze {}", time::fmt_date(d)),
                Some(d) if d <= time::now() => tf!("na orbicie (spłonie {})", time::fmt_date(d)),
                _ if m.end_jd.is_some_and(|e| jd > e) => tr("na orbicie – nieczynny, krąży do dziś").to_string(),
                _ => tr("na orbicie").to_string(),
            };
            let mut f = Facts::new();
            f.add("Stan", state).add("Katalog NORAD", n.to_string()).add("Okres obiegu", tf!("{:.1} min", o.period_min));
            f.show(ui);
        }
        if app.mission_handed_off(i, jd) {
            super::sky::sat_tools(app, ui, n);
        }
    }
    super::archive::mission_extra(app, ui, &m.id);
}

/// Skład zestawu w chwili `jd`: co jest połączone, co odłączone i gdzie jest teraz.
fn parts(app: &mut App, ui: &mut egui::Ui, i: usize, jd: f64) {
    use crate::missions::PartState;
    let m = &missions::db().missions[i];
    let gold = Thing::Mission.color();
    let states: Vec<PartState> = (0..m.parts.len()).map(|k| m.part_state(k, jd)).collect();
    let attached = states.iter().filter(|s| **s == PartState::Attached).count();
    card::heading(ui, "Części zestawu");
    ui.label(RichText::new(tf!("Połączone: {} z {}", attached, m.parts.len())).small().color(theme::paper_2()));
    let trajs = app.trajs.get(i);
    for (k, part) in m.parts.iter().enumerate() {
        let st = states[k];
        ui.horizontal_top(|ui| {
            let (glyph, col) = match st {
                PartState::Attached => (theme::icon::LINK, gold),
                PartState::Separated { .. } => (theme::icon::LINK_BREAK, theme::paper_3()),
                PartState::NotYet => (theme::icon::CIRCLE_DASHED, theme::paper_3()),
            };
            ui.label(RichText::new(glyph).size(16.0).color(col));
            ui.vertical(|ui| {
                let name = RichText::new(part.name());
                ui.add(egui::Label::new(if st == PartState::Attached { name.strong() } else { name.color(theme::paper_2()) }).wrap());
                let note = match st {
                    PartState::Attached => tr("w zestawie").to_string(),
                    PartState::NotYet => tr("dołączy później").to_string(),
                    PartState::Separated { event, last } => {
                        let e = &m.events[event];
                        let what = match (last, part.fate()) {
                            (true, Some(f)) => f,
                            _ => e.text(),
                        };
                        format!("{}, {}", time::fmt_datetime(e.jd), what)
                    }
                };
                ui.add(egui::Label::new(RichText::new(note).small().color(theme::paper_3())).wrap());
                // część lecąca osobno – można na nią spojrzeć
                let free = trajs.as_ref().and_then(|t| t.companions.iter().find(|c| c.part == k).and_then(|c| c.position(jd)));
                if let Some(p) = free {
                    if ui.small_button(theme::ic(theme::icon::CROSSHAIR, "Pokaż w 3D")).clicked() {
                        let near = traj::nearest_body(p, jd);
                        let d = if near == SUN { 2.0e9 } else { bodies::get(near).radius * 1.5 };
                        app.set_focus(Focus::Body(near), Some(d));
                    }
                }
            });
        });
    }
}

/* ── satelita ─────────────────────────────────────────────────────────── */

fn satellite(app: &mut App, ui: &mut egui::Ui, norad: u32) {
    let cat = app.sats.current();
    let jd = app.clock.jd;
    let Some(o) = cat.find(norad) else { return };
    super::archive::sat_extra(app, ui, norad);
    let shown = o.position(jd, &cat.gp).filter(|_| o.alive_at(jd) || o.launch_jd <= 0.0);
    if let Some((p, _)) = shown {
        let h = 1.0 / 86_400.0;
        let local = bodies::orientation(EARTH, jd).transpose() * p.normalize();
        let (lat, lon) = (local.z.asin().to_degrees(), local.y.atan2(local.x).to_degrees());
        let mut v = vec![(tr("wysokość").to_string(), fmt_km(p.length() / 1000.0 - 6_371.0))];
        if let (Some((a, _)), Some((b, _))) = (o.position(jd + h, &cat.gp), o.position(jd - h, &cat.gp)) {
            v.push((tr("prędkość").to_string(), fmt_speed((a - b).length() / 2.0)));
        }
        v.push((tr("nad punktem").to_string(), format!("{:.1}° {}  {:.1}° {}", lat.abs(), if lat >= 0.0 { "N" } else { "S" }, lon.abs(), if lon >= 0.0 { "E" } else { "W" })));
        v.push((tr("jedno okrążenie").to_string(), tf!("{:.1} min", o.period_min)));
        card::gauges(ui, &v);
    }
    super::sky::sat_tools(app, ui, norad);
    card::heading(ui, "Dane z katalogu");
    let mut f = Facts::new();
    f.add("NORAD", o.norad.to_string()).add("COSPAR", &o.intl);
    if o.launch_jd > 0.0 {
        f.add("Start", time::fmt_date(o.launch_jd));
    }
    if let Some(d) = o.decay_jd {
        f.add("Wejście w atmosferę", time::fmt_date(d));
    }
    if o.period_min > 0.0 {
        f.add("Perygeum", fmt_km(o.peri_km)).add("Apogeum", fmt_km(o.apo_km)).add("Nachylenie", tf!("{:.2}°", o.inc_deg));
    }
    if let Some((_, exact)) = shown {
        f.add("Skąd znamy położenie", if exact { tr("SGP4 – aktualne elementy orbitalne") } else { tr("orbita odtworzona z katalogu (położenie umowne)") });
    }
    f.show(ui);
    // dane z archiwum (ten sam obiekt): fakty, start, pozostałości startu, opis, źródła
    super::archive::sat_archive(app, ui, norad);
}

/* ── ciało niebieskie ─────────────────────────────────────────────────── */

/// Czy misja leciała do ciała albo je mijała.
fn visits(m: &Mission, id: &str) -> bool {
    match &m.traj {
        TrajSpec::Helio { legs, fin } => {
            legs.iter().skip(1).any(|l| l.body.as_deref() == Some(id))
                || fin.as_ref().is_some_and(|f| f.orbit.as_ref().is_some_and(|o| o.body == id) || f.surface.as_ref().is_some_and(|s| s.body == id))
        }
        TrajSpec::Lunar { .. } => id == "moon",
        TrajSpec::Orbit { body, .. } => body == id,
        TrajSpec::Lagrange { point, .. } => point == id,
        TrajSpec::Trailing { .. } => false,
    }
}

fn body(app: &mut App, ui: &mut egui::Ui, id: usize) {
    let b = bodies::get(id);
    let jd = app.clock.jd;
    let p = bodies::position(id, jd);
    let mut v: Vec<(String, String)> = Vec::new();
    if id != EARTH {
        let de = (p - bodies::position(EARTH, jd)).length();
        v.push((tr("od Ziemi").into(), fmt_km(de / 1000.0)));
        v.push((tr("światło leci z Ziemi").into(), time::fmt_duration(de / C / 86_400.0)));
    }
    if id != SUN {
        v.push((tr("od Słońca").into(), fmt_km(p.length() / 1000.0)));
    }
    if let Some(par) = b.parent {
        v.push((tr("prędkość na orbicie").into(), fmt_speed((bodies::velocity(id, jd) - bodies::velocity(par, jd)).length())));
    }
    card::gauges(ui, &v);

    card::heading(ui, "Jakie jest");
    let mut f = Facts::new();
    if b.radius > 0.0 {
        f.add("Średnica", fmt_km(2.0 * b.radius / 1000.0));
        let k = b.radius / bodies::get(EARTH).radius;
        if id != EARTH && k > 0.05 {
            f.add("W porównaniu z Ziemią", tf!("{:.2} średnicy Ziemi", k));
        }
    }
    if b.gm > 0.0 {
        let mass = b.gm / crate::astro::G;
        let exp = mass.log10().floor();
        f.add("Masa", tf!("{:.3} × 10^{} kg", mass / 10f64.powf(exp), exp as i32));
        if b.radius > 1000.0 && b.kind != BKind::Small {
            f.add("Grawitacja na powierzchni", tf!("{:.2} m/s²", b.gm / (b.radius * b.radius)));
            f.add("Prędkość ucieczki", fmt_speed((2.0 * b.gm / b.radius).sqrt()));
        }
    }
    if b.parent.is_some() && b.kind != BKind::Point {
        let d = bodies::orbit_period_days(id);
        f.add("Okres obiegu", if d > 730.0 { tf!("{:.2} lat", d / 365.25) } else { tf!("{:.2} d", d) });
    }
    if let Some(r) = b.rot.as_ref().filter(|_| b.kind != BKind::Small) {
        let h = r.period_s.abs() / 3600.0;
        let txt = if h > 48.0 { tf!("{:.2} d", h / 24.0) } else { tf!("{:.2} h", h) };
        f.add("Obrót wokół osi", if r.period_s < 0.0 { tf!("{} (wsteczny)", txt) } else { txt });
    }
    f.show(ui);

    let related: Vec<usize> = (0..missions::db().missions.len()).filter(|&i| visits(&missions::db().missions[i], &b.id)).collect();
    if related.is_empty() {
        return;
    }
    if related.len() > 160 {
        // Ziemia: ponad tysiąc misji – zamiast listy podział na rodzaje, który ustawia filtr po lewej
        card::heading(ui, "Misje wokół Ziemi");
        for k in Kind::ALL {
            let n = related.iter().filter(|&&i| missions::db().missions[i].kind == k).count();
            if n > 0 && theme::row_button(ui, k.icon(), &format!("{}  {n}", k.label()), false).clicked() {
                app.prefs.tab = crate::app::Tab::Missions;
                app.prefs.catalog_open = true;
                app.prefs.scope = 0;
                app.prefs.kinds = vec![k];
            }
        }
        return;
    }
    card::heading(ui, &tf!("Misje w to miejsce: {}", related.len()));
    let mut decade = 0;
    for mi in related {
        let m = &missions::db().missions[mi];
        let d = time::year(m.launch_jd).div_euclid(10) * 10;
        if d != decade {
            decade = d;
            ui.add_space(4.0);
            ui.label(RichText::new(tf!("{}–{}", d, d + 9)).small().color(theme::paper_3()));
        }
        if theme::row_button(ui, m.kind.icon(), &format!("{}  {}", &m.launch[..4], m.name), false).clicked() {
            app.select_mission(mi, false);
        }
    }
}
