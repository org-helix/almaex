//! The Helix signature of openhelix.dev: the pixel sunset backdrop, two-tone headlines,
//! and entrances that rise one after another.

use crate::sunset;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Color32, CornerRadius, Mesh, Pos2, Rect, RichText, Stroke, Ui, pos2, vec2,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// The backdrop's opacity and blur, from the settings (f32 bits).
static BACKDROP_OPACITY: AtomicU32 = AtomicU32::new(0);
static BACKDROP_BLUR: AtomicU32 = AtomicU32::new(0);

pub fn set_backdrop(opacity: f32, blur: f32) {
    BACKDROP_OPACITY.store(opacity.to_bits(), Ordering::Relaxed);
    BACKDROP_BLUR.store(blur.to_bits(), Ordering::Relaxed);
}

/// The animated sunset filling `rect` behind a screen, as dim and soft as the settings say.
pub fn backdrop(ui: &Ui, rect: Rect) {
    let opacity = f32::from_bits(BACKDROP_OPACITY.load(Ordering::Relaxed));
    let blur = f32::from_bits(BACKDROP_BLUR.load(Ordering::Relaxed));
    if opacity <= 0.0 {
        return;
    }
    let texture = sunset::texture(ui.ctx(), rect.size(), 8.0, 0.78, 0.2, blur.round() as usize);
    ui.painter().add(
        egui::epaint::RectShape::filled(
            rect,
            CornerRadius::same(16),
            Color32::WHITE.gamma_multiply(opacity),
        )
        .with_texture(
            texture.id(),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        ),
    );
}

/// Liquid filling `rect` (rounded by `r`) up to `level` (0 → 1), its surface a wave of
/// height `amp` moving with the time `t`, and a lit crest of `crest` along it.
pub fn liquid(
    rect: Rect,
    r: f32,
    level: f32,
    t: f32,
    amp: f32,
    color: Color32,
    crest: Color32,
) -> egui::Shape {
    if level <= 0.0 {
        return egui::Shape::Noop;
    }
    // At 1 the wave is wholly above the top; at 0 wholly below the bottom.
    let surface = rect.bottom() - level * (rect.height() + 2.0 * amp) + amp;
    let mut mesh = Mesh::default();
    let mut line = Vec::new();
    let mut x = rect.left();
    while x <= rect.right() {
        let d = (x - rect.left()).min(rect.right() - x);
        let corner = if d < r {
            r - (r * r - (r - d).powi(2)).max(0.0).sqrt()
        } else {
            0.0
        };
        let u = x - rect.left();
        let wave =
            surface + amp * (0.6 * (u * 0.09 + t * 3.0).sin() + 0.4 * (u * 0.17 - t * 2.1).sin());
        let top = wave.max(rect.top() + corner);
        if wave >= rect.top() + corner {
            line.push(pos2(x, top));
        }
        let bottom = (rect.bottom() - corner).max(top);
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, top), color);
        mesh.colored_vertex(pos2(x, bottom), color);
        if i > 0 {
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i + 1, i);
        }
        x += if x + 2.0 > rect.right() && x < rect.right() {
            rect.right() - x
        } else {
            2.0
        };
    }
    let mut shapes = vec![egui::Shape::mesh(mesh)];
    if crest.a() > 0 && line.len() > 1 {
        shapes.push(egui::Shape::line(line, Stroke::new(1.5, crest)));
    }
    egui::Shape::Vec(shapes)
}

/// The launch screen: the app's tile filling with the sunset's colours while the session
/// loads, the name rising under it; once loading ends the tile fills up and it all fades
/// into the app.
#[derive(Default)]
pub struct Splash {
    start: Option<f64>,
    done: Option<f64>,
    gone: bool,
}

