//! Ajout de jeux : exécutables choisis ou déposés, scan d'un dossier et revue des jeux trouvés.

use super::*;

impl App {
    /// Ajoute des exécutables, puis cherche leurs images comme après un scan.
    pub(super) fn ajouter_exes(&mut self, exes: Vec<PathBuf>, ctx: &egui::Context) {
        let bilan = self.bib.ajouter_exes(exes);
        if bilan.ids.is_empty() {
            self.notifier("Ce jeu est déjà dans la bibliothèque.");
            return;
        }
        self.sauver();
        self.aller_au_jeu(bilan.ids[0]);
        let images = self.completer_images_de(&bilan.ids, ctx);
        let texte = match bilan.ids.len() {
            1 => format!(
                "«\u{a0}{}\u{a0}» ajouté.{}",
                bilan.dernier_nom,
                self.conseil_renommer()
            ),
            n => format!("{} ajoutés.", crate::texte::nb_jeux(n)),
        };
        self.notifier(if images {
            format!("{texte} Récupération des images…")
        } else {
            texte
        });
    }

    /// Ajoute des fichiers ouverts par un programme (émulateur, autre lanceur).
    pub(super) fn ajouter_avec_programme(
        &mut self,
        programme: PathBuf,
        fichiers: Vec<PathBuf>,
        ctx: &egui::Context,
    ) {
        let bilan = self.bib.ajouter_avec_programme(&programme, fichiers);
        if bilan.ids.is_empty() {
            self.notifier("Ce jeu est déjà dans la bibliothèque.");
            return;
        }
        self.sauver();
        self.aller_au_jeu(bilan.ids[0]);
        let images = self.completer_images_de(&bilan.ids, ctx);
        let texte = match bilan.ids.len() {
            1 => format!("«\u{a0}{}\u{a0}» ajouté.", bilan.dernier_nom),
            n => format!("{} ajoutés.", crate::texte::nb_jeux(n)),
        };
        self.notifier(if images {
            format!("{texte} Récupération des images…")
        } else {
            texte
        });
    }

    /// Demande le programme (émulateur, lanceur), puis les fichiers qu'il ouvre.
    pub(super) fn choisir_programme_et_fichiers(&mut self, ctx: &egui::Context) {
        let Some(programme) = rfd::FileDialog::new()
            .set_title("Programme qui ouvrira les jeux (émulateur, lanceur…)")
            .add_filter("Programmes", &["exe"])
            .pick_file()
        else {
            return;
        };
        let titre = "Fichiers de jeu à ouvrir avec ce programme";
        let mut boite = rfd::FileDialog::new().set_title(titre);
        if let Some(dossier) = programme.parent() {
            boite = boite.set_directory(dossier);
        }
        if let Some(fichiers) = boite.pick_files() {
            self.ajouter_avec_programme(programme, fichiers, ctx);
        }
    }

    /// Amène l'utilisateur sur un jeu qu'il vient d'ajouter, dans tous les
    /// modes : la section et la recherche ne doivent pas le cacher.
    pub(super) fn aller_au_jeu(&mut self, id: u64) {
        self.vue = Vue::Bibliotheque;
        if !self.ids_visibles().contains(&id) {
            self.aller_section(Section::Tout);
            self.recherche.clear();
        }
        self.selection = Some(id);
        self.defiler_bureau = true;
        self.xmb.retrouver_jeu(id);
        self.tv.retrouver_jeu(id);
    }

    /// Comment renommer un jeu, dans le mode où l'on est.
    fn conseil_renommer(&self) -> String {
        if !self.mode_tv {
            return " Clic droit pour le renommer.".into();
        }
        if !self.style_xmb() {
            return String::new();
        }
        let options = crate::manette::noms_boutons(self.famille_glyphes()).options;
        format!(" Pour corriger son nom\u{a0}: {options}, puis Renommer.")
    }

    /// Ajoute des fichiers choisis : exécutables ou raccourcis qui y mènent.
    pub(super) fn ajouter_fichiers(&mut self, fichiers: Vec<PathBuf>, ctx: &egui::Context) {
        let (exes, refuses) = super::entrees::resoudre_executables(fichiers);
        if !refuses.is_empty() {
            self.notifier_erreur(super::entrees::message_de_refus(&refuses));
        }
        if !exes.is_empty() {
            self.ajouter_exes(exes, ctx);
        }
    }

