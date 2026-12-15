//! Rodzaje rzeczy w programie. Każdy rodzaj ma jedną ikonę, jedną barwę i jedną nazwę – te same
//! na górnym pasku, w lewym panelu, na mapie, w wyszukiwarce i w szczegółach.

use eframe::egui::{self, Color32, RichText};

use super::theme;
use crate::app::{App, Selection, Tab};
use crate::astro::bodies::{self, Kind as BKind};
use crate::i18n::tr;
use crate::missions;
use crate::sats::ObjType;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Mission,
    Satellite,
    Launch,
    Body,
    /// Statek z archiwum: karta z danymi, bez trasy 3D.
    Archive,
}

impl Thing {
    pub fn icon(self) -> &'static str {
        match self {
            Thing::Mission => theme::icon::PATH,
            Thing::Satellite => theme::icon::BROADCAST,
            Thing::Launch => theme::icon::ROCKET_LAUNCH,
            Thing::Body => theme::icon::PLANET,
            Thing::Archive => theme::icon::ARCHIVE,
        }
    }

    /// Barwa liniowa 0–1 (scena 3D).
    pub const fn rgb(self) -> [f32; 3] {
        match self {
            Thing::Mission => [1.0, 0.79, 0.38],
            Thing::Satellite => [0.45, 0.95, 0.75],
            Thing::Launch => [1.0, 0.55, 0.48],
            Thing::Body => [0.77, 0.73, 1.0],
            Thing::Archive => [0.72, 0.75, 0.8],
        }
    }

    pub fn color(self) -> Color32 {
        let c = self.rgb();
        Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
    }

    /// Nazwa pojedynczej rzeczy (wyszukiwarka, podpowiedzi na mapie).
    pub fn name(self) -> &'static str {
        tr(match self {
            Thing::Mission => "Misja",
            Thing::Satellite => "Satelita",
            Thing::Launch => "Start rakiety",
            Thing::Body => "Ciało niebieskie",
            Thing::Archive => "Statek z archiwum",
        })
    }
}

/// Działy programu: (zakładka, rodzaj, nazwa, podpowiedź). Kolejność = klawisze 1–4.
pub const SECTIONS: [(Tab, Thing, &str, &str); 4] = [
    (Tab::Missions, Thing::Mission, "Misje", "Loty, które odtworzysz w 3D od startu do końca (1)"),
    (Tab::Satellites, Thing::Satellite, "Satelity", "Wszystko, co krąży wokół Ziemi w wybranej chwili (2)"),
    (Tab::Launches, Thing::Launch, "Starty", "Nadchodzące i dawne starty rakiet (3)"),
    (Tab::Bodies, Thing::Body, "Ciała niebieskie", "Planety, księżyce, planetoidy i komety (4)"),
];

/// Czym jest zaznaczona rzecz – nagłówek prawego panelu.
pub fn of_selection(app: &App) -> Option<(Thing, &'static str)> {
    Some(match app.selection {
        Selection::None => return None,
        Selection::Mission(i) => (Thing::Mission, missions::db().missions[i].kind.single()),
        Selection::Sat(n) => {
            let name = match app.sats.current().find(n).map(|o| o.kind) {
                Some(ObjType::RocketBody) => "Człon rakiety na orbicie",
                Some(ObjType::Debris) => "Odłamek na orbicie",
                Some(ObjType::Unknown) => "Nierozpoznany obiekt na orbicie",
                _ => "Satelita",
            };
            (Thing::Satellite, tr(name))
        }
        Selection::Body(b) => {
            let name = match bodies::get(b).kind {
                BKind::Star => "Gwiazda",
                BKind::Planet => "Planeta",
                BKind::Dwarf => "Planeta karłowata",
                BKind::Moon => "Księżyc planety",
                BKind::Small => "Planetoida lub kometa",
                BKind::Point => "Punkt libracyjny",
            };
            (Thing::Body, tr(name))
        }
        Selection::Craft(_) => (Thing::Archive, Thing::Archive.name()),
        Selection::Launch(_) => (Thing::Launch, Thing::Launch.name()),
    })
}

/// Przełącznik widoków w panelu: równe pola w jednej ramce. Zwraca `true` po zmianie.
pub fn segments(ui: &mut egui::Ui, value: &mut u8, items: &[String]) -> bool {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10.0, Color32::from_white_alpha(10));
    let w = rect.width() / items.len().max(1) as f32;
    let mut changed = false;
    for (k, text) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(rect.min + egui::vec2(w * k as f32, 0.0), egui::vec2(w, rect.height())).shrink(3.0);
        let resp = ui.interact(r, ui.id().with(("segment", items.len(), k)), egui::Sense::click());
        theme::focus_ring(ui, &resp, r, 8.0);
        let on = *value as usize == k;
        if on {
            ui.painter().rect_filled(r, 8.0, theme::BRASS_DIM);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 8.0, Color32::from_white_alpha(14));
        }
        let col = if on { theme::PAPER } else { theme::paper_2() };
        ui.painter_at(r).text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), col);
        if resp.clicked() && !on {
            *value = k as u8;
            changed = true;
        }
    }
    changed
}

/// Nagłówek działu: ikona i barwa rodzaju, nazwa, jedno zdanie o tym, co tu jest. `true` – zamknij.
pub fn panel_header(ui: &mut egui::Ui, thing: Thing, title: &str, lead: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(thing.icon()).size(22.0).color(thing.color()));
        ui.label(RichText::new(tr(title)).size(20.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(theme::SCROLL_GUTTER);
            close = ui.small_button(theme::icon::X).on_hover_text(tr("Zamknij panel")).clicked();
        });
    });
    ui.add(egui::Label::new(RichText::new(tr(lead)).size(12.5).color(theme::paper_2())).wrap());
    ui.add_space(4.0);
    close
}
