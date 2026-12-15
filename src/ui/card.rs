//! Elementy karty zaznaczonej rzeczy (prawa strona): obraz na całą szerokość z nazwą i naszywką,
//! taśma lotu, duże odczyty, siatka danych i pasek działań na dole. Ten sam układ ma każda rzecz.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{self, epaint, Color32, Pos2, Rect, RichText, Stroke};
use glam::{DMat3, DVec3};

use super::{theme, things::Thing};
use crate::astro::bodies::{self, BodyId, EARTH};
use crate::astro::time;
use crate::catalog::Patch;
use crate::i18n::tr;
use crate::missions::Mission;
use crate::photos::{self, Credit, Photo};

/// Szerokość karty i odstęp treści od jej krawędzi.
pub const W: f32 = 404.0;
pub const PAD: f32 = 20.0;
pub const DOCK_H: f32 = 74.0;

/// Tło karty – nieprzezroczyste, bo leży na nim tekst i zdjęcie.
pub fn fill() -> Color32 {
    theme::POPUP_FILL.to_opaque()
}

/* ── kula ciała niebieskiego ──────────────────────────────────────────── */

fn textures() -> &'static Mutex<HashMap<BodyId, Option<egui::TextureHandle>>> {
    static T: OnceLock<Mutex<HashMap<BodyId, Option<egui::TextureHandle>>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Mapa powierzchni ciała (wczytywana w tle przy pierwszym użyciu).