    pub(super) fn choisir_exe(&mut self, ctx: &egui::Context) {
        if let Some(fichiers) = rfd::FileDialog::new()
            .set_title("Sélectionnez le ou les exécutables (ou leurs raccourcis)")
            .add_filter("Exécutables et raccourcis", &["exe", "lnk"])
            .pick_files()
        {
            self.ajouter_fichiers(fichiers, ctx);
        }
    }

    pub(super) fn choisir_dossier_scan(&mut self, ctx: &egui::Context) {
        let mut dialogue = rfd::FileDialog::new()
            .set_title("Dossier contenant vos jeux (un sous-dossier par jeu)");
        if let Some(d) = &self.bib.config.dernier_dossier_scan {
            dialogue = dialogue.set_directory(d);
        }
        if let Some(dossier) = dialogue.pick_folder() {
            self.lancer_scan(dossier, ctx);
        }
    }

    pub(super) fn lancer_scan(&mut self, dossier: PathBuf, ctx: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        self.scanner_dossiers(vec![dossier.clone()], ctx);
        self.dossier_a_retenir = Some(dossier);
    }

    /// Parcourt des dossiers dans un fil, sans rien changer à ceux retenus.
    pub(super) fn scanner_dossiers(&mut self, dossiers: Vec<PathBuf>, ctx: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        self.scan_ignores.clear();
        self.dossier_a_retenir = None;
        self.scan_nouveaux.clear();
        self.scan = Some(self.lancer_fil_de_scan(dossiers, ctx, true));
    }

