//! Petits composants d'interface partagés par les écrans du bureau.

use super::*;

pub(super) fn titre_section(ui: &mut egui::Ui, texte: &str) {
    ui.label(
        RichText::new(texte)
            .size(theme::POLICE_SECTION)
            .family(theme::gras()),
    );
    ui.add_space(theme::ESPACE_S);
}

/// Petite étiquette arrondie cliquable (filtres, tags).
pub(super) fn puce(ui: &mut egui::Ui, texte: &str, actif: bool) -> egui::Response {
    let p = theme::p();
    let (fond, encre) = if actif {
        (p.accent, p.sur_accent())
    } else {
        (p.bg_btn, p.fg)
    };
    ui.add(
        egui::Button::new(RichText::new(texte).color(encre))
            .fill(fond)
            .min_size(Vec2::new(0.0, theme::HAUTEUR_PUCE))
            .corner_radius(CornerRadius::same((theme::HAUTEUR_PUCE / 2.0) as u8)),
    )
}

pub(super) fn carte(ui: &mut egui::Ui, titre: &str, contenu: impl FnOnce(&mut egui::Ui)) {
    let p = theme::p();
    egui::Frame::new()
        .fill(p.bg_menu)
        .corner_radius(CornerRadius::same(theme::RAYON_L))
        .inner_margin(egui::Margin::same(theme::ESPACE_L as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(
                    RichText::new(titre)
                        .size(theme::POLICE_CARTE)
                        .family(theme::gras()),
                );
                ui.add_space(4.0);
                contenu(ui);
            });
        });
    ui.add_space(14.0);
}

/// Texte sur une seule ligne, terminé par « … » s'il dépasse `largeur`.
/// `couper_partout` autorise la coupure au milieu d'un mot.
pub(super) fn ligne_tronquee(
    texte: String,
    police: FontId,
    couleur: Color32,
    largeur: f32,
    couper_partout: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple_singleline(texte, police, couleur);
    job.wrap.max_width = largeur;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = couper_partout;
    job.wrap.overflow_character = Some('…');
    job
}

/// Champ « Nouvelle collection » et son bouton. Rend le nom à ajouter, une
/// fois validé par Entrée ou par le bouton.
pub(super) fn nouvelle_collection(ui: &mut egui::Ui, saisie: &mut String) -> Option<String> {
    ui.label(RichText::new("Nouvelle collection").strong());
    let mut ajouter = false;
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(saisie)
                .hint_text("Coop, Rétro, À finir…")
                .desired_width(theme::LARGEUR_CHAMP_COLLECTION),
        );
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ajouter = true;
            r.request_focus();
        }
        if ui
            .add_enabled(!saisie.trim().is_empty(), egui::Button::new("Ajouter"))
            .clicked()
        {
            ajouter = true;
        }
    });
    (ajouter && !saisie.trim().is_empty()).then(|| std::mem::take(saisie))
}
