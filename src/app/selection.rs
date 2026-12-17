//! Plusieurs jeux sélectionnés ensemble, pour leur donner un statut ou une
//! collection d'un coup : Ctrl+clic et Maj+clic au bureau, « Ajouter à la
//! sélection » dans les options d'un jeu en plein écran.

use super::*;
use dialogues::Issue;

impl App {
    /// Jeux sélectionnés ensemble qui sont encore dans la bibliothèque.
    pub(super) fn groupe(&self) -> Vec<u64> {
        self.selectionnes
            .iter()
            .copied()
            .filter(|&id| self.bib.jeu(id).is_some())
            .collect()
    }

    /// Jeu à mettre en évidence : ceux de la sélection s'il y en a, sinon le
    /// jeu choisi d'un clic.
    pub(super) fn est_selectionne(&self, id: u64) -> bool {
        if self.selectionnes.is_empty() {
            self.selection == Some(id)
        } else {
            self.selectionnes.contains(&id)
        }
    }

    /// Au bureau, une sélection ne vaut que pour les jeux affichés : changer
    /// de recherche, de section ou de filtre la vide. En plein écran, elle se
    /// compose au contraire d'une page à l'autre.
    pub(super) fn suivre_vue_du_groupe(&mut self) {
        if self.mode_tv {
            self.vue_du_groupe = None;
            return;
        }
        let vue = (
            self.section.clone(),
            self.recherche.clone(),
            self.filtre_statut,
        );
        if self.vue_du_groupe.as_ref() == Some(&vue) {
            return;
        }
        if self.vue_du_groupe.is_some() {
            self.selectionnes.clear();
        }
        self.vue_du_groupe = Some(vue);
    }

    pub(super) fn basculer_selection(&mut self, id: u64) {
        // Au bureau, le jeu déjà choisi d'un clic entre dans le lot avec le nouveau.
        if !self.mode_tv
            && self.selectionnes.is_empty()
            && let Some(choisi) = self.selection.filter(|&c| c != id)
        {
            self.selectionnes.push(choisi);
        }
        match self.selectionnes.iter().position(|&x| x == id) {
            Some(i) => {
                self.selectionnes.remove(i);
            }
            None => self.selectionnes.push(id),
        }
        if !self.mode_tv {
            self.selection = Some(id);
        }
    }

    /// Sélectionne les jeux affichés entre le dernier cliqué et celui-ci, à la
    /// place de la plage précédente.
    pub(super) fn etendre_selection(&mut self, id: u64) {
        self.selectionnes = bibliotheque::plage(&self.ids_visibles(), self.selection, id);
        if self.selection.is_none() {
            self.selection = Some(id);
        }
    }

    pub(super) fn statut_selection(&mut self, statut: Statut) {
        let groupe = self.groupe();
        if groupe.is_empty() {
            return;
        }
        self.bib.definir_statut_groupe(&groupe, statut);
        self.sauver();
        self.notifier(format!(
            "{}\u{a0}: {}.",
            crate::texte::nb_jeux(groupe.len()),
            statut.libelle()
        ));
    }

    pub(super) fn basculer_tag_selection(&mut self, tag: &str) {
        let groupe = self.groupe();
        self.bib.basculer_tag_groupe(&groupe, tag);
        self.corriger_section();
        self.sauver();
    }

    pub(super) fn ajouter_tag_selection(&mut self, tag: &str) {
        let groupe = self.groupe();
        self.bib.ajouter_tag_groupe(&groupe, tag);
        self.sauver();
    }

    /// Nombre de jeux sélectionnés, et pour chaque collection combien d'entre
    /// eux y sont rangés.
    pub(super) fn tags_du_groupe(&self) -> (usize, Vec<(String, usize)>) {
        let groupe = self.groupe();
        let tags = self.bib.config.tags().into_iter().map(|(t, _)| {
            let n = self.bib.compte_tag(&groupe, &t);
            (t, n)
        });
        (groupe.len(), tags.collect())
    }

    /// Bandeau au-dessus de la liste tant que des jeux sont sélectionnés.
    pub(super) fn barre_selection(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let n = self.groupe().len();
        if n == 0 {
            return;
        }
        let p = theme::p();
        let marge = egui::Margin::symmetric(theme::ESPACE_XL as i8, theme::ESPACE_S as i8);
        egui::Frame::new()
            .fill(p.bg_menu)
            .inner_margin(marge)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let compte = crate::texte::compte(n, "jeu sélectionné", "jeux sélectionnés");
                    ui.label(RichText::new(compte).strong());
                    ui.menu_button("Statut", |ui| {
                        for s in Statut::TOUS {
                            if ui.button(s.libelle()).clicked() {
                                actions.push(Action::StatutSelection(s));
                                ui.close();
                            }
                        }
                    });
                    if ui.button("🏷  Collections…").clicked() {
                        actions.push(Action::CollectionsSelection);
                    }
                    let vider = ui.button("Tout désélectionner").on_hover_text("Échap");
                    if vider.clicked() {
                        actions.push(Action::ViderSelection);
                    }
                });
            });
    }
}

