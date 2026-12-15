//! Manette, raccourcis clavier et glisser-déposer.

use super::*;

impl App {
    /// Relève la manette. Les commandes reçues pendant que le launcher n'a
    /// pas le focus (en pleine partie, par exemple) sont ignorées.
    pub(super) fn suivre_manette(&mut self, ctx: &egui::Context) {
        let actif = ctx.input(|i| {
            let v = i.viewport();
            v.focused != Some(false) && v.minimized != Some(true)
        });
        while let Ok(m) = self.manette.try_recv() {
            match m {
                MsgManette::Connectee(nom, famille) => {
                    self.manette_connectee = Some((nom, famille));
                    if self.bib.config.bascule_manette && !self.mode_tv && self.parties.is_empty() {
                        self.basculer_mode_tv(ctx);
                    }
                }
                MsgManette::Deconnectee => self.manette_connectee = None,
                MsgManette::Commande(c) if actif => self.commandes.push(c),
                MsgManette::Commande(_) => {}
            }
        }
    }

    pub(super) fn basculer_mode_tv(&mut self, ctx: &egui::Context) {
        if self.mode_tv {
            self.sortir_pages();
        }
        self.mode_tv = !self.mode_tv;
        self.renommage = None;
        self.palette = None;
        self.aide_ouverte = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.mode_tv));
        if self.mode_tv {
            self.tv.entrer();
            self.xmb.reveiller();
        }
    }

    /// Le jeu sélectionné, seulement s'il est encore affiché : une recherche ou
    /// un filtre peut le masquer, et Entrée ne doit pas lancer un jeu invisible.
    fn jeu_a_lancer_avec_entree(&self) -> Option<u64> {
        let id = self.selection?;
        self.ids_visibles().contains(&id).then_some(id)
    }

    pub(super) fn raccourcis_bureau(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !self.interface_libre() {
            return;
        }
        let saisie = ctx.memory(|m| m.focused().is_some());
        let mut fleche = None;
        ctx.input(|i| {
            if i.modifiers.command {
                let raccourcis = [
                    (Key::K, Action::Palette),
                    (Key::N, Action::Ajouter),
                    (Key::O, Action::Scanner),
                    (Key::B, Action::BasculerBarre),
                ];
                for (touche, action) in raccourcis {
                    if i.key_pressed(touche) {
                        actions.push(action);
                    }
                }
            } else if i.key_pressed(Key::F1) {
                actions.push(Action::Aide);
            } else if !saisie {
                if i.key_pressed(Key::Enter)
                    && let Some(id) = self.jeu_a_lancer_avec_entree()
                {
                    actions.push(Action::Lancer(id));
                }
                if i.key_pressed(Key::Escape) {
                    actions.push(Action::FermerDetail);
                }
                if self.vue == Vue::Bibliotheque && !i.modifiers.alt && !i.modifiers.shift {
                    fleche = [
                        (Key::ArrowLeft, Commande::Gauche),
                        (Key::ArrowRight, Commande::Droite),
                        (Key::ArrowUp, Commande::Haut),
                        (Key::ArrowDown, Commande::Bas),
                    ]
                    .into_iter()
                    .find(|(touche, _)| i.key_pressed(*touche))
                    .map(|(_, commande)| commande);
                }
            }
        });
        if let Some(commande) = fleche {
            self.deplacer_selection(commande, actions);
        }
    }

    pub(super) fn raccourcis_clavier(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let (ctrl_f, f11, deposes) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(Key::F),
                i.key_pressed(Key::F11),
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect::<Vec<_>>(),
            )
        });
        if f11 {
            self.commandes.push(Commande::BasculerPleinEcran);
        }
        if ctrl_f && !self.mode_tv {
            self.vue = Vue::Bibliotheque;
            self.focus_recherche = true;
        }
        if !self.mode_tv {
            self.raccourcis_bureau(ctx, actions);
        }
        if !deposes.is_empty() {
            self.deposer(deposes, ctx);
        }
    }

    /// Aucune fenêtre ni tâche ne réclame l'attention de l'utilisateur.
    pub(super) fn interface_libre(&self) -> bool {
        self.dialogue.is_none()
            && self.palette.is_none()
            && !self.aide_ouverte
            && self.scan.is_none()
            && !self.lot_en_cours()
            && self.revue.is_none()
            && self.edition_visuels.is_none()
    }

    /// Fichiers ou dossier glissés sur la fenêtre. Refusés tant qu'une fenêtre
    /// est ouverte : un scan remplacerait la revue en cours et ses noms
    /// corrigés, un exe ajouté disparaîtrait sous un import par remplacement.
    fn deposer(&mut self, deposes: Vec<PathBuf>, ctx: &egui::Context) {
        if !self.interface_libre() {
            self.notifier("Fermez la fenêtre en cours avant de déposer des fichiers.");
            return;
        }
        let (dossiers, fichiers): (Vec<PathBuf>, Vec<PathBuf>) =
            deposes.into_iter().partition(|p| p.is_dir());
        let exes: Vec<PathBuf> = fichiers
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
            .collect();
        if !exes.is_empty() {
            self.ajouter_exes(exes);
        }
        if let Some(d) = dossiers.into_iter().next() {
            self.lancer_scan(d, ctx);
        }
    }

    pub(super) fn traiter_commandes(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        for c in std::mem::take(&mut self.commandes) {
            if c == Commande::BasculerPleinEcran || (c == Commande::Parametres && !self.mode_tv) {
                self.basculer_mode_tv(ctx);
            } else if self.mode_tv {
                self.commande_tv(c, ctx, actions);
            } else if c == Commande::Retour && self.dialogue.is_some() {
                // Au bureau, B ferme la boîte de dialogue ouverte.
                self.fermer_dialogue();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    #[test]
    fn au_bureau_retour_de_la_manette_ferme_la_boite_de_dialogue() {
        let mut app = app_de_test("bureau_retour", config_de_reference());
        app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
        app.commandes = vec![Commande::Retour];
        app.traiter_commandes(&egui::Context::default(), &mut Vec::new());
        assert!(app.dialogue.is_none());
        assert!(!app.mode_tv);
        // Sans boîte ouverte, Retour ne fait rien au bureau.
        app.commandes = vec![Commande::Retour];
        app.traiter_commandes(&egui::Context::default(), &mut Vec::new());
        assert!(!app.mode_tv);
    }

    #[test]
    fn entree_ne_lance_pas_un_jeu_masque_par_la_recherche() {
        let mut app = app_de_test("entree_masque", config_de_reference());
        app.selection = Some(1);
        assert_eq!(app.jeu_a_lancer_avec_entree(), Some(1));
        app.recherche = "zzzz".into();
        assert_eq!(app.jeu_a_lancer_avec_entree(), None);
        app.recherche.clear();
        app.section = Section::Collection("Coop".into());
        app.selection = Some(3);
        assert_eq!(
            app.jeu_a_lancer_avec_entree(),
            None,
            "hors de la collection"
        );
        app.selection = None;
        assert_eq!(app.jeu_a_lancer_avec_entree(), None);
    }

    #[test]
    fn un_fichier_depose_sous_une_fenetre_ouverte_est_refuse() {
        let mut app = app_de_test("depot_modale", config_de_reference());
        let avant = app.bib.config.jeux.len();
        app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
        let exe = std::env::temp_dir().join("omni_depot_modale.exe");
        app.deposer(vec![exe.clone()], &egui::Context::default());
        assert_eq!(app.bib.config.jeux.len(), avant);
        let n = app.notification.as_ref().unwrap();
        assert!(n.texte.starts_with("Fermez la fenêtre"), "{}", n.texte);

        app.dialogue = None;
        app.deposer(vec![exe], &egui::Context::default());
        assert_eq!(app.bib.config.jeux.len(), avant + 1);
    }
}