fn body_texture(ctx: &egui::Context, id: BodyId) -> Option<egui::TextureHandle> {
    let mut t = textures().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = t.get(&id) {
        return h.clone();
    }
    t.insert(id, None);
    let bytes = bodies::get(id).texture?;
    let ctx = ctx.clone();
    rayon::spawn(move || {
        let Ok(img) = image::load_from_memory(bytes) else { return };
        let mut img = img.thumbnail(1024, 512).to_rgba8();
        if id == EARTH {
            // mapa Ziemi ma prawie czarne oceany – na małej kuli wyglądałyby jak noc
            for c in img.pixels_mut().flat_map(|p| p.0.iter_mut().take(3)) {
                *c = ((*c as f32 / 255.0).powf(0.62) * 255.0) as u8;
            }
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let opt = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
        let h = ctx.load_texture(format!("kula-{id}"), ci, opt);
        textures().lock().unwrap_or_else(|e| e.into_inner()).insert(id, Some(h));
        ctx.request_repaint();
    });
    None
}

/// Kula ciała z jego mapą powierzchni, obrócona i oświetlona jak w chwili `jd`.
/// `night` – jasność nocnej strony (na schemacie orbity większa, żeby było widać lądy).
/// `view` – macierz: osie ekranu (prawo, góra, do widza) w układzie ekliptyki.
fn globe(p: &egui::Painter, id: BodyId, jd: f64, c: Pos2, r: f32, view: DMat3, night: f64) {
    let b = bodies::get(id);
    let tex = body_texture(p.ctx(), id);
    let inv = bodies::orientation(id, jd).transpose();
    let sun = -bodies::position(id, jd).normalize_or_zero();
    let star = id == bodies::SUN;
    let base = [b.color[0] * 255.0, b.color[1] * 255.0, b.color[2] * 255.0];
    const RINGS: usize = 16;
    const SEGS: usize = 44;
    let mut mesh = epaint::Mesh::with_texture(tex.as_ref().map(|t| t.id()).unwrap_or_default());
    let point = |ring: usize, seg: usize| {
        let th = ring as f64 / RINGS as f64 * std::f64::consts::FRAC_PI_2;
        let ph = seg as f64 / SEGS as f64 * std::f64::consts::TAU;
        let v = DVec3::new(th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos());
        let n = view * v;
        let l = inv * n;
        let uv = (l.y.atan2(l.x) / std::f64::consts::TAU + 0.5, 0.5 - l.z.clamp(-1.0, 1.0).asin() / std::f64::consts::PI);
        let light = if star { 0.45 + 0.55 * v.z.sqrt() } else { (n.dot(sun) * 1.25 + night).clamp(night, 1.0) } as f32;
        (egui::pos2(c.x + v.x as f32 * r, c.y - v.y as f32 * r), uv, light)
    };
    for ring in 0..RINGS {
        for seg in 0..SEGS {
            let q = [point(ring, seg), point(ring + 1, seg), point(ring + 1, seg + 1), point(ring, seg + 1)];
            let first = mesh.vertices.len() as u32;
            for (pos, uv, light) in q {
                // szew mapy na południku 180°: współrzędne jednego pola muszą być po tej samej stronie
                let mut u = uv.0;
                if u - q[1].1 .0 > 0.5 {
                    u -= 1.0;
                } else if u - q[1].1 .0 < -0.5 {
                    u += 1.0;
                }
                let color = match &tex {
                    Some(_) => Color32::from_gray((light * 255.0) as u8),
                    None => Color32::from_rgb((base[0] * light) as u8, (base[1] * light) as u8, (base[2] * light) as u8),
                };
                let uv = if tex.is_some() { egui::pos2(u as f32, uv.1 as f32) } else { epaint::WHITE_UV };
                mesh.vertices.push(epaint::Vertex { pos, uv, color });
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Widok z boku: oś `z` ekliptyki ku górze, widz w kierunku `dir`.
fn view_from(dir: DVec3) -> DMat3 {
    let f = dir.normalize_or(DVec3::X);
    let right = DVec3::Z.cross(f).normalize_or(DVec3::Y);
    DMat3::from_cols(right, f.cross(right), f)
}

/* ── obraz na górze karty ─────────────────────────────────────────────── */

/// Co widać na górze karty.
pub enum Art<'a> {
    /// Zdjęcie z sieci (z podpisem po najechaniu na ikonę aparatu).
    Photo(String, Credit<'a>),
    /// Ciało niebieskie w wybranej chwili.
    Body(BodyId),
    /// Ciało i orbita wokół niego w skali: (ciało, położenie, prędkość) względem ciała.
    Orbit(BodyId, DVec3, DVec3, bool),
    None,
}

pub struct Hero<'a> {
    pub art: Art<'a>,
    pub patch: Option<&'a Patch>,
    pub thing: Thing,
    pub kind: String,
    pub title: String,
    pub sub: String,
    /// Jedna konkretna wiadomość na obrazie, np. zegar misji „T+ 4 d 07:28:00”.
    pub state: Option<(String, Color32)>,
}

/// Zegar misji jak w centrum kontroli lotów: czas do startu albo od startu.
pub fn mission_clock(jd: f64, launch_jd: f64) -> String {
    let s = ((jd - launch_jd) * 86_400.0).round() as i64;
    let (sign, s) = (if s < 0 { "T−" } else { "T+" }, s.abs());
    let (d, h, m, s) = (s / 86_400, s / 3600 % 24, s / 60 % 60, s % 60);
    let days = if d > 0 { tf!("{} d ", super::group(d)) } else { String::new() };
    format!("{sign} {days}{h:02}:{m:02}:{s:02}")
}

/// Położenie i prędkość na orbicie o danych wysokościach i nachyleniu (gdy nie ma rzeczywistych).
pub fn nominal_orbit(body: BodyId, peri_km: f64, apo_km: f64, inc: f64) -> (DVec3, DVec3) {
    let b = bodies::get(body);
    let (rp, ra) = (b.radius + peri_km * 1000.0, b.radius + apo_km * 1000.0);
    let v = (b.gm * (2.0 / rp - 2.0 / (rp + ra))).sqrt();
    let i = inc.to_radians();
    // orbita opisana względem równika, obrazek – względem ekliptyki
    let tilt = if body == EARTH { DMat3::from_rotation_x(-0.409) } else { DMat3::IDENTITY };
    (tilt * DVec3::new(rp, 0.0, 0.0), tilt * DVec3::new(0.0, v * i.cos(), v * i.sin()))
}

fn orbit_art(p: &egui::Painter, rect: Rect, body: BodyId, r: DVec3, v: DVec3, live: bool, jd: f64) {
    let b = bodies::get(body);
    let pts = super::scene::closed_orbit(r, v, b.gm, 160);
    let h = r.cross(v).normalize_or(DVec3::Z);
    let node = DVec3::Z.cross(h).normalize_or(DVec3::X);
    // prawie wzdłuż linii węzłów: widać nachylenie, a orbita nie zlewa się w kreskę
    let view = view_from(DMat3::from_rotation_z(0.75) * node + DVec3::Z * 0.28);
    let inv = view.transpose();
    let flat: Vec<DVec3> = pts.iter().map(|q| inv * *q).collect();
    let (mut lo, mut hi) = (DVec3::splat(-b.radius), DVec3::splat(b.radius));
    for q in &flat {
        lo = lo.min(*q);
        hi = hi.max(*q);
    }
    let area = rect.shrink2(egui::vec2(26.0, 18.0));
    let k = (area.width() as f64 / (hi.x - lo.x)).min(area.height() as f64 / (hi.y - lo.y));
    let mid = (lo + hi) / 2.0;
    let c = area.center();
    let to = |q: DVec3| egui::pos2(c.x + ((q.x - mid.x) * k) as f32, c.y - ((q.y - mid.y) * k) as f32);
    let hidden = |q: &DVec3| q.z < 0.0 && q.x.hypot(q.y) < b.radius;
    let col = Thing::Mission.color();
    for w in flat.windows(2).filter(|w| w[0].z < 0.0 || w[1].z < 0.0) {
        if !hidden(&w[0]) && !hidden(&w[1]) {
            p.line_segment([to(w[0]), to(w[1])], Stroke::new(1.4_f32, col.gamma_multiply(0.55)));
        }
    }
    globe(p, body, jd, to(DVec3::ZERO), ((b.radius * k) as f32).max(2.5), view, 0.45);
    for w in flat.windows(2).filter(|w| w[0].z >= 0.0 && w[1].z >= 0.0) {
        p.line_segment([to(w[0]), to(w[1])], Stroke::new(1.8_f32, col));
    }
    let now = inv * r;
    if live && !hidden(&now) {
        p.circle_filled(to(now), 4.5, theme::PAPER);
        p.circle_stroke(to(now), 8.0, Stroke::new(1.5_f32, col));
    }
}

/// Prostokąt z przejściem barw z góry na dół.
fn gradient(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = epaint::Mesh::default();
    for (pos, c) in [(r.left_top(), top), (r.right_top(), top), (r.right_bottom(), bottom), (r.left_bottom(), bottom)] {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

/// Górna część karty. Zwraca `true`, gdy kliknięto zamknięcie.
pub fn hero(ui: &mut egui::Ui, h: &Hero, jd: f64) -> bool {
    let ctx = ui.ctx().clone();
    // treść napisów najpierw – od niej zależy wysokość
    let patch = h.patch.and_then(|x| match photos::get(&ctx, &x.thumb(250)) {
        Photo::Ready(t) => Some((x, t)),
        _ => None,
    });
    let patch_w = if patch.is_some() { 104.0 } else { 0.0 };
    let text_w = W - 2.0 * PAD - if patch.is_some() { patch_w + 12.0 } else { 0.0 };
    let wrap = |text: &str, size: f32, color: Color32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), egui::FontId::proportional(size), color, text_w);
        job.wrap.max_rows = rows;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let size = if h.title.chars().count() > 26 { 22.0 } else { 27.0 };
    let title = wrap(&h.title, size, theme::PAPER, 3);
    let sub = wrap(&h.sub, 13.5, theme::paper_2(), 2);
    let photo = match &h.art {
        Art::Photo(url, _) => match photos::get(&ctx, url) {
            Photo::Ready(t) => Some(Ok(t)),
            Photo::Loading => Some(Err(())),
            Photo::Failed => None,
        },
        _ => None,
    };
    let art_h = match (&h.art, &photo) {
        (Art::Photo(..), None) | (Art::None, _) => 88.0,
        _ => 212.0,
    };
    let overlap = 30.0; // nazwa zachodzi na ściemniony dół obrazu
    let text_h = 22.0 + title.size().y + 4.0 + sub.size().y;
    let below = (text_h - overlap).max(if patch.is_some() { patch_w - 50.0 } else { 0.0 });
    let (rect, _) = ui.allocate_exact_size(egui::vec2(W, art_h + below + 6.0), egui::Sense::hover());
    let art = Rect::from_min_size(rect.min, egui::vec2(W, art_h));
    let round = egui::CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 };
    let p = ui.painter_at(rect);
    let tint = h.thing.color();
    p.rect_filled(art, round, Color32::from_rgb(9, 11, 16));
    match (&h.art, &photo) {
        (Art::Photo(..), Some(Ok(t))) => {
            // kadr wypełniający całą szerokość; z wysokich zdjęć bierzemy górną część
            let [iw, ih] = t.size().map(|x| x as f32);
            let (want, have) = (art.width() / art.height(), iw / ih.max(1.0));
            let uv = if have > want {
                let w = want / have;
                Rect::from_min_size(egui::pos2((1.0 - w) / 2.0, 0.0), egui::vec2(w, 1.0))
            } else {
                let hh = have / want;
                Rect::from_min_size(egui::pos2(0.0, (1.0 - hh) * 0.42), egui::vec2(1.0, hh))
            };
            p.add(epaint::RectShape::filled(art, round, Color32::WHITE).with_texture(t.id(), uv));
            gradient(&p, Rect::from_min_max(egui::pos2(art.left(), art.bottom() - 96.0), art.max), fill().gamma_multiply(0.0), fill());
        }
        (Art::Photo(..), Some(Err(()))) => {
            ui.put(Rect::from_center_size(art.center(), egui::vec2(22.0, 22.0)), egui::Spinner::new());
        }
        (Art::Body(id), _) => {
            let toward = (bodies::position(EARTH, jd) - bodies::position(*id, jd)).normalize_or(DVec3::X);
            let sun = -bodies::position(*id, jd).normalize_or(DVec3::X);
            // między Ziemią a Słońcem: strona w większości oświetlona, z widocznym terminatorem
            let dir = if *id == bodies::SUN { DVec3::X } else if *id == EARTH { DMat3::from_rotation_z(0.8) * sun } else { (toward + DMat3::from_rotation_z(0.9) * sun).normalize_or(sun) };
            let low = Rect::from_min_max(egui::pos2(art.left(), art.center().y), art.max);
            gradient(&p, low, Color32::from_rgb(9, 11, 16), fill());
            globe(&p, *id, jd, art.center() - egui::vec2(0.0, 6.0), 88.0, view_from(dir), 0.1);
        }
        (Art::Orbit(b, r, v, live), _) => {
            gradient(&p, Rect::from_min_max(egui::pos2(art.left(), art.center().y), art.max), Color32::from_rgb(9, 11, 16), fill());
            orbit_art(&p, Rect::from_min_max(art.min + egui::vec2(0.0, 26.0), art.max - egui::vec2(0.0, 22.0)), *b, *r, *v, *live, jd);
        }
        _ => gradient(&p, art, tint.gamma_multiply(0.16), fill()),
    }
    // napisy
    let x = rect.left() + PAD;
    let mut y = art.bottom() - overlap;
    p.text(egui::pos2(x, y), egui::Align2::LEFT_TOP, format!("{}  {}", h.thing.icon(), h.kind), egui::FontId::proportional(13.5), tint);
    y += 22.0;
    p.galley(egui::pos2(x, y), title.clone(), theme::PAPER);
    y += title.size().y + 4.0;
    p.galley(egui::pos2(x, y), sub, theme::paper_2());
    // naszywka misji: prawy dolny róg, zachodzi na obraz
    if let Some((info, t)) = &patch {
        let [iw, ih] = t.size().map(|x| x as f32);
        let k = patch_w / iw.max(ih).max(1.0);
        let c = egui::pos2(rect.right() - PAD - patch_w / 2.0 + 4.0, art.bottom() - 56.0 + patch_w / 2.0);
        let r = Rect::from_center_size(c, egui::vec2(iw * k, ih * k));
        ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        let resp = ui.interact(r, ui.id().with("naszywka"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| {
            let big = 240.0 / patch_w;
            ui.vertical_centered(|ui| ui.add(egui::Image::new((t.id(), r.size() * big))));
            ui.label(RichText::new(tr("Naszywka misji")).strong());
            ui.label(RichText::new(info.line()).small().color(theme::paper_2()));
        });
        if resp.clicked() {
            ctx.open_url(egui::OpenUrl::new_tab(info.page()));
        }
    }
    // wiadomość wprost na obrazie; górna krawędź zdjęcia jest pod nią ściemniona
    if let Some((text, color)) = &h.state {
        if matches!(photo, Some(Ok(_))) {
            let band = Rect::from_min_max(art.min + egui::vec2(0.0, 18.0), egui::pos2(art.right(), art.top() + 84.0));
            p.rect_filled(Rect::from_min_max(art.min, egui::pos2(art.right(), band.top())), egui::CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 }, Color32::from_black_alpha(165));
            gradient(&p, band, Color32::from_black_alpha(165), Color32::TRANSPARENT);
        }
        p.text(art.min + egui::vec2(PAD, 14.0), egui::Align2::LEFT_TOP, text, egui::FontId::proportional(21.0), *color);
    }
    let round_button = |ui: &mut egui::Ui, x: f32, glyph: &str, id: &str| {
        let r = Rect::from_center_size(egui::pos2(x, rect.top() + 28.0), egui::vec2(30.0, 30.0));
        let resp = ui.interact(r, ui.id().with(id), egui::Sense::click());
        ui.painter().circle_filled(r.center(), 15.0, if resp.hovered() { theme::INK_4 } else { Color32::from_black_alpha(170) });
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(15.0), theme::PAPER);
        theme::focus_ring(ui, &resp, r, 15.0);
        resp
    };
    if let (Art::Photo(_, credit), Some(Ok(_))) = (&h.art, &photo) {
        let resp = round_button(ui, rect.right() - 66.0, theme::icon::CAMERA, "autor-zdjecia").on_hover_ui(|ui| {
            ui.set_max_width(300.0);
            if let Some(c) = credit.caption {
                ui.add(egui::Label::new(c).wrap());
            }
            ui.add(egui::Label::new(RichText::new(credit.line()).small().color(theme::paper_2())).wrap());
        });
        if let (true, Some(page)) = (resp.clicked(), &credit.page) {
            ctx.open_url(egui::OpenUrl::new_tab(page));
        }
    }
    round_button(ui, rect.right() - 29.0, theme::icon::X, "zamknij").on_hover_text(tr("Zamknij (Esc)")).clicked()
}

/* ── taśma lotu ───────────────────────────────────────────────────────── */

/// Profil lotu policzony z trajektorii: położenie 0..1 na osi wydarzeń i wysokość 0..1
/// (logarytm odległości od powierzchni Ziemi, bo loty sięgają od 200 km do miliardów km).
pub fn profile(m: &Mission, dist_m: impl Fn(f64) -> Option<f64>) -> Vec<(f32, f32)> {
    let ev = &m.events;
    if ev.len() < 2 {
        return Vec::new();
    }
    let ground = bodies::get(EARTH).radius;
    // na orbicie okołoziemskiej między odległymi wydarzeniami liczy się średnia wysokość, nie przypadkowy punkt elipsy
    let mean = match &m.traj {
        crate::missions::TrajSpec::Orbit { body, peri_km, apo_km, .. } if body == "earth" => Some((peri_km + apo_km) * 500.0),
        _ => None,
    };
    let per = (220 / (ev.len() - 1)).clamp(6, 60);
    let mut raw: Vec<(f32, f64)> = Vec::new();
    for (k, w) in ev.windows(2).enumerate() {
        let gap = w[1].jd - w[0].jd;
        for n in 0..per + usize::from(k + 2 == ev.len()) {
            let f = n as f64 / per as f64;
            let alt = match mean {
                Some(a) if gap > 0.2 && n > 0 && n < per => Some(a),
                _ => dist_m(w[0].jd + gap * f).map(|d| (d - ground).max(0.0)),
            };
            if let Some(a) = alt {
                raw.push(((k as f32 + f as f32) / (ev.len() - 1) as f32, (1.0 + a / 20_000.0).ln()));
            }
        }
    }
    let top = raw.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-6);
    raw.into_iter().map(|(x, y)| (x, (y / top) as f32)).collect()
}

/// Cały lot jako profil wysokości: każde wydarzenie to równy krok, przebyta część jest złota.
/// Zwraca chwilę klikniętego wydarzenia.
pub fn ribbon(ui: &mut egui::Ui, m: &Mission, jd: f64, shape: &[(f32, f32)]) -> Option<f64> {
    let ev = &m.events;
    if ev.len() < 2 {
        return None;
    }
    const HIGH: f32 = 72.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HIGH + 34.0), egui::Sense::click());
    let p = ui.painter();
    let gold = Thing::Mission.color();
    let (x0, x1, base) = (rect.left() + 5.0, rect.right() - 5.0, rect.top() + HIGH + 8.0);
    let last = ev.partition_point(|e| e.jd <= jd);
    let steps = (ev.len() - 1) as f32;
    let at = |k: usize| k as f32 / steps;
    let now = if last == 0 {
        0.0
    } else if last == ev.len() {
        1.0
    } else {
        let (a, b) = (&ev[last - 1], &ev[last]);
        (last - 1) as f32 / steps + (((jd - a.jd) / (b.jd - a.jd).max(1e-9)).clamp(0.0, 1.0) as f32) / steps
    };
    let height = |x: f32| -> f32 {
        let k = shape.partition_point(|q| q.0 < x);
        match (k.checked_sub(1).and_then(|j| shape.get(j)), shape.get(k)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(1e-6)),
            (Some(a), None) | (None, Some(a)) => a.1,
            _ => 0.0,
        }
    };
    let pos = |x: f32, y: f32| egui::pos2(x0 + (x1 - x0) * x, base - (HIGH - 6.0) * y);
    // sylwetka: przebyta część wypełniona złotem, reszta tylko zarysem
    let mut line: Vec<(f32, f32)> = shape.to_vec();
    line.push((now, height(now)));
    line.sort_by(|a, b| a.0.total_cmp(&b.0));
    for w in line.windows(2) {
        let past = w[1].0 <= now && last > 0;
        let (a, b) = (pos(w[0].0, w[0].1), pos(w[1].0, w[1].1));
        let (top, low) = if past { (gold.gamma_multiply(0.5), gold.gamma_multiply(0.06)) } else { (Color32::from_white_alpha(20), Color32::from_white_alpha(3)) };
        let mut mesh = epaint::Mesh::default();
        for (q, c) in [(a, top), (b, top), (egui::pos2(b.x, base), low), (egui::pos2(a.x, base), low)] {
            mesh.colored_vertex(q, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        p.line_segment([a, b], Stroke::new(1.6_f32, if past { gold } else { Color32::from_white_alpha(70) }));
    }
    p.line_segment([egui::pos2(x0, base), egui::pos2(x1, base)], Stroke::new(1.0_f32, Color32::from_white_alpha(40)));
    let hover = resp.hover_pos().map(|h| (((h.x - x0) / (x1 - x0) * steps).round().max(0.0) as usize).min(ev.len() - 1));
    for (k, e) in ev.iter().enumerate() {
        let c = pos(at(k), height(at(k)));
        if hover == Some(k) {
            p.line_segment([c, egui::pos2(c.x, base)], Stroke::new(1.0_f32, theme::PAPER));
            p.circle_filled(c, 4.5, theme::PAPER);
        } else {
            p.circle_filled(c, 2.4, if e.jd <= jd { gold } else { theme::PAPER_3 });
        }
    }
    if last > 0 && last < ev.len() {
        let c = pos(now, height(now));
        p.line_segment([c, egui::pos2(c.x, base)], Stroke::new(1.0_f32, gold));
        p.circle_filled(c, 5.0, theme::PAPER);
        p.circle_stroke(c, 8.5, Stroke::new(1.8_f32, gold));
    }
    let small = egui::FontId::proportional(12.0);
    p.text(rect.left_bottom(), egui::Align2::LEFT_BOTTOM, super::fmt_long_date(m.launch_jd), small.clone(), theme::paper_3());
    let end = m.end_jd.map(super::fmt_long_date).unwrap_or_else(|| tr("trwa do dziś").to_string());
    p.text(rect.right_bottom(), egui::Align2::RIGHT_BOTTOM, end, small, theme::paper_3());
    let k = hover?;
    let e = &ev[k];
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui_at_pointer(|ui| {
        ui.label(RichText::new(format!("{}  {}", e.icon(), e.text())).strong());
        ui.label(RichText::new(time::fmt_datetime(e.jd)).small().color(theme::paper_2()));
    });
    resp.clicked().then_some(e.jd)
}

/* ── odczyty, dane, sekcje ────────────────────────────────────────────── */

/// Duże odczyty na żywo, po dwa w rzędzie, rozdzielone cienkimi liniami.
pub fn gauges(ui: &mut egui::Ui, items: &[(String, String)]) {
    let w = ui.available_width() / 2.0;
    for row in items.chunks(2) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w * 2.0, 54.0), egui::Sense::hover());
        let p = ui.painter();
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
        for (k, (label, value)) in row.iter().enumerate() {
            let x = rect.left() + w * k as f32;
            let cell = ui.painter_at(Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w - 6.0, rect.height())));
            cell.text(egui::pos2(x, rect.top() + 8.0), egui::Align2::LEFT_TOP, value, egui::FontId::proportional(20.0), theme::PAPER);
            cell.text(egui::pos2(x, rect.bottom() - 6.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(12.0), theme::paper_3());
        }
    }
}