    /// Démarre le fil qui parcourt `dossiers`. Il ne signale sa progression
    /// à l'interface que si une fenêtre l'affiche.
    fn lancer_fil_de_scan(
        &self,
        dossiers: Vec<PathBuf>,
        ctx: &egui::Context,
        avec_progression: bool,
    ) -> ScanEnCours {
        let existants = self.bib.cles_exes();
        let (tx, rx) = channel();
        let annule = Arc::new(AtomicBool::new(false));
        let annule_thread = Arc::clone(&annule);
        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let ctx_prog = ctx.clone();
            let resultat = scan::scanner_tous(
                &dossiers,
                |p| existants.contains(&cle_chemin(p)),
                |fait, total, nom| {
                    if !avec_progression {
                        return;
                    }
                    let _ = tx_prog.send(MsgScan::Progression {
                        fait,
                        total,
                        nom: nom.to_string(),
                    });
                    ctx_prog.request_repaint();
                },
                &annule_thread,
            );
            let _ = tx.send(MsgScan::Fini(resultat));
            ctx.request_repaint();
        });

        ScanEnCours {
            reception: rx,
            annule,
            fait: 0,
            total: 0,
            nom: String::new(),
        }
    }

    /// Au démarrage, cherche dans les dossiers retenus les jeux apparus depuis
    /// la dernière fois. Rien n'est importé : un bandeau propose de les voir.
    pub(super) fn chercher_nouveautes(&mut self, ctx: &egui::Context) {
        if self.scan_de_fond.is_some() {
            return;
        }
        let dossiers = self.bib.dossiers_de_jeux();
        if dossiers.is_empty() {
            return;
        }
        self.scan_de_fond = Some(self.lancer_fil_de_scan(dossiers, ctx, false));
    }

    pub(super) fn suivre_scan_de_fond(&mut self) {
        let Some(scan) = &self.scan_de_fond else {
            return;
        };
        let mut fini = None;
        loop {
            match scan.reception.try_recv() {
                Ok(MsgScan::Fini(bilan)) => fini = Some(bilan),
                Ok(MsgScan::Progression { .. }) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if fini.is_none() {
                        journal::erreur(
                            "Recherche au démarrage",
                            "le fil s'est arrêté sans conclure",
                        );
                        self.scan_de_fond = None;
                        return;
                    }
                    break;
                }
            }
        }
        if let Some(bilan) = fini {
            self.scan_de_fond = None;
            // Un disque débranché ou un dossier refusé se tait : ce n'est pas
            // l'utilisateur qui a demandé ce scan.
            self.presenter_nouveautes(bilan.candidats);
        }
    }

    /// Garde les jeux trouvés et le dit, s'il y en a. Sinon, rien.
    pub(super) fn presenter_nouveautes(&mut self, candidats: Vec<Candidat>) {
        let candidats = self.bib.reconnaitre_ecartes(candidats);
        let nombre = candidats.iter().filter(|c| c.coche).count();
        if nombre == 0 {
            return;
        }
        self.scan_nouveaux = candidats;
        let compte = crate::texte::compte(nombre, "nouveau jeu trouvé", "nouveaux jeux trouvés");
        self.notifier_avec_bouton(
            format!("{compte} dans vos dossiers."),
            "Voir les nouveaux jeux",
            Action::VoirNouveaux,
        );
    }

    /// Jeux trouvés au démarrage et pas encore regardés.
    pub(super) fn nouveaux_a_voir(&self) -> usize {
        self.scan_nouveaux.iter().filter(|c| c.coche).count()
    }

    /// Ouvre la revue sur les jeux trouvés au démarrage.
    pub(super) fn voir_nouveaux(&mut self) {
        let candidats = std::mem::take(&mut self.scan_nouveaux);
        if candidats.is_empty() {
            self.notifier("Aucun nouveau jeu à voir.");
        } else {
            self.revue = Some(Revue::nouvelle(candidats));
        }
    }

    pub(super) fn suivre_scan(&mut self) {
        let Some(scan) = &mut self.scan else { return };
        let mut fini = None;
        loop {
            match scan.reception.try_recv() {
                Ok(MsgScan::Progression { fait, total, nom }) => {
                    scan.fait = fait;
                    scan.total = total;
                    scan.nom = nom;
                }
                Ok(MsgScan::Fini(bilan)) => fini = Some(bilan),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                // Le fil s'est arrêté sans conclure (panique) : sans cela,
                // « Scan en cours… » resterait affiché pour toujours.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if fini.is_none() {
                        journal::erreur("Scan", "le fil s'est arrêté sans conclure");
                        self.scan = None;
                        self.notifier_erreur("Le scan s'est interrompu. Relancez-le.");
                        return;
                    }
                    break;
                }
            }
        }
        if let Some(bilan) = fini {
            let annule = scan.annule.load(Ordering::Relaxed);
            self.scan = None;
            if annule {
                self.notifier("Scan annulé.");
            } else {
                let scan::Bilan {
                    candidats,
                    absents,
                    illisibles,
                } = bilan;
                self.presenter_scan(candidats);
                self.signaler_problemes_de_scan(&scan::Bilan {
                    absents,
                    illisibles,
                    ..Default::default()
                });
            }
        }
    }

    /// Un disque débranché ou un dossier refusé ne doit pas passer pour un
    /// dossier sans nouveauté.
    pub(super) fn signaler_problemes_de_scan(&mut self, bilan: &scan::Bilan) {
        let liste = |dossiers: &[PathBuf]| {
            let noms: Vec<String> = dossiers.iter().map(|d| d.display().to_string()).collect();
            noms.join(", ")
        };
        let mut phrases = Vec::new();
        if !bilan.absents.is_empty() {
            let titre = crate::texte::mot(
                bilan.absents.len(),
                "Dossier introuvable",
                "Dossiers introuvables",
            );
            phrases.push(format!("{titre}\u{a0}: {}.", liste(&bilan.absents)));
        }
        if !bilan.illisibles.is_empty() {
            let titre = crate::texte::mot(
                bilan.illisibles.len(),
                "Dossier illisible",
                "Dossiers illisibles",
            );
            phrases.push(format!(
                "{titre} (droits ou disque en erreur)\u{a0}: {}.",
                liste(&bilan.illisibles)
            ));
        }
        if !phrases.is_empty() {
            self.notifier_erreur(phrases.join(" "));
        }
    }

    /// Ouvre la revue s'il y a du nouveau. Sinon un message le dit, et mène aux
    /// fichiers que le filtre ou l'utilisateur a écartés : un jeu s'y cache
    /// peut-être.
    fn presenter_scan(&mut self, candidats: Vec<Candidat>) {
        let candidats = self.bib.reconnaitre_ecartes(candidats);
        if candidats.iter().any(|c| c.coche) {
            self.revue = Some(Revue::nouvelle(candidats));
            return;
        }
        let (jeux, ignores): (Vec<_>, Vec<_>) = candidats.into_iter().partition(|c| c.doublon);
        let texte = if jeux.is_empty() {
            "Aucun nouveau jeu trouvé.".to_string()
        } else if jeux.len() > 1 {
            let trouves = crate::texte::compte(jeux.len(), "jeu trouvé", "jeux trouvés");
            format!("Les {trouves} sont déjà dans la bibliothèque.")
        } else {
            "Le jeu trouvé est déjà dans la bibliothèque.".to_string()
        };
        if ignores.is_empty() {
            self.notifier(texte);
            return;
        }
        self.scan_ignores = ignores;
        self.notifier_avec_bouton(texte, "Voir les fichiers ignorés", Action::VoirIgnores);
    }

    /// Ouvre la revue sur les fichiers écartés par le dernier scan.
    pub(super) fn voir_ignores(&mut self) {
        let candidats = std::mem::take(&mut self.scan_ignores);
        if candidats.is_empty() {
            self.notifier("Aucun fichier ignoré au dernier scan.");
        } else {
            self.revue = Some(Revue::nouvelle(candidats));
        }
    }

    /// Importe les jeux cochés, puis récupère d'elle-même jaquette et
    /// bannière des nouveaux venus si une clé SteamGridDB est enregistrée.
    pub(super) fn importer_revue(&mut self, candidats: Vec<Candidat>, ctx: &egui::Context) {
        self.bib.retenir_choix(&candidats);
        let ajoutes = self.bib.importer_candidats(candidats);
        if let Some(dossier) = self.dossier_a_retenir.take()
            && !ajoutes.is_empty()
        {
            self.bib.retenir_dossier(&dossier);
        }
        self.sauver();
        if let Some(&premier) = ajoutes.first() {
            self.aller_au_jeu(premier);
        }
        let images = self.completer_images_de(&ajoutes, ctx);
        let bilan = match ajoutes.len() {
            0 => "Aucun jeu importé.".to_string(),
            1 => "1 jeu importé.".to_string(),
            n => format!("{n} jeux importés."),
        };
        self.notifier(if images {
            format!("{bilan} Récupération des images…")
        } else {
            bilan
        });
    }

    pub(super) fn fenetre_scan(&mut self, ctx: &egui::Context) {
        let Some(scan) = &self.scan else { return };
        let p = theme::p();
        let annuler = egui::Modal::new(egui::Id::unique("scan")).show(ctx, |ui| {
            ui.set_width(theme::LARGEUR_PROGRESSION);
            ui.heading("Scan en cours…");
            ui.add_space(8.0);
            let progression = if scan.total > 0 {
                scan.fait as f32 / scan.total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(progression)
                    .show_percentage()
                    .fill(p.accent.linear_multiply(0.6)),
            );
            ui.label(RichText::new(&scan.nom).color(p.fg_muted));
            ui.add_space(8.0);
            ui.button("Annuler").clicked()
        });
        if annuler.inner {
            scan.annule.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    fn candidat(nom: &str, doublon: bool, ignore: bool) -> Candidat {
        Candidat {
            exe: PathBuf::from(format!("C:/absent/{nom}.exe")),
            nom: nom.into(),
            cible_suppression: PathBuf::from("C:/absent"),
            coche: !doublon && !ignore,
            groupe: nom.into(),
            doublon,
            ignore,
        }
    }

    #[test]
    fn un_rescan_sans_nouveaute_mene_aux_fichiers_ignores() {
        let mut app = app_de_test("scan_ignores", config_de_reference());
        app.presenter_scan(vec![
            candidat("connu", true, false),
            candidat("unins000", false, true),
        ]);
        assert!(app.revue.is_none(), "rien de neuf à importer");
        let bouton = app.notification.as_ref().and_then(|n| n.bouton.clone());
        let (_, action) = bouton.expect("bouton vers les fichiers ignorés");
        app.executer(action, &egui::Context::default());
        let revue = app.revue.as_ref().expect("revue ouverte");
        assert_eq!(revue.candidats.len(), 1);
        assert!(revue.candidats[0].ignore && !revue.candidats[0].coche);
    }

    #[test]
    fn un_jeu_nouveau_ouvre_la_revue_avec_les_fichiers_ignores() {
        let mut app = app_de_test("scan_nouveau", config_de_reference());
        app.presenter_scan(vec![
            candidat("neuf", false, false),
            candidat("unins000", false, true),
        ]);
        let revue = app.revue.as_mut().expect("revue ouverte");
        assert_eq!(revue.candidats.len(), 2);
        // Aucun bouton « tout cocher » n'emporte un fichier ignoré.
        scan::cocher_tout(&mut revue.candidats, true);
        let coches: Vec<bool> = revue.candidats.iter().map(|c| c.coche).collect();
        assert_eq!(coches, [true, false]);
    }

    #[test]
    fn ce_qui_est_decoche_a_l_import_ne_revient_pas_au_scan_suivant() {
        let mut app = app_de_test("scan_ecartes", config_de_reference());
        let ctx = egui::Context::default();
        let mut second = candidat("second", false, false);
        second.coche = false;
        app.importer_revue(vec![candidat("premier", false, false), second], &ctx);
        let relue = Config::charger(&app.bib.dossiers.config);
        assert_eq!(
            relue.fichiers_ecartes.len(),
            1,
            "gardé après un redémarrage"
        );

        app.presenter_scan(vec![
            candidat("premier", true, false),
            candidat("second", false, false),
        ]);
        assert!(app.revue.is_none(), "rien de neuf");
        app.voir_ignores();
        let revue = app.revue.as_ref().expect("toujours consultable");
        assert_eq!(revue.candidats[0].nom, "second");
        assert!(!revue.candidats[0].coche);
    }

    fn scanner_et_attendre(app: &mut App, dossier: PathBuf, ctx: &egui::Context) {
        app.lancer_scan(dossier, ctx);
        let debut = Instant::now();
        while app.scan.is_some() {
            assert!(debut.elapsed() < Duration::from_secs(10), "trop long");
            app.suivre_scan();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn un_dossier_scanne_n_est_retenu_qu_apres_un_import() {
        let mut app = app_de_test("dossier_apres_import", config_de_reference());
        let ctx = egui::Context::default();
        let dossier = app.bib.dossiers.racine.join("jeux_a_scanner");
        std::fs::create_dir_all(dossier.join("Neuf")).unwrap();
        std::fs::write(dossier.join("Neuf").join("Neuf.exe"), "x").unwrap();

        scanner_et_attendre(&mut app, dossier.clone(), &ctx);
        assert!(app.bib.dossiers_de_jeux().is_empty(), "pas encore retenu");

        // Fermer la revue sans rien importer ne le retient pas.
        app.revue = None;
        app.importer_revue(Vec::new(), &ctx);
        assert!(app.bib.dossiers_de_jeux().is_empty());

        scanner_et_attendre(&mut app, dossier.clone(), &ctx);
        let candidats = app.revue.take().expect("revue").candidats;
        app.importer_revue(candidats, &ctx);
        assert_eq!(app.bib.dossiers_de_jeux(), vec![dossier]);
    }

    #[test]
    fn rescanner_parcourt_tous_les_dossiers_et_dit_ceux_qui_manquent() {
        let mut app = app_de_test("rescanner_tous", config_de_reference());
        let ctx = egui::Context::default();
        let present = app.bib.dossiers.racine.join("jeux");
        std::fs::create_dir_all(present.join("Neuf")).unwrap();
        std::fs::write(present.join("Neuf").join("Neuf.exe"), "x").unwrap();
        app.bib.retenir_dossier(&present);
        app.bib
            .retenir_dossier(std::path::Path::new("Z:/debranche"));
        app.executer(Action::Rescanner, &ctx);
        let debut = Instant::now();
        while app.scan.is_some() {
            assert!(debut.elapsed() < Duration::from_secs(10), "trop long");
            app.suivre_scan();
            std::thread::sleep(Duration::from_millis(5));
        }
        let revue = app.revue.as_ref().expect("un nouveau jeu est proposé");
        assert_eq!(revue.candidats[0].nom, "Neuf");
        let message = &app.notification.as_ref().expect("message").texte;
        assert!(message.contains("Z:/debranche"), "{message}");
        assert_eq!(
            app.bib.dossiers_de_jeux().len(),
            2,
            "le disque peut revenir"
        );
    }

    #[test]
    fn un_fil_de_scan_mort_ne_laisse_pas_le_scan_en_cours() {
        let mut app = app_de_test("scan_mort", config_de_reference());
        let (emetteur, reception) = std::sync::mpsc::channel::<MsgScan>();
        app.scan = Some(ScanEnCours {
            reception,
            annule: Arc::new(AtomicBool::new(false)),
            fait: 0,
            total: 1,
            nom: String::new(),
        });
        drop(emetteur);
        app.suivre_scan();
        assert!(
            app.scan.is_none(),
            "le scan ne reste pas affiché pour toujours"
        );
        let message = app.notification.as_ref().expect("message").texte.clone();
        assert!(message.contains("interrompu"), "{message}");
    }

    #[test]
    fn un_jeu_ajoute_est_selectionne_et_amene_a_l_ecran() {
        let mut app = app_de_test("ajout_selection", config_de_reference());
        let ctx = egui::Context::default();
        app.section = Section::Favoris;
        app.recherche = "zzz".into();
        app.ajouter_exes(vec![PathBuf::from("C:/absent/nouveau.exe")], &ctx);
        let id = app.bib.config.jeux.last().unwrap().id;
        assert_eq!(app.selection, Some(id));
        assert_eq!(
            app.section,
            Section::Tout,
            "le jeu n'est pas masqué par la section"
        );
        assert!(app.recherche.is_empty(), "ni par la recherche");
        assert!(app.defiler_bureau);
        assert_eq!(app.tv.selection(), Some(id));
    }

    #[test]
    fn un_jeu_ajoute_a_la_main_cherche_aussi_ses_images() {
        let mut app = app_de_test("ajout_images", config_de_reference());
        let ctx = egui::Context::default();
        let exe = PathBuf::from("C:/absent/neuf.exe");
        app.ajouter_exes(vec![exe.clone()], &ctx);
        assert!(!app.lot_en_cours(), "pas de clé, pas de recherche");
        let id = app.bib.config.jeux.last().unwrap().id;
        assert!(app.bib.ajouter_exes(vec![exe]).ids.is_empty(), "déjà là");
        let ajout = app.bib.ajouter_exes(vec!["C:/absent/autre.exe".into()]);
        assert_eq!(ajout.ids, [id + 1]);
    }

    #[test]
    fn le_message_d_ajout_parle_du_mode_ou_l_on_est() {
        let mut app = app_de_test("ajout_message", config_de_reference());
        let ctx = egui::Context::default();
        let message = |app: &mut App, nom: &str| {
            app.ajouter_exes(vec![format!("C:/absent/{nom}.exe").into()], &ctx);
            app.notification.as_ref().unwrap().texte.clone()
        };
        assert!(message(&mut app, "un").contains("Clic droit pour le renommer"));
        app.mode_tv = true;
        let xmb = message(&mut app, "deux");
        assert!(!xmb.contains("Clic droit"), "{xmb}");
        assert!(xmb.contains("F, puis Renommer"), "clavier : {xmb}");
        // Dans la Grille, ce bouton met en favori : pas de conseil.
        app.bib.config.style_plein_ecran = crate::config::StylePleinEcran::Grille;
        assert!(message(&mut app, "trois").ends_with("ajouté."));
    }

    fn attendre_le_scan_de_fond(app: &mut App) {
        let debut = Instant::now();
        while app.scan_de_fond.is_some() {
            assert!(debut.elapsed() < Duration::from_secs(10), "trop long");
            app.suivre_scan_de_fond();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn dossier_avec_un_jeu(app: &App, nom: &str) -> PathBuf {
        let dossier = app.bib.dossiers.racine.join("jeux_demarrage");
        std::fs::create_dir_all(dossier.join(nom)).unwrap();
        std::fs::write(dossier.join(nom).join(format!("{nom}.exe")), "x").unwrap();
        dossier
    }

    #[test]
    fn un_jeu_nouveau_au_demarrage_est_propose_sans_rien_importer() {
        let mut app = app_de_test("nouveaux_demarrage", config_de_reference());
        let ctx = egui::Context::default();
        let dossier = dossier_avec_un_jeu(&app, "Neuf");
        app.bib.retenir_dossier(&dossier);
        let avant = app.bib.config.jeux.len();

        app.chercher_nouveautes(&ctx);
        assert!(app.scan.is_none(), "pas de fenêtre « Scan en cours »");
        attendre_le_scan_de_fond(&mut app);

        assert!(app.revue.is_none(), "rien n'est ouvert sans accord");
        assert_eq!(app.bib.config.jeux.len(), avant, "rien n'est importé");
        assert_eq!(app.nouveaux_a_voir(), 1);
        let n = app.notification.as_ref().expect("bandeau");
        assert!(n.texte.contains("1 nouveau jeu trouvé"), "{}", n.texte);
        let (_, action) = n.bouton.clone().expect("bouton pour voir");
        app.executer(action, &ctx);
        let revue = app.revue.as_ref().expect("revue ouverte après accord");
        assert_eq!(revue.candidats[0].nom, "Neuf");
        assert_eq!(app.nouveaux_a_voir(), 0, "la liste est rendue à la revue");
    }

    #[test]
    fn sans_dossier_retenu_rien_n_est_cherche_au_demarrage() {
        let mut app = app_de_test("nouveaux_sans_dossier", config_de_reference());
        app.chercher_nouveautes(&egui::Context::default());
        assert!(app.scan_de_fond.is_none());
    }

    #[test]
    fn un_dossier_absent_au_demarrage_ne_fait_pas_de_bruit() {
        let mut app = app_de_test("nouveaux_absent", config_de_reference());
        app.bib
            .retenir_dossier(std::path::Path::new("Z:/debranche"));
        app.chercher_nouveautes(&egui::Context::default());
        attendre_le_scan_de_fond(&mut app);
        assert!(app.notification.is_none(), "un disque débranché se tait");
        assert_eq!(app.nouveaux_a_voir(), 0);
    }

    #[test]
    fn rien_de_neuf_au_demarrage_ne_dit_rien() {
        let mut app = app_de_test("nouveaux_rien", config_de_reference());
        app.presenter_nouveautes(vec![
            candidat("connu", true, false),
            candidat("unins000", false, true),
        ]);
        assert!(app.notification.is_none());
        assert_eq!(app.nouveaux_a_voir(), 0);
    }

    #[test]
    fn plusieurs_jeux_nouveaux_sont_comptes_au_pluriel() {
        let mut app = app_de_test("nouveaux_pluriel", config_de_reference());
        app.presenter_nouveautes(vec![
            candidat("un", false, false),
            candidat("deux", false, false),
        ]);
        let texte = app.notification.as_ref().expect("bandeau").texte.clone();
        assert!(texte.contains("2 nouveaux jeux trouvés"), "{texte}");
    }

    #[test]
    fn un_scan_manuel_efface_les_nouveautes_du_demarrage() {
        let mut app = app_de_test("nouveaux_efface", config_de_reference());
        app.presenter_nouveautes(vec![candidat("un", false, false)]);
        assert_eq!(app.nouveaux_a_voir(), 1);
        app.scanner_dossiers(
            vec![PathBuf::from("Z:/debranche")],
            &egui::Context::default(),
        );
        assert_eq!(app.nouveaux_a_voir(), 0);
    }
    #[test]
    fn un_scan_de_jeux_deja_presents_dit_combien() {
        let mut app = app_de_test("scan_doublons", config_de_reference());
        app.presenter_scan(vec![candidat("a", true, false), candidat("b", true, false)]);
        let texte = app.notification.as_ref().expect("message").texte.clone();
        assert!(texte.contains("2 jeux trouvés"), "{texte}");
        assert!(texte.contains("déjà dans la bibliothèque"), "{texte}");
    }
}
