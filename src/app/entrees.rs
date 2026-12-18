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
                MsgManette::Rappel if !actif && self.rappel_permis() => {
                    self.reduire_a = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                MsgManette::Rappel => {}
            }
        }
    }

    /// Le launcher peut être rappelé à la manette quand aucun jeu lancé d'ici
    /// ne tourne plus mais que la partie n'est pas finie : attente de la
    /// détection, ou relais de 90 secondes. Tant que le jeu est vu, la manette
    /// est à lui.
    pub(super) fn rappel_permis(&self) -> bool {
        let maintenant = maintenant();
        self.parties.iter().any(|p| match p.debut {
            None => p.dernier_point.elapsed() >= ATTENTE_RAPPEL,
            Some(_) => {
                maintenant.saturating_sub(p.dernier_vu.load(Ordering::Relaxed))
                    >= ATTENTE_RAPPEL.as_secs()
            }
        })
    }

    pub(super) fn basculer_mode_tv(&mut self, ctx: &egui::Context) {
        if self.mode_tv {
            self.sortir_pages();
        }
        // Le menu plein écran n'a pas de boîte « Statut et notes ».
        if matches!(self.dialogue, Some(Dialogue::Notes { .. })) {
            self.fermer_dialogue();
        }
        self.mode_tv = !self.mode_tv;
        self.renommage = None;
        self.palette = None;
        self.aide_ouverte = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.mode_tv));
        if self.mode_tv {
            self.tv.entrer();
            self.xmb.reveiller();
            // Le menu s'ouvre sur le dernier jeu lancé, comme à la fin d'une partie.
            if let Some(&id) = self.bib.config.recents(1).first() {
                self.xmb.retrouver_jeu(id);
            }
        }
    }

    /// Le jeu sélectionné, seulement s'il est encore affiché : une recherche, un
    /// filtre ou une autre vue peut le masquer, et Entrée ne doit pas lancer un
    /// jeu invisible.
    fn jeu_a_lancer_avec_entree(&self) -> Option<u64> {
        if self.vue != Vue::Bibliotheque {
            return None;
        }
        let id = self.selection?;
        self.ids_visibles().contains(&id).then_some(id)
    }

    /// À la fin d'une image : un champ de texte a-t-il le focus ? egui le lui
    /// retire au début de l'image où Échap arrive, avant les raccourcis, qui
    /// doivent pourtant laisser cette touche au champ.
    pub(super) fn retenir_champ_actif(&mut self, ctx: &egui::Context) {
        self.champ_actif = ctx.memory(|m| m.focused().is_some());
    }

    pub(super) fn raccourcis_bureau(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !self.interface_libre() {
            return;
        }
        let saisie = self.champ_actif || ctx.memory(|m| m.focused().is_some());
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
                // Dans un champ de texte, Ctrl+Z annule la frappe.
                if !saisie && i.key_pressed(Key::Z) {
                    actions.push(Action::AnnulerRetrait);
                }
            } else if i.key_pressed(Key::F1) {
                actions.push(Action::Aide);
            }
            if saisie {
                return;
            }
            self.raccourcis_du_jeu(i, actions);
            if !i.modifiers.command {
                if i.key_pressed(Key::Escape) {
                    actions.push(if self.selectionnes.is_empty() {
                        Action::FermerDetail
                    } else {
                        Action::ViderSelection
                    });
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

    /// Touches qui agissent sur le jeu sélectionné, s'il est affiché.
    /// Rien tant que d'autres jeux sont surlignés : la touche ne viserait que
    /// celui de la fiche.
    fn raccourcis_du_jeu(&self, i: &egui::InputState, actions: &mut Vec<Action>) {
        let Some(id) = self.jeu_a_lancer_avec_entree() else {
            return;
        };
        if self.selectionnes.iter().any(|&autre| autre != id) {
            return;
        }
        let ctrl = i.modifiers.command;
        let menu = i.key_pressed(Key::Menu) || (i.modifiers.shift && i.key_pressed(Key::F10));
        let touches = [
            (!ctrl && i.key_pressed(Key::Enter), Action::Lancer(id)),
            (i.key_pressed(Key::F2), Action::DebuterRenommage(id)),
            (i.key_pressed(Key::Delete), Action::DemanderRetrait(id)),
            (ctrl && i.key_pressed(Key::D), Action::BasculerFavori(id)),
            (menu, Action::MenuJeu(id)),
        ];
        let appuyees = touches.into_iter().filter(|(appui, _)| *appui);
        actions.extend(appuyees.map(|(_, action)| action));
    }

    /// Appui initial d'une touche : la répétition automatique d'une touche
    /// maintenue (`key_pressed` la compte) ne bascule pas un réglage ni le plein
    /// écran à chaque image, plus vite qu'avec une manette.
    pub(super) fn appui_sans_repetition(i: &egui::InputState, touche: Key) -> bool {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key { key, pressed: true, repeat: false, .. } if *key == touche
            )
        })
    }

    pub(super) fn raccourcis_clavier(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let (ctrl_f, ctrl_k, ctrl_z, f11, deposes) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(Key::F),
                i.modifiers.command && i.key_pressed(Key::K),
                i.modifiers.command && i.key_pressed(Key::Z),
                Self::appui_sans_repetition(i, Key::F11),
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
        } else if ctrl_k && self.interface_libre() {
            // Un clavier branché sur un PC de salon ouvre la palette comme au bureau.
            actions.push(Action::Palette);
        } else if ctrl_z && self.interface_libre() && !self.saisie_xmb() {
            actions.push(Action::AnnulerRetrait);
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
        let (mut dossiers, fichiers): (Vec<PathBuf>, Vec<PathBuf>) =
            deposes.into_iter().partition(|p| p.is_dir());
        let (exes, mut refuses) = resoudre_executables(fichiers);
        if dossiers.len() > 1 {
            refuses.extend(dossiers.split_off(1));
        }
        let mut pris = None;
        if !exes.is_empty() {
            self.ajouter_exes(exes, ctx);
            pris = self.notification.as_ref().map(|n| n.texte.clone());
        }
        if let Some(d) = dossiers.pop() {
            self.lancer_scan(d, ctx);
        }
        if !refuses.is_empty() {
            let refus = message_de_refus(&refuses);
            self.notifier(match pris {
                Some(pris) => format!("{pris} {refus}"),
                None => refus,
            });
        }
    }

    pub(super) fn traiter_commandes(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        for c in std::mem::take(&mut self.commandes) {
            // Une erreur à fermer passe avant tout : sans souris, ni elle ni les
            // messages suivants ne seraient accessibles.
            if self.notification_persistante() && matches!(c, Commande::Valider | Commande::Retour)
            {
                self.notification = None;
                continue;
            }
            if c == Commande::BasculerPleinEcran || (c == Commande::Parametres && !self.mode_tv) {
                self.basculer_mode_tv(ctx);
            } else if self.mode_tv && self.palette.is_some() {
                // La palette se pilote au clavier : B la ferme, le reste attend.
                if c == Commande::Retour {
                    self.palette = None;
                }
            } else if self.mode_tv {
                self.commande_tv(c, ctx, actions);
            } else if c == Commande::Retour && self.dialogue.is_some() {
                // Au bureau, B ferme la boîte de dialogue ouverte.
                self.fermer_dialogue();
            }
        }
    }
}