/// Tytuł części karty.
pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(tr(text)).size(16.5).strong());
    ui.add_space(2.0);
}

/// Dane w dwóch kolumnach: podpis nad wartością. Długa wartość zajmuje cały wiersz.
#[derive(Default)]
pub struct Facts {
    items: Vec<(String, String)>,
}

impl Facts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, label: &str, value: impl Into<String>) -> &mut Self {
        let v = value.into();
        if !v.trim().is_empty() {
            self.items.push((tr(label).to_string(), v));
        }
        self
    }

    pub fn show(&self, ui: &mut egui::Ui) {
        let full = ui.available_width();
        let gap = 14.0;
        let half = (full - gap) / 2.0;
        let font = egui::FontId::proportional(14.5);
        // pole: podpis, wartość złamana do szerokości, czy na cały wiersz
        let cells: Vec<_> = self
            .items
            .iter()
            .map(|(l, v)| {
                let one = ui.painter().layout_no_wrap(v.clone(), font.clone(), theme::PAPER);
                let wide = one.size().x > half;
                let g = ui.painter().layout(v.clone(), font.clone(), theme::PAPER, if wide { full } else { half });
                (l, g, wide)
            })
            .collect();
        let mut k = 0;
        while k < cells.len() {
            let pair = !cells[k].2 && k + 1 < cells.len() && !cells[k + 1].2;
            let row = &cells[k..k + 1 + pair as usize];
            let h = row.iter().map(|c| c.1.size().y).fold(0.0, f32::max) + 24.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(full, h), egui::Sense::hover());
            for (n, (label, g, _)) in row.iter().enumerate() {
                let at = rect.left_top() + egui::vec2((half + gap) * n as f32, 0.0);
                ui.painter().text(at, egui::Align2::LEFT_TOP, *label, egui::FontId::proportional(12.0), theme::paper_3());
                ui.painter().galley(at + egui::vec2(0.0, 16.0), g.clone(), theme::PAPER);
            }
            k += row.len();
        }
    }
}