impl Splash {
    /// Paints over `rect` while `loading`, and for a short while after.
    pub fn show(&mut self, ctx: &egui::Context, rect: Rect, loading: bool) {
        // At least this long, so it never just flickers; then this long to leave.
        const MIN: f32 = 1.1;
        const OUT: f32 = 0.7;
        if self.gone {
            return;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let anim = crate::motion::enabled();
        let t = (now - start) as f32;
        if !loading && self.done.is_none() && (t >= MIN || !anim) {
            self.done = Some(now);
        }
        let out = match self.done {
            Some(d) if anim => ((now - d) as f32 / OUT).clamp(0.0, 1.0),
            Some(_) => 1.0,
            None => 0.0,
        };
        if out >= 1.0 {
            self.gone = true;
            return;
        }
        if anim {
            ctx.request_repaint();
        }
        let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
        let intro = |delay: f32| if anim { ease((t - delay) / 0.5) } else { 1.0 };
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("splash"),
        ));
        let fade = 1.0 - ease((out - 0.35) / 0.65);
        p.rect_filled(rect, 0.0, pal().canvas.gamma_multiply(fade));

        // The tile, growing in, the sunset's colours rising in it like water.
        let centre = rect.center() - vec2(0.0, 36.0);
        let grow = 0.85 + 0.15 * intro(0.0) + 0.1 * ease(out);
        let side = 112.0 * grow;
        let tile = Rect::from_center_size(centre, vec2(side, side));
        let r = 28.0 * grow;
        let a = intro(0.0) * fade;
        let sky = sunset::Colors::of(theme::tint()).sky;
        let [night, red, blush] =
            [sky[0], sky[4], sky[5]].map(|[r, g, b]| Color32::from_rgb(r, g, b));
        p.rect_filled(tile, CornerRadius::same(r as u8), night.gamma_multiply(a));
        let waiting = 0.18 + 0.47 * (1.0 - (-t * 1.1).exp());
        let level = waiting + (1.06 - waiting) * ease(out / 0.5);
        let wt = if anim { t } else { 0.0 };
        p.add(liquid(
            tile,
            r,
            level + 0.06,
            wt * 0.9 + 1.7,
            5.0 * grow,
            blush.gamma_multiply(0.5 * a),
            Color32::TRANSPARENT,
        ));
        p.add(liquid(
            tile,
            r,
            level,
            wt,
            5.0 * grow,
            red.gamma_multiply(a),
            blush.gamma_multiply(0.8 * a),
        ));
        let b = intro(0.15) * fade;
        p.text(
            centre + vec2(0.0, 8.0 * (1.0 - intro(0.15))),
            egui::Align2::CENTER_CENTER,
            lucide_icons::Icon::BookOpen.unicode(),
            egui::FontId::new(50.0 * grow, theme::icons()),
            AMBER.gamma_multiply(b),
        );

        // The name in two tones, rising after the tile.
        let w = intro(0.3) * fade;
        let font = egui::FontId::new(30.0, theme::display());
        let lead = p.layout_no_wrap("Alma".into(), font.clone(), pal().text.gamma_multiply(w));
        let accent = p.layout_no_wrap("ex".into(), font, theme::ink_of("accent").gamma_multiply(w));
        let y = tile.bottom() + 22.0 + 10.0 * (1.0 - intro(0.3));
        let x = centre.x - (lead.size().x + accent.size().x) / 2.0;
        let lead_w = lead.size().x;
        p.galley(pos2(x, y), lead, Color32::PLACEHOLDER);
        p.galley(pos2(x + lead_w, y), accent, Color32::PLACEHOLDER);

        // Said only if the server is slow to answer.
        if loading && t > 0.8 {
            let dots = if anim { (t * 2.5) as usize % 4 } else { 3 };
            p.text(
                pos2(centre.x, y + 56.0),
                egui::Align2::CENTER_CENTER,
                format!(
                    "{}{}",
                    crate::i18n::tr("Connexion à votre serveur", "Reaching your server"),
                    ".".repeat(dots)
                ),
                egui::FontId::new(13.0, theme::medium()),
                pal().muted.gamma_multiply(intro(0.8) * fade),
            );
        }
    }
}

pub const AMBER: Color32 = Color32::from_rgb(0xFA, 0xF6, 0xED);
pub const AMBER_MUTED: Color32 = Color32::from_rgba_unmultiplied_const(0xFA, 0xF6, 0xED, 178);

