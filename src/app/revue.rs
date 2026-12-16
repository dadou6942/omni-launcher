//! Fenêtre « Jeux trouvés » : ce que le scan propose d'importer.

use super::*;

/// Réponse donnée dans la fenêtre.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IssueRevue {
    Continuer,
    Importer,
    Fermer,
}

impl App {
    pub(super) fn fenetre_revue(&mut self, ctx: &egui::Context) {
        let Some(revue) = &mut self.revue else { return };
        let issue = egui::Modal::new(egui::Id::unique("revue"))
            .show(ctx, |ui| {
                ui.set_width(720.0f32.min(ctx.content_rect().width() - 60.0));
                entete(ui, &mut revue.candidats);
                ui.separator();
                let hauteur = (ctx.content_rect().height() - 260.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(hauteur)
                    .auto_shrink([false, true])
                    .show(ui, |ui| lignes(ui, &mut revue.candidats));
                ui.separator();
                pied(ui, &revue.candidats)
            })
            .inner;
        match issue {
            IssueRevue::Continuer => {}
            IssueRevue::Importer => {
                let candidats = self.revue.take().map(|r| r.candidats).unwrap_or_default();
                self.importer_revue(candidats, ctx);
            }
            IssueRevue::Fermer => self.revue = None,
        }
    }
}

fn entete(ui: &mut egui::Ui, candidats: &mut [Candidat]) {
    ui.heading("Jeux trouvés");
    ui.label(
        RichText::new(
            "L'exécutable le plus probable de chaque jeu est pré-coché. \
             Vous pouvez corriger les noms avant d'importer.",
        )
        .color(theme::p().fg_muted),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button("Tout cocher").clicked() {
            scan::cocher_tout(candidats, true);
        }
        if ui.button("Tout décocher").clicked() {
            scan::cocher_tout(candidats, false);
        }
        if ui.button("Uniquement les principaux").clicked() {
            scan::cocher_principaux(candidats);
        }
    });
}

/// Les jeux proposés par groupe, puis les fichiers ignorés dans un volet replié.
fn lignes(ui: &mut egui::Ui, candidats: &mut [Candidat]) {
    let mut groupe_courant = String::new();
    let jeux = candidats.iter_mut().enumerate().filter(|(_, c)| !c.ignore);
    for (i, c) in jeux {
        if c.groupe != groupe_courant {
            groupe_courant = c.groupe.clone();
            ui.add_space(6.0);
            let titre = RichText::new(&c.groupe).strong().color(theme::p().accent);
            ui.label(titre);
        }
        ligne(ui, i, c);
    }
    let ignores = candidats.iter().filter(|c| c.ignore).count();
    if ignores == 0 {
        return;
    }
    ui.add_space(theme::ESPACE_S);
    egui::CollapsingHeader::new(format!("{} ({ignores})", scan::GROUPE_IGNORES))
        .default_open(ignores == candidats.len())
        .show(ui, |ui| {
            let explication = "Désinstalleurs et outils, d'après leur nom, et fichiers \
                               laissés décochés la dernière fois. Cochez ceux qui sont \
                               des jeux.";
            ui.label(RichText::new(explication).color(theme::p().fg_muted));
            let ignores = candidats.iter_mut().enumerate().filter(|(_, c)| c.ignore);
            for (i, c) in ignores {
                ligne(ui, i, c);
            }
        });
}

fn ligne(ui: &mut egui::Ui, index: usize, c: &mut Candidat) {
    let p = theme::p();
    ui.push_id(index, |ui| {
        ui.horizontal(|ui| {
            ui.add_enabled(!c.doublon, egui::Checkbox::new(&mut c.coche, ""));
            ui.add_enabled(
                c.coche,
                egui::TextEdit::singleline(&mut c.nom).desired_width(220.0),
            );
            ui.label(RichText::new(c.fichier()).small().color(p.fg_muted))
                .on_hover_text(c.exe.display().to_string());
            if c.doublon {
                let mention = RichText::new("Déjà dans la bibliothèque");
                ui.label(mention.small().color(p.accent));
            }
        });
    });
}

fn pied(ui: &mut egui::Ui, candidats: &[Candidat]) -> IssueRevue {
    let p = theme::p();
    let n = candidats.iter().filter(|c| c.coche).count();
    ui.horizontal(|ui| {
        let importer = egui::Button::new(
            RichText::new(format!("Importer {}", crate::texte::nb_jeux(n))).color(p.sur_accent()),
        )
        .fill(p.accent);
        if ui.add_enabled(n > 0, importer).clicked() {
            return IssueRevue::Importer;
        }
        if ui.button("Annuler").clicked() {
            return IssueRevue::Fermer;
        }
        IssueRevue::Continuer
    })
    .inner
}
