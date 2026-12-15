//! Spokojny początek odtwarzania: najpierw kamera dolatuje na miejsce (zegar stoi), potem krótkie
//! odliczanie, start w czasie rzeczywistym i dopiero stopniowe przyspieszanie do tempa misji.

use eframe::egui::{self, RichText};

use crate::app::{App, Focus, Selection};
use crate::astro::bodies;
use crate::i18n::tr;
use crate::missions::{self, traj};
use crate::ui::theme;

/// Odliczanie po ustawieniu kamery [s].
const HOLD_S: f64 = 4.0;
/// Czas rzeczywisty tuż po starcie [s].
const LEAD_S: f64 = 8.0;

pub struct Playback {
    /// Odtwarzana misja (`None` – start z katalogu satelitów).
    pub mission: Option<usize>,
    title: String,
    /// Ile jeszcze odliczać do ruszenia zegara [s].
    hold: f64,
    /// Czas od ruszenia zegara [s].
    t: f64,
    /// Docelowe tempo.
    target: f64,
    pub started: bool,
    /// Tempo ustawione ostatnio przez odtwarzanie; inne oznacza, że zmienił je użytkownik.
    last_rate: f64,
    /// Widok rakiety z bliska: odległość kamery [m].
    close: Option<f64>,
}

/// Tempo po `t` sekundach od ruszenia zegara: ×1, potem płynnie (logarytmicznie) do docelowego.
pub fn ramp(t: f64, target: f64) -> f64 {
    let len = 6.0 + 4.5 * target.max(1.0).log10();
    let x = ((t - LEAD_S) / len).clamp(0.0, 1.0);
    (target.max(1.0).ln() * x * x * (3.0 - 2.0 * x)).exp()
}

impl App {
    /// Ustawia zegar na `jd`, zatrzymuje go i po odliczaniu rusza łagodnie do tempa `target`.
    pub fn begin_playback(&mut self, mission: Option<usize>, title: String, jd: f64, target: f64, close: Option<f64>) {
        self.clock.jd = jd;
        self.clock.rate = 1.0;
        self.clock.playing = false;
        self.playback = Some(Playback { mission, title, hold: HOLD_S, t: 0.0, target, started: false, last_rate: 1.0, close });
    }

    /// Kamera nad miejscem startu: z góry i lekko z boku, a w widoku z bliska – przy rakiecie.
    pub fn aim_at_launch(&mut self, i: usize) {
        let Some(close) = self.playback.as_ref().filter(|p| p.mission == Some(i)).map(|p| p.close) else { return };
        let jd = self.clock.jd;
        let Some((p, _)) = self.mission_position(i, jd) else { return };
        let near = traj::nearest_body(p, jd);
        let up = (p - bodies::position(near, jd)).normalize_or(glam::DVec3::Z);
        let south = (-glam::DVec3::Z - up * (-glam::DVec3::Z).dot(up)).normalize_or(glam::DVec3::X);
        let (dist, lift) = match close {
            Some(d) => (d, 0.35),
            None => (4.0e6, 0.8),
        };
        let dir = (up * lift + south * (1.0f64 - lift * lift).sqrt()).normalize();
        self.set_focus(Focus::Mission(i), Some(dist));
        self.cam.turn_to(dir.y.atan2(dir.x), dir.z.clamp(-1.0, 1.0).asin());
    }

    /// Krok odtwarzania (raz na klatkę, przed zegarem).
    pub fn tick_playback(&mut self, dt: f64) {
        let waiting = self.pending_focus.is_some() || self.cam.animating();
        let Some(p) = &mut self.playback else { return };
        if p.mission.is_some_and(|i| self.selection != Selection::Mission(i)) {
            self.playback = None;
            return;
        }
        if !p.started {
            // odtwarzanie ręczne (spacja, przycisk) zaczyna od razu
            if !waiting {
                p.hold -= dt;
            }
            if p.hold <= 0.0 || self.clock.playing {
                p.started = true;
                self.clock.playing = true;
                self.clock.rate = 1.0;
            }
            return;
        }
        if (self.clock.rate - p.last_rate).abs() > 1e-6 * p.last_rate {
            self.playback = None; // użytkownik ustawił własne tempo
            return;
        }
        if self.clock.playing {
            p.t += dt;
            p.last_rate = ramp(p.t, p.target);
            self.clock.rate = p.last_rate;
            if p.last_rate >= p.target {
                self.playback = None;
            }
        }
    }

    /// Odliczanie nad osią czasu, na środku wolnej części widoku.
    pub fn playback_ui(&mut self, ctx: &egui::Context) {
        let Some(p) = self.playback.as_ref().filter(|p| !p.started) else { return };
        let waiting = self.pending_focus.is_some() || self.cam.animating();
        let (title, hold) = (p.title.clone(), p.hold);
        let free = crate::ui::free_rect(self, ctx);
        let (mut go, mut stop) = (false, false);
        egui::Area::new(egui::Id::new("odliczanie")).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(free.center_bottom() - egui::vec2(0.0, 18.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            theme::glass().inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new(title).size(17.0).strong());
                let text = if waiting { tr("Kamera leci na miejsce startu…").to_string() } else { tf!("Start za {} s", hold.ceil().max(1.0)) };
                ui.label(RichText::new(text).color(theme::paper_2()));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    go = ui.add(theme::primary("Zacznij teraz")).clicked();
                    stop = ui.button(tr("Nie odtwarzaj")).clicked();
                });
            });
        });
        if go {
            self.clock.playing = true;
        }
        if stop {
            self.playback = None;
            self.director = false;
        }
        ctx.request_repaint();
    }
}

/// Tytuł odliczania: „Apollo 11, 16 lipca 1969”.
pub fn title(i: usize) -> String {
    let m = &missions::db().missions[i];
    format!("{}, {}", m.name, crate::ui::fmt_long_date(m.launch_jd))
}

#[cfg(test)]
mod tests {
    use super::ramp;

    #[test]
    fn ramp_starts_slow_and_reaches_target() {
        for target in [5.0, 60.0, 3_600.0, 2_592_000.0] {
            assert_eq!(ramp(0.0, target), 1.0);
            assert_eq!(ramp(8.0, target), 1.0);
            assert!((ramp(60.0, target) / target - 1.0).abs() < 1e-9);
            let mut prev = 0.0;
            for k in 0..600 {
                let r = ramp(k as f64 * 0.1, target);
                assert!(r >= prev);
                prev = r;
            }
        }
    }
}
