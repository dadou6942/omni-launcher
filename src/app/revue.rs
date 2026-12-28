//! Fenêtre « Jeux trouvés » : ce que le scan propose d'importer.

use super::*;

/// Réponse donnée dans la fenêtre.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IssueRevue {
    Continuer,
    /// Revenir à la liste après avoir failli fermer.
    Reprendre,
    Importer,
    /// Le bouton « Annuler » : même chemin qu'Échap, avec la même question.
    Annuler,
    Fermer,
}

impl App {
    pub(super) fn fenetre_revue(&mut self, ctx: &egui::Context) {
        let Some(revue) = &mut self.revue else { return };
        let fenetre = egui::Modal::new(egui::Id::unique("revue")).show(ctx, |ui| {
            ui.set_width(theme::LARGEUR_REVUE.min(ctx.content_rect().width() - theme::MARGE_REVUE));
            entete(ui, &mut revue.candidats);
            ui.separator();
            let hauteur = (ctx.content_rect().height() - theme::HAUTEUR_HORS_LISTE_REVUE)
                .max(theme::HAUTEUR_MIN_LISTE_REVUE);
            egui::ScrollArea::vertical()
                .max_height(hauteur)
                .auto_shrink([false, true])
                .show(ui, |ui| lignes(ui, &mut revue.candidats));
            ui.separator();
            if revue.fermeture_demandee {
                pied_fermeture(ui)
            } else {
                pied(ui, &revue.candidats)
            }
        });
        // Un clic à côté ne ferme pas : la liste a pu demander du travail.
        let echap = fenetre.should_close() && !fenetre.backdrop_response.clicked();
        if echap {
            self.quitter_revue();
            return;
        }
        self.appliquer_issue_revue(fenetre.inner, ctx);
    }

    fn appliquer_issue_revue(&mut self, issue: IssueRevue, ctx: &egui::Context) {
        match issue {
            IssueRevue::Continuer => {}
            IssueRevue::Reprendre => {
                if let Some(revue) = &mut self.revue {
                    revue.fermeture_demandee = false;
                }
            }
            IssueRevue::Importer => {
                let candidats = self.revue.take().map(|r| r.candidats).unwrap_or_default();
                self.importer_revue(candidats, ctx);
            }
            IssueRevue::Annuler => self.quitter_revue(),
            IssueRevue::Fermer => self.revue = None,
        }
    }

    /// Échap au bureau, Retour en Grille : ferme la revue, en demandant d'abord
    /// si des noms corrigés seraient perdus.
    pub(super) fn quitter_revue(&mut self) {
        let Some(revue) = &mut self.revue else { return };
        if revue.fermeture_demandee {
            revue.fermeture_demandee = false;
        } else if revue.noms_corriges() {
            revue.fermeture_demandee = true;
        } else {
            self.revue = None;
        }
    }
}