/// Boîte « Collections » pour tous les jeux sélectionnés : `lot` donne leur
/// nombre et, pour chaque collection, combien y sont rangés.
pub(super) fn dialogue_tags_selection(
    ui: &mut egui::Ui,
    lot: &(usize, Vec<(String, usize)>),
    saisie: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    let (n, tags) = lot;
    if *n == 0 {
        issue.fermer = true;
        return;
    }
    ui.heading("Collections");
    let pour = crate::texte::compte(*n, "jeu sélectionné", "jeux sélectionnés");
    ui.label(RichText::new(format!("Pour {pour}")).color(p.fg_muted));
    ui.add_space(theme::ESPACE_S);
    if !tags.is_empty() {
        ui.label(RichText::new("Collections existantes").strong());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for (t, k) in tags {
                let tous = k == n;
                let (texte, aide) = match k {
                    _ if tous => (format!("{t}  ×"), "Les retirer tous de cette collection"),
                    0 => (format!("+ {t}"), "Les y ranger tous"),
                    k => (format!("+ {t}  ·  {k} sur {n}"), "Les y ranger tous"),
                };
                if puce(ui, &texte, tous).on_hover_text(aide).clicked() {
                    let t = t.clone();
                    issue.modification =
                        Some(Box::new(move |app, _| app.basculer_tag_selection(&t)));
                }
            }
        });
        ui.add_space(theme::ESPACE_S);
    }
    if let Some(t) = nouvelle_collection(ui, saisie) {
        issue.modification = Some(Box::new(move |app, _| app.ajouter_tag_selection(&t)));
    }
    ui.add_space(theme::ESPACE_M);
    if ui.button("Terminé").clicked() {
        issue.fermer = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::essais::{app_de_test, config_de_reference};

    #[test]
    fn ctrl_clic_et_maj_clic_composent_une_selection() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("selection_clics", config_de_reference());
        let v = app.ids_visibles();
        app.executer(Action::Selectionner(v[0]), &ctx);
        // Ctrl+clic : le jeu déjà choisi d'un clic fait partie du lot.
        app.executer(Action::BasculerSelection(v[2]), &ctx);
        assert_eq!(app.groupe(), [v[0], v[2]]);
        assert!(app.est_selectionne(v[0]) && !app.est_selectionne(v[1]));
        app.executer(Action::BasculerSelection(v[0]), &ctx);
        assert_eq!(app.groupe(), [v[2]]);
        assert!(!app.est_selectionne(v[0]), "retiré du lot");
        // Un clic simple repart d'un seul jeu.
        app.executer(Action::Selectionner(v[1]), &ctx);
        assert!(app.groupe().is_empty());
        assert!(app.est_selectionne(v[1]));
        // Maj+clic : tous les jeux depuis le dernier cliqué.
        app.executer(Action::EtendreSelection(v[3]), &ctx);
        assert_eq!(app.groupe(), [v[1], v[2], v[3]]);
    }

    #[test]
    fn le_statut_et_les_collections_se_donnent_a_toute_la_selection() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("selection_lot", config_de_reference());
        app.executer(Action::BasculerSelection(3), &ctx);
        app.executer(Action::BasculerSelection(4), &ctx);
        app.executer(Action::StatutSelection(Statut::Termine), &ctx);
        let statut = |app: &App, id| app.bib.jeu(id).map(|j| j.statut);
        assert_eq!(statut(&app, 3), Some(Statut::Termine));
        assert_eq!(statut(&app, 4), Some(Statut::Termine));
        assert_eq!(statut(&app, 1), Some(Statut::EnCours), "hors du lot");
        app.executer(Action::CollectionsSelection, &ctx);
        assert!(matches!(app.dialogue, Some(Dialogue::TagsSelection { .. })));
        app.basculer_tag_selection("Coop");
        assert_eq!(app.bib.compte_tag(&[3, 4], "Coop"), 2);
        // Un jeu retiré de la bibliothèque quitte la sélection, et n'y revient
        // pas si le retrait est annulé.
        app.retirer(3);
        assert_eq!(app.selectionnes, [4]);
        app.executer(Action::AnnulerRetrait, &ctx);
        assert_eq!(app.selectionnes, [4]);
    }

    #[test]
    fn maj_clic_remplace_la_plage_precedente() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("selection_plages", config_de_reference());
        let v = app.ids_visibles();
        app.executer(Action::Selectionner(v[0]), &ctx);
        app.executer(Action::EtendreSelection(v[3]), &ctx);
        app.executer(Action::EtendreSelection(v[1]), &ctx);
        assert_eq!(app.groupe(), [v[0], v[1]]);
    }

    #[test]
    fn au_bureau_changer_les_jeux_affiches_vide_la_selection() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("selection_vue", config_de_reference());
        let lot = |app: &mut App| {
            app.selectionnes = vec![3, 4];
            app.suivre_vue_du_groupe();
        };
        lot(&mut app);
        app.suivre_vue_du_groupe();
        assert_eq!(app.selectionnes, [3, 4], "rien n'a changé");
        app.recherche = "cit".into();
        app.suivre_vue_du_groupe();
        assert!(app.selectionnes.is_empty(), "recherche");
        lot(&mut app);
        app.executer(Action::AllerSection(Section::Favoris), &ctx);
        app.suivre_vue_du_groupe();
        assert!(app.selectionnes.is_empty(), "section");
        lot(&mut app);
        app.filtre_statut = Some(Statut::Termine);
        app.suivre_vue_du_groupe();
        assert!(app.selectionnes.is_empty(), "filtre");
        // En plein écran, la sélection se compose d'une page à l'autre.
        app.mode_tv = true;
        lot(&mut app);
        app.recherche = "train".into();
        app.suivre_vue_du_groupe();
        assert_eq!(app.selectionnes, [3, 4]);
    }
}