/// `text` painted up from `at` (its left-bottom corner), each character that changes rolling
/// in from below while the old one leaves upward. Returns where it was painted.
pub fn rolling_text(
    ui: &Ui,
    painter: &egui::Painter,
    id: egui::Id,
    at: Pos2,
    text: &str,
    font: egui::FontId,
    color: Color32,
) -> Rect {
    const SECS: f64 = 0.32;
    let now = ui.input(|i| i.time);
    // Per character: the one leaving, the one shown, when it changed ('\0': nothing yet).
    let mut slots: Vec<(char, char, f64)> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    slots.resize(text.chars().count(), ('\0', '\0', 0.0));
    let glyph = |c: char| painter.layout_no_wrap(c.to_string(), font.clone(), color);
    let galleys: Vec<_> = text.chars().map(glyph).collect();
    let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let w: f32 = galleys.iter().map(|g| g.size().x).sum();
    let rect = Rect::from_min_size(at - vec2(0.0, h), vec2(w, h));
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let mut x = rect.left();
    let mut moving = false;
    for ((c, g), slot) in text.chars().zip(galleys).zip(slots.iter_mut()) {
        if slot.1 == '\0' || !crate::motion::enabled() {
            *slot = (c, c, 0.0);
        } else if slot.1 != c {
            *slot = (slot.1, c, now);
        }
        let p = if slot.0 == slot.1 {
            1.0
        } else {
            ((now - slot.2) / SECS).clamp(0.0, 1.0) as f32
        };
        let e = 1.0 - (1.0 - p).powi(3);
        moving |= p < 1.0;
        let mut q = clip.clone();
        q.set_opacity(e);
        q.galley(pos2(x, rect.top() + (1.0 - e) * h * 0.7), g.clone(), color);
        if p < 1.0 {
            q.set_opacity(1.0 - e);
            q.galley(pos2(x, rect.top() - e * h * 0.7), glyph(slot.0), color);
        }
        x += g.size().x;
    }
    ui.data_mut(|d| d.insert_temp(id, slots));
    if moving {
        ui.ctx().request_repaint();
    }
    rect
}

/// "Lead accent." in two tones, like the site's headlines.
pub fn two_tone(ui: &mut Ui, lead: &str, accent: &str, size: f32) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = size * 0.25;
        ui.label(
            RichText::new(lead)
                .family(theme::display())
                .size(size)
                .color(pal().text)
                .extra_letter_spacing(-size * 0.02),
        );
        ui.label(
            RichText::new(accent)
                .family(theme::display())
                .size(size)
                .color(theme::ink_of("accent"))
                .extra_letter_spacing(-size * 0.02),
        );
    });
}

/// The top of a section: eyebrow and headline on the left, the focus timer on the right (the
/// same one in every section, so it can be followed anywhere).
pub fn section_hero(ui: &mut Ui, eyebrow: &str, lead: &str, accent: &str) {
    let show = rise(ui, egui::Id::unique(("hero", eyebrow)), 0.0);
    ui.scope(|ui| {
        ui.multiply_opacity(show);
        ui.horizontal(|ui| {
            let width = ui.available_width();
            let card = vec2((width * 0.34).clamp(220.0, 360.0), 96.0);
            ui.allocate_ui_with_layout(
                vec2(width - card.x - 16.0, card.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add_space(14.0 + 8.0 * (1.0 - show));
                    ui.label(theme::eyebrow(eyebrow));
                    two_tone(ui, lead, accent, 28.0);
                },
            );
            // Pushed to the right edge.
            ui.add_space((ui.available_width() - card.x).max(0.0));
            crate::focus::card(ui, card);
        });
    });
    ui.add_space(12.0);
}

/// 0 → 1 as an element rises into view after `delay` seconds (the site's `ds-rise`), from the
/// first frame it is shown; 1 at once when animations are off.
pub fn rise(ui: &Ui, id: egui::Id, delay: f32) -> f32 {
    if !crate::motion::enabled() {
        return 1.0;
    }
    let now = ui.input(|i| i.time);
    let frame = ui.ctx().cumulative_frame_nr();
    // Restarts when the element hasn't been shown for a frame (a section opened again).
    let (start, last) = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || (now, frame)));
    let start = if frame > last + 1 { now } else { start };
    ui.data_mut(|d| d.insert_temp(id, (start, frame)));
    let p = (((now - start) as f32 - delay) / 0.5).clamp(0.0, 1.0);
    if p < 1.0 {
        ui.ctx().request_repaint();
    }
    1.0 - (1.0 - p).powi(3)
}