/// Remplace les boutons quand fermer perdrait des noms corrigés.
fn pied_fermeture(ui: &mut egui::Ui) -> IssueRevue {
    ui.horizontal(|ui| {
        ui.label("Fermer sans importer\u{a0}? Les noms corrigés seront perdus.");
        if ui.button("Continuer la revue").clicked() {
            return IssueRevue::Reprendre;
        }
        if ui.button("Fermer").clicked() {
            return IssueRevue::Fermer;
        }
        IssueRevue::Continuer
    })
    .inner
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
    if let Some(mention) = mention_des_doublons(candidats) {
        ui.label(RichText::new(mention).color(theme::p().fg_muted));
    }
    ui.add_space(theme::ESPACE_REVUE);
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

/// Ce que la revue dit des jeux qui sont déjà dans la bibliothèque : ils restent
/// dans la liste, grisés, pour qu'aucun ne disparaisse sans explication.
fn mention_des_doublons(candidats: &[Candidat]) -> Option<String> {
    let n = candidats.iter().filter(|c| c.doublon).count();
    (n > 0).then(|| {
        let grise = crate::texte::mot(n, "grisé", "grisés");
        format!(
            "{} déjà dans la bibliothèque, {grise} dans la liste.",
            crate::texte::nb_jeux(n)
        )
    })
}

/// Les jeux proposés par groupe, puis les fichiers ignorés dans un volet replié.
fn lignes(ui: &mut egui::Ui, candidats: &mut [Candidat]) {
    let mut groupe_courant = String::new();
    let jeux = candidats.iter_mut().enumerate().filter(|(_, c)| !c.ignore);
    for (i, c) in jeux {
        if c.groupe != groupe_courant {
            groupe_courant = c.groupe.clone();
            ui.add_space(theme::ESPACE_REVUE);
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
                egui::TextEdit::singleline(&mut c.nom).desired_width(theme::LARGEUR_NOM_REVUE),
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
            return IssueRevue::Annuler;
        }
        IssueRevue::Continuer
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    /// Dessine la fenêtre, puis appuie sur Échap.
    fn apres_echap(app: &mut App) {
        let ctx = egui::Context::default();
        theme::initialiser(&ctx);
        let echap = egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        for events in [vec![], vec![echap], vec![]] {
            let entree = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(entree, |ui| app.fenetre_revue(ui.ctx()))
                .textures_delta
                .clear();
        }
    }

    fn app_en_revue(nom: &str) -> App {
        let mut app = app_de_test(nom, config_de_reference());
        app.revue = Some(Revue::nouvelle(vec![Candidat {
            exe: PathBuf::from("C:/Jeux/Neuf/neuf.exe"),
            nom: "Neuf".into(),
            cible_suppression: PathBuf::from("C:/Jeux/Neuf"),
            coche: true,
            groupe: "Neuf".into(),
            doublon: false,
            ignore: false,
        }]));
        app
    }

    #[test]
    fn annuler_demande_comme_echap_avant_de_perdre_des_noms_corriges() {
        let ctx = egui::Context::default();
        let mut app = app_en_revue("revue_annuler");
        app.appliquer_issue_revue(IssueRevue::Annuler, &ctx);
        assert!(app.revue.is_none(), "rien à perdre : la revue se ferme");

        let mut app = app_en_revue("revue_annuler_noms");
        app.revue.as_mut().unwrap().candidats[0].nom = "Mon nom".into();
        app.appliquer_issue_revue(IssueRevue::Annuler, &ctx);
        assert!(
            app.revue
                .as_ref()
                .expect("la fenêtre reste")
                .fermeture_demandee
        );
        app.appliquer_issue_revue(IssueRevue::Fermer, &ctx);
        assert!(app.revue.is_none(), "« Fermer » confirme");
    }

    #[test]
    fn echap_ferme_les_jeux_trouves() {
        let mut app = app_en_revue("revue_echap");
        apres_echap(&mut app);
        assert!(app.revue.is_none());
    }

    #[test]
    fn echap_demande_avant_de_perdre_des_noms_corriges() {
        let mut app = app_en_revue("revue_echap_noms");
        app.revue.as_mut().unwrap().candidats[0].nom = "Mon nom".into();
        apres_echap(&mut app);
        let revue = app.revue.as_ref().expect("la fenêtre reste");
        assert!(revue.fermeture_demandee);
        assert_eq!(revue.candidats[0].nom, "Mon nom");
        // Un second Échap revient à la revue plutôt que de tout perdre.
        apres_echap(&mut app);
        assert!(!app.revue.as_ref().unwrap().fermeture_demandee);
    }
    fn candidat_de_test(nom: &str, doublon: bool) -> Candidat {
        Candidat {
            exe: PathBuf::from(format!("C:/absent/{nom}.exe")),
            nom: nom.into(),
            cible_suppression: PathBuf::from("C:/absent"),
            coche: !doublon,
            groupe: nom.into(),
            doublon,
            ignore: false,
        }
    }

    #[test]
    fn la_revue_dit_combien_de_jeux_sont_deja_dans_la_bibliotheque() {
        let un = [candidat_de_test("a", false), candidat_de_test("b", true)];
        assert_eq!(
            mention_des_doublons(&un).as_deref(),
            Some("1 jeu déjà dans la bibliothèque, grisé dans la liste.")
        );
        let deux = [candidat_de_test("a", true), candidat_de_test("b", true)];
        assert_eq!(
            mention_des_doublons(&deux).as_deref(),
            Some("2 jeux déjà dans la bibliothèque, grisés dans la liste.")
        );
        assert_eq!(mention_des_doublons(&[candidat_de_test("a", false)]), None);
    }
}