/// Widoki karty: same napisy, wybrany ma linię pod spodem.
pub fn tabs(ui: &mut egui::Ui, value: &mut u8, items: &[&str]) {
    ui.add_space(8.0);
    let w = ui.available_width() / items.len() as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::hover());
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, Color32::from_white_alpha(28)));
    for (k, name) in items.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + egui::vec2(w * k as f32, 0.0), egui::vec2(w, rect.height()));
        let resp = ui.interact(r, ui.id().with(("widok-karty", k)), egui::Sense::click());
        theme::focus_ring(ui, &resp, r.shrink(2.0), 6.0);
        let on = *value as usize == k;
        let col = if on || resp.hovered() { theme::PAPER } else { theme::paper_2() };
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tr(name), egui::FontId::proportional(15.0), col);
        if on {
            ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left() + 8.0, r.bottom() - 3.0), egui::pos2(r.right() - 8.0, r.bottom())), 1.5, Thing::Mission.color());
        }
        if resp.clicked() {
            *value = k as u8;
        }
    }
    ui.add_space(4.0);
}

/* ── pasek działań ────────────────────────────────────────────────────── */

/// Działanie na dolnym pasku karty: ikona, krótki podpis, objaśnienie, czy włączone.
pub struct Act {
    pub icon: &'static str,
    pub text: &'static str,
    pub hint: &'static str,
    pub on: bool,
}

