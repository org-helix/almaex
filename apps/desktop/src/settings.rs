//! Settings: the account and its server, the profile, appearance, language, animations,
//! signing out.

use crate::api::{self, Pending};
use crate::app::Env;
use crate::i18n::{self, Lang, tr};
use crate::model::User;
use crate::motion;
use crate::onboarding::{Arrival, Outcome};
use crate::theme::{self, pal};
use crate::ui;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct SettingsPage {
    profile: Option<Arrival>,
    password: crate::admin::PasswordCard,
    admin: crate::admin::AdminCard,
    refresh: Option<Pending<User>>,
}

impl SettingsPage {
    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let ctx = ui.ctx().clone();
        if let Some(result) = self.refresh.as_ref().and_then(Pending::poll) {
            self.refresh = None;
            if let Ok(user) = result {
                *env.user = user;
            }
        }
        if let Some(arrival) = &mut self.profile {
            if theme::ghost_button(ui, tr("← Réglages", "← Settings")).clicked() {
                self.profile = None;
                return;
            }
            if let Some(Outcome::Profile(user)) = arrival.show(ui, Some(env.client)) {
                *env.user = user;
                self.profile = None;
            }
            return;
        }

        let c = pal();
        egui::ScrollArea::vertical()
            .id_salt("settings")
            .show(ui, |ui| {
                crate::brand::section_hero(
                    ui,
                    tr("Réglages", "Settings"),
                    tr("Votre espace,", "Your space,"),
                    tr("vos données.", "your data."),
                );
                ui.set_max_width(640.0);
                ui::card(ui, |ui| {
                    ui.label(theme::eyebrow(tr("Compte", "Account")));
                    ui.label(theme::title(&env.user.name));
                    ui.label(theme::muted(&env.user.email));
                    ui.label(
                        theme::muted(format!(
                            "{} : {}",
                            tr("Serveur", "Server"),
                            env.client.server
                        ))
                        .size(12.0),
                    );
                    ui.add_space(6.0);
                    if theme::ghost_button(ui, tr("Modifier mon profil", "Edit my profile"))
                        .clicked()
                    {
                        self.profile = Some(Arrival::profile(env.user.profile.clone()));
                    }
                });
                ui.add_space(12.0);
                if env.user.is_admin {
                    self.admin.show(ui, env.client);
                    ui.add_space(12.0);
                }
                self.password.show(ui, env.client);
                ui.add_space(12.0);
                ui::card(ui, |ui| appearance(ui, env));
                ui.add_space(12.0);
                if theme::ghost_button(
                    ui,
                    RichText::new(tr("Se déconnecter", "Sign out")).color(c.error),
                )
                .clicked()
                {
                    *env.signed_out = true;
                }
                ui.add_space(24.0);
                ui.label(
                    theme::muted(format!("almaex {} · GPL-3.0", env!("CARGO_PKG_VERSION")))
                        .size(12.0),
                );
                ui.add_space(8.0);
                env.updates.settings_row(ui);
                ui.checkbox(
                    &mut env.settings.check_updates,
                    tr(
                        "Rechercher les mises à jour au lancement (GitHub)",
                        "Check for updates at launch (GitHub)",
                    ),
                );
            });
        if self.refresh.is_none() && env.user.profile.is_none() {
            let c = env.client.clone();
            self.refresh = Some(api::spawn(&ctx, move || c.get("/api/me")));
        }
    }
}

/// One setting per line, its name on the left and its control on the right, as in a system's
/// settings. Controls are laid out from the right: their choices are listed last first.
fn appearance(ui: &mut egui::Ui, env: &mut Env) {
    let ctx = ui.ctx().clone();
    ui.label(theme::eyebrow(tr("Apparence", "Appearance")));

    let mut dark = env.settings.dark;
    setting(ui, tr("Mode", "Mode"), |ui| {
        ui::segmented(
            ui,
            &mut dark,
            &[(false, tr("Clair", "Light")), (true, tr("Sombre", "Dark"))],
        );
    });
    if dark != env.settings.dark {
        env.settings.dark = dark;
        theme::apply(&ctx, dark);
    }

    ui.separator();
    let name = format!(
        "{} · {}",
        tr("Couleur", "Colour"),
        env.settings.tint.label()
    );
    setting(ui, &name, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for tint in theme::Tint::ALL.into_iter().rev() {
            if swatch(ui, tint, env.settings.tint == tint).clicked() {
                env.settings.tint = tint;
                theme::set_tint(&ctx, tint);
            }
        }
    });

    ui.separator();
    let mut lang = env.settings.lang;
    setting(ui, tr("Langue", "Language"), |ui| {
        let options = [Lang::En, Lang::Fr].map(|l| (l, l.native_name()));
        ui::segmented(ui, &mut lang, &options);
    });
    if lang != env.settings.lang {
        env.settings.lang = lang;
        i18n::set_lang(lang);
    }

    ui.separator();
    let mut moving = env.settings.motion;
    setting(ui, tr("Animations", "Animations"), |ui| {
        ui::segmented(
            ui,
            &mut moving,
            &[
                (Some(false), tr("Non", "Off")),
                (Some(true), tr("Oui", "On")),
                (None, tr("Système", "System")),
            ],
        );
    });
    if moving != env.settings.motion {
        env.settings.motion = moving;
        motion::set_enabled(&ctx, moving.unwrap_or_else(motion::system_allows_motion));
    }

    ui.separator();
    setting(ui, tr("Opacité du fond", "Backdrop opacity"), |ui| {
        ui.add(
            egui::Slider::new(&mut env.settings.backdrop_opacity, 0.0..=1.0)
                .custom_formatter(|v, _| format!("{:.0} %", v * 100.0)),
        );
    });
    ui.separator();
    setting(ui, tr("Flou du fond", "Backdrop blur"), |ui| {
        ui.add(
            egui::Slider::new(&mut env.settings.backdrop_blur, 0.0..=6.0)
                .step_by(1.0)
                .integer(),
        );
    });
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 120.0),
        egui::Sense::hover(),
    );
    crate::brand::backdrop(ui, rect);
}

fn setting(ui: &mut egui::Ui, name: &str, control: impl FnOnce(&mut egui::Ui)) {
    egui::Sides::new().height(44.0).show(
        ui,
        |ui| ui.label(RichText::new(name).color(pal().text)),
        control,
    );
}

/// A colour theme as a dot, ringed when chosen; its name on hover and for screen readers.
fn swatch(ui: &mut egui::Ui, tint: theme::Tint, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(26.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, tint.label())
    });
    let c = pal();
    ui.painter()
        .circle_filled(rect.center(), 8.0, tint.swatch(c.dark));
    if selected || response.hovered() || response.has_focus() {
        let color = if selected { c.text } else { c.muted };
        ui.painter()
            .circle_stroke(rect.center(), 12.0, egui::Stroke::new(1.5, color));
    }
    response.on_hover_text(tint.label())
}