fn a_l_extension(chemin: &std::path::Path, voulue: &str) -> bool {
    chemin
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(voulue))
}

/// Sépare les fichiers en exécutables (un `.lnk` donne celui qu'il vise) et
/// en fichiers refusés.
pub(super) fn resoudre_executables(fichiers: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut exes, mut refuses) = (Vec::new(), Vec::new());
    for fichier in fichiers {
        match crate::raccourci::executable_de(&fichier) {
            Some(exe) => exes.push(exe),
            None => refuses.push(fichier),
        }
    }
    (exes, refuses)
}

/// Dit ce qui, dans un dépôt, n'a pas été pris, et quoi déposer à la place.
pub(super) fn message_de_refus(refuses: &[PathBuf]) -> String {
    const NOMS_AFFICHES: usize = 3;
    let mut noms: Vec<String> = refuses
        .iter()
        .take(NOMS_AFFICHES)
        .map(|p| {
            p.file_name()
                .unwrap_or(p.as_os_str())
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let reste = refuses.len().saturating_sub(NOMS_AFFICHES);
    if reste > 0 {
        noms.push(crate::texte::compte(reste, "autre", "autres"));
    }
    let est_raccourci = |p: &PathBuf| a_l_extension(p, "lnk") || a_l_extension(p, "url");
    let conseil = if refuses.iter().any(est_raccourci) {
        "ce raccourci ne mène pas à un .exe lisible, déposez le fichier .exe du jeu"
    } else if refuses.iter().any(|p| p.is_dir()) {
        "déposez un dossier à la fois"
    } else {
        "déposez des .exe ou un dossier de jeux"
    };
    format!("Non pris\u{a0}: {} ({conseil}).", noms.join(", "))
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
    fn valider_ou_retour_ferme_une_erreur_persistante_et_rien_d_autre() {
        for (commande, plein_ecran) in [
            (Commande::Valider, true),
            (Commande::Retour, true),
            (Commande::Retour, false),
        ] {
            let mut app = app_de_test("erreur_fermee", config_de_reference());
            app.mode_tv = plein_ecran;
            app.dialogue = (!plein_ecran).then(|| Dialogue::SupprimerTag("Coop".into()));
            app.notifier_erreur_persistante("Bibliothèque non enregistrée.");
            let mut actions = Vec::new();
            app.commandes = vec![commande];
            app.traiter_commandes(&egui::Context::default(), &mut actions);
            assert!(app.notification.is_none(), "{commande:?}");
            assert!(actions.is_empty(), "aucun jeu lancé : {actions:?}");
            assert!(!app.xmb.page_ouverte(), "« Quitter ? » ne s'ouvre pas");
            assert_eq!(app.dialogue.is_some(), !plein_ecran, "la boîte reste");
        }
    }

    /// Une image de l'interface dans un contexte partagé : egui marque comme
    /// répétition l'appui d'une touche déjà enfoncée à l'image précédente.
    fn image_avec(
        ctx: &egui::Context,
        app: &mut App,
        evenements: Vec<egui::Event>,
    ) -> (Vec<Commande>, Vec<Action>) {
        app.commandes.clear();
        let mut actions = Vec::new();
        let entree = egui::RawInput {
            events: evenements,
            ..Default::default()
        };
        ctx.run_ui(entree, |_| {
            app.clavier_tv(ctx);
            app.raccourcis_clavier(ctx, &mut actions);
        })
        .textures_delta
        .clear();
        (std::mem::take(&mut app.commandes), actions)
    }

    #[test]
    fn maintenir_entree_ou_f11_ne_repete_pas_valider_ni_le_plein_ecran() {
        let mut app = app_de_test("repetition", config_de_reference());
        let ctx = egui::Context::default();
        // Premier appui : une validation et une bascule du plein écran.
        let (commandes, actions) = image_avec(
            &ctx,
            &mut app,
            vec![touche(Key::Enter, false), touche(Key::F11, false)],
        );
        assert_eq!(
            commandes,
            vec![Commande::Valider, Commande::BasculerPleinEcran],
            "{actions:?}"
        );
        // Touches maintenues : egui signale des répétitions, qu'on ignore.
        let (commandes, actions) = image_avec(
            &ctx,
            &mut app,
            vec![touche(Key::Enter, false), touche(Key::F11, false)],
        );
        assert!(commandes.is_empty(), "{commandes:?}");
        assert!(actions.is_empty(), "{actions:?}");
        // Les flèches, elles, se répètent pour défiler.
        image_avec(&ctx, &mut app, vec![touche(Key::ArrowDown, false)]);
        let (commandes, _) = image_avec(&ctx, &mut app, vec![touche(Key::ArrowDown, false)]);
        assert_eq!(commandes, vec![Commande::Bas]);
    }

    fn touche(key: Key, commande: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                command: commande,
                ctrl: commande,
                ..Default::default()
            },
        }
    }

    fn actions_apres(app: &mut App, evenements: Vec<egui::Event>) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut actions = Vec::new();
        // egui lit les modificateurs dans les événements : on les annonce d'abord.
        let mut events = vec![egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)];
        events.extend(evenements);
        let entree = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(entree, |_| app.raccourcis_clavier(&ctx, &mut actions))
            .textures_delta
            .clear();
        actions
    }

    #[test]
    fn ctrl_k_ouvre_la_palette_en_plein_ecran_quand_l_interface_est_libre() {
        let mut app = app_de_test("ctrl_k_tv", config_de_reference());
        app.mode_tv = true;
        let actions = actions_apres(&mut app, vec![touche(Key::K, true)]);
        assert!(matches!(actions[..], [Action::Palette]), "{actions:?}");
        // Pas par-dessus une boîte de dialogue.
        app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
        assert!(actions_apres(&mut app, vec![touche(Key::K, true)]).is_empty());
    }

    #[test]
    fn palette_ouverte_en_plein_ecran_les_commandes_de_manette_attendent() {
        let mut app = app_de_test("palette_tv", config_de_reference());
        app.mode_tv = true;
        app.palette = Some(palette::EtatPalette::default());
        let position = app.xmb.position();
        app.commandes = vec![Commande::Bas, Commande::FiltreSuivant];
        app.traiter_commandes(&egui::Context::default(), &mut Vec::new());
        assert!(app.palette.is_some());
        assert_eq!(app.xmb.position(), position);
        app.commandes = vec![Commande::Retour];
        app.traiter_commandes(&egui::Context::default(), &mut Vec::new());
        assert!(app.palette.is_none());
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

    #[test]
    fn un_raccourci_depose_ajoute_le_jeu_vise() {
        let mut app = app_de_test("depot_lnk", config_de_reference());
        let ctx = egui::Context::default();
        let racine = app.bib.dossiers.racine.clone();
        std::fs::create_dir_all(&racine).unwrap();
        std::fs::write(racine.join("vrai.exe"), b"").unwrap();
        let lnk = racine.join("Mon jeu.lnk");
        let base = racine.to_string_lossy().into_owned();
        std::fs::write(
            &lnk,
            crate::raccourci::fabriquer(&base, "\\vrai.exe", true, false),
        )
        .unwrap();

        app.deposer(vec![lnk], &ctx);
        let jeu = app.bib.config.jeux.last().unwrap();
        assert_eq!(jeu.exe, racine.join("vrai.exe"));
        assert_eq!(jeu.nom, "vrai", "le nom vient de l'exécutable visé");
    }

    #[test]
    fn un_depot_dit_ce_qui_n_a_pas_ete_pris() {
        let mut app = app_de_test("depot_refus", config_de_reference());
        let ctx = egui::Context::default();
        let racine = app.bib.dossiers.racine.clone();
        let chemins =
            |noms: &[&str]| -> Vec<PathBuf> { noms.iter().map(|n| racine.join(n)).collect() };
        let message = |app: &App| app.notification.as_ref().unwrap().texte.clone();

        app.deposer(chemins(&["Hades.lnk"]), &ctx);
        let texte = message(&app);
        assert!(texte.contains("Hades.lnk"), "{texte}");
        assert!(texte.contains("raccourci"), "{texte}");

        // Un jeu pris, un fichier refusé : le message dit les deux.
        app.deposer(chemins(&["neuf.exe", "notes.txt"]), &ctx);
        let texte = message(&app);
        assert!(texte.contains("ajouté"), "{texte}");
        assert!(texte.contains("notes.txt"), "{texte}");

        // Un seul dossier est parcouru à la fois.
        for d in ["ssd", "hdd"] {
            std::fs::create_dir_all(racine.join(d)).unwrap();
        }
        app.deposer(chemins(&["ssd", "hdd"]), &ctx);
        assert!(app.scan.is_some());
        let texte = message(&app);
        assert!(texte.contains("hdd") && !texte.contains("ssd"), "{texte}");
    }

    #[test]
    fn entree_ne_lance_rien_hors_de_la_bibliotheque() {
        let mut app = app_de_test("entree_autre_vue", config_de_reference());
        let ctx = egui::Context::default();
        app.selection = Some(1);
        for (vue, lance) in [
            (Vue::Parametres, false),
            (Vue::Statistiques, false),
            (Vue::Bibliotheque, true),
        ] {
            app.vue = vue;
            let (_, actions) = image_avec(&ctx, &mut app, vec![touche(Key::Enter, false)]);
            let lancements = actions.iter().filter(|a| matches!(a, Action::Lancer(_)));
            assert_eq!(lancements.count(), usize::from(lance), "{actions:?}");
            image_avec(&ctx, &mut app, vec![relachement(Key::Enter)]);
        }
    }

    fn relachement(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    /// Actions demandées au bureau par une touche, avec ces modificateurs.
    fn appui(app: &mut App, key: Key, modifiers: egui::Modifiers) -> Vec<Action> {
        let ctx = egui::Context::default();
        let evenement = egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        // egui lit les modificateurs dans les événements : on les annonce d'abord.
        let entree = egui::RawInput {
            events: vec![egui::Event::ModifiersChanged(modifiers), evenement],
            ..Default::default()
        };
        let mut actions = Vec::new();
        ctx.run_ui(entree, |_| app.raccourcis_bureau(&ctx, &mut actions))
            .textures_delta
            .clear();
        actions
    }

    #[test]
    fn echap_vide_la_selection_avant_de_fermer_le_detail() {
        let mut app = app_de_test("echap_selection", config_de_reference());
        app.selection = Some(1);
        app.selectionnes = vec![1, 3];
        let rien = egui::Modifiers::NONE;
        let echap = |app: &mut App| appui(app, Key::Escape, rien);
        assert!(matches!(echap(&mut app)[..], [Action::ViderSelection]));
        app.selectionnes.clear();
        assert!(matches!(echap(&mut app)[..], [Action::FermerDetail]));
    }

    #[test]
    fn echap_dans_un_champ_ne_ferme_pas_aussi_la_fiche() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("echap_champ", config_de_reference());
        app.selection = Some(1);
        let mut texte = String::from("Cité");
        let mut image = |app: &mut App, events: Vec<egui::Event>, focus: bool| {
            let mut actions = Vec::new();
            let entree = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(entree, |ui| {
                app.raccourcis_bureau(&ctx, &mut actions);
                let champ = ui.text_edit_singleline(&mut texte);
                if focus {
                    champ.request_focus();
                }
                app.retenir_champ_actif(&ctx);
            })
            .textures_delta
            .clear();
            actions
        };
        image(&mut app, Vec::new(), true);
        // egui retire le focus au champ dès le début de l'image où Échap arrive.
        let actions = image(&mut app, vec![touche(Key::Escape, false)], false);
        assert!(actions.is_empty(), "{actions:?}");
        // Champ quitté : Échap ferme la fiche.
        let actions = image(&mut app, vec![touche(Key::Escape, false)], false);
        assert!(matches!(actions[..], [Action::FermerDetail]), "{actions:?}");
    }

    #[test]
    fn des_touches_agissent_sur_le_jeu_selectionne() {
        let mut app = app_de_test("touches_jeu", config_de_reference());
        app.selection = Some(1);
        let rien = egui::Modifiers::NONE;
        let maj = egui::Modifiers::SHIFT;
        let ctrl = egui::Modifiers::COMMAND;
        let cas = [
            (Key::F2, rien, Action::DebuterRenommage(1)),
            (Key::Delete, rien, Action::DemanderRetrait(1)),
            (Key::D, ctrl, Action::BasculerFavori(1)),
            (Key::Menu, rien, Action::MenuJeu(1)),
            (Key::F10, maj, Action::MenuJeu(1)),
        ];
        for (touche, modificateurs, attendue) in cas.clone() {
            let obtenues = appui(&mut app, touche, modificateurs);
            let texte = format!("{obtenues:?}");
            assert_eq!(texte, format!("[{attendue:?}]"), "{touche:?}");
        }
        assert!(
            appui(&mut app, Key::D, rien).is_empty(),
            "D seul ne fait rien"
        );
        assert!(appui(&mut app, Key::F10, rien).is_empty());
        // Sans jeu sélectionné et affiché, aucune.
        app.recherche = "zzzz".into();
        for (touche, modificateurs, _) in cas {
            assert!(
                appui(&mut app, touche, modificateurs).is_empty(),
                "{touche:?}"
            );
        }
    }

    #[test]
    fn les_touches_d_un_jeu_attendent_qu_aucun_groupe_ne_soit_surligne() {
        let mut app = app_de_test("touches_groupe", config_de_reference());
        app.selection = Some(1);
        app.selectionnes = vec![1, 3];
        let rien = egui::Modifiers::NONE;
        for (touche, modificateurs) in [
            (Key::Enter, rien),
            (Key::F2, rien),
            (Key::Delete, rien),
            (Key::D, egui::Modifiers::COMMAND),
            (Key::Menu, rien),
        ] {
            let actions = appui(&mut app, touche, modificateurs);
            assert!(actions.is_empty(), "{touche:?} : {actions:?}");
        }
        // Un groupe réduit au jeu de la fiche ne gêne pas.
        app.selectionnes = vec![1];
        let actions = appui(&mut app, Key::F2, rien);
        assert!(
            matches!(actions[..], [Action::DebuterRenommage(1)]),
            "{actions:?}"
        );
    }

    #[test]
    fn l_aide_cite_les_touches_d_un_jeu() {
        let touches: Vec<&str> = palette::RACCOURCIS.iter().map(|(t, _)| *t).collect();
        for t in [
            "F2",
            "Suppr",
            "Ctrl+D",
            "Menu ou Maj+F10",
            "Flèches",
            "Ctrl+clic",
            "Maj+clic",
        ] {
            assert!(touches.contains(&t), "{t} : {touches:?}");
        }
    }
}