/// Dolny pasek: pierwsze działanie to główny przycisk, reszta – ikony z podpisami.
/// Zwraca numer klikniętego działania.
pub fn dock(ui: &mut egui::Ui, rect: Rect, acts: &[Act]) -> Option<usize> {
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 18, se: 18 }, theme::INK_2);
    let mut hit = None;
    let small = 70.0;
    let gap = 6.0;
    let inner = rect.shrink2(egui::vec2(14.0, 12.0));
    let side = acts.len().saturating_sub(1) as f32 * (small + gap);
    for (k, a) in acts.iter().enumerate() {
        let r = if k == 0 {
            Rect::from_min_size(inner.min, egui::vec2(inner.width() - side, inner.height()))
        } else {
            Rect::from_min_size(egui::pos2(inner.right() - side + gap + (k - 1) as f32 * (small + gap), inner.top()), egui::vec2(small, inner.height()))
        };
        let resp = ui.interact(r, ui.id().with(("dzialanie", k)), egui::Sense::click());
        theme::focus_ring(ui, &resp, r, 12.0);
        let p = ui.painter_at(r);
        if k == 0 {
            p.rect_filled(r, 12.0, if resp.hovered() { theme::BRASS.lerp_to_gamma(Color32::WHITE, 0.2) } else { theme::BRASS });
            p.text(r.center(), egui::Align2::CENTER_CENTER, format!("{}  {}", a.icon, tr(a.text)), egui::FontId::proportional(15.5), theme::INK_0);
        } else {
            let bg = if a.on { theme::BRASS_DIM } else if resp.hovered() { Color32::from_white_alpha(22) } else { Color32::TRANSPARENT };
            p.rect_filled(r, 12.0, bg);
            let col = if a.on { theme::BRASS } else { theme::PAPER };
            p.text(r.center_top() + egui::vec2(0.0, 7.0), egui::Align2::CENTER_TOP, a.icon, egui::FontId::proportional(19.0), col);
            p.text(r.center_bottom() - egui::vec2(0.0, 5.0), egui::Align2::CENTER_BOTTOM, tr(a.text), egui::FontId::proportional(12.0), if a.on { theme::PAPER } else { theme::paper_2() });
        }
        if resp.on_hover_text(tr(a.hint)).clicked() {
            hit = Some(k);
        }
    }
    hit
}
