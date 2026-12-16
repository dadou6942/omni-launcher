//! Sauvegardes, export et import de la bibliothèque.

use super::*;

impl App {
    /// Relit la liste des sauvegardes dans un fil. L'ancienne liste reste
    /// affichée jusqu'à l'arrivée de la nouvelle.
    pub(super) fn rafraichir_sauvegardes(&mut self) {
        let dossier = self.bib.dossiers.sauvegardes.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let lancement = std::thread::Builder::new()
            .name("sauvegardes".into())
            .spawn(move || {
                let _ = tx.send(sauvegarde::lister(&dossier));
            });
        match journal::noter("Lecture des sauvegardes", lancement) {
            Ok(_) => self.sauvegardes_en_lecture = Some(rx),
            Err(_) => self.sauvegardes = sauvegarde::lister(&self.bib.dossiers.sauvegardes),
        }
    }

    /// Récupère la liste lue en arrière-plan, quand elle est prête.
    pub(super) fn suivre_sauvegardes(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.sauvegardes_en_lecture else {
            return;
        };
        match rx.try_recv() {
            Ok(liste) => {
                self.sauvegardes = liste;
                self.sauvegardes_en_lecture = None;
            }
            // Rien ne réveillerait une interface au repos : on repasse bientôt.
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50))
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.sauvegardes_en_lecture = None,
        }
    }

    /// Démarre, dans un fil, la réparation des dossiers de collections d'une
    /// ancienne configuration : elle parcourt le disque, ce que le démarrage ne
    /// doit pas attendre. Rien n'est lancé pour une configuration à jour.
    pub(super) fn lancer_reparation(
        bib: &mut Bibliotheque,
        ctx: &egui::Context,
    ) -> Option<std::sync::mpsc::Receiver<Vec<crate::bibliotheque::Reparation>>> {
        let a_reparer = bib.jeux_a_reparer();
        if a_reparer.is_empty() {
            return None;
        }
        let (envoi, reception) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = envoi.send(crate::bibliotheque::calculer_reparations(a_reparer));
            ctx.request_repaint();
        });
        Some(reception)
    }

    /// Applique le résultat de la réparation dès qu'il arrive. Fermer le
    /// launcher avant sa fin la perd sans conséquence : la suppression reste
    /// refusée pour un dossier partagé par plusieurs jeux.
    pub(super) fn suivre_reparation(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.reparation_en_cours else {
            return;
        };
        match rx.try_recv() {
            Ok(reparations) => {
                self.reparation_en_cours = None;
                if self.bib.appliquer_reparations(reparations) > 0 {
                    self.sauver();
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(200))
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.reparation_en_cours = None;
                journal::erreur(
                    "Réparation des dossiers",
                    "le fil s'est arrêté sans conclure",
                );
            }
        }
    }

    /// Vrai tant que la liste des sauvegardes est en cours de lecture.
    pub(super) fn sauvegardes_en_cours_de_lecture(&self) -> bool {
        self.sauvegardes_en_lecture.is_some()
    }

    /// Remplace toute la configuration (restauration ou import).
    pub(super) fn remplacer_config(&mut self, mut nouvelle: Config, ctx: &egui::Context) {
        if let Err(e) = sauvegarde::sauvegarde_immediate(&self.bib.dossiers, "avant-remplacement") {
            self.notifier_erreur(format!(
                "Copie de sécurité impossible, opération annulée\u{a0}: {e}"
            ));
            return;
        }
        self.bib.oublier_images_absentes(&mut nouvelle);
        self.bib.config = nouvelle;
        self.oublier_retraits();
        self.section = Section::Tout;
        self.filtre_statut = None;
        self.selection = None;
        self.renommage = None;
        self.icones.tout_invalider();
        self.bib.verifier_manquants();
        self.appliquer_theme(ctx);
        self.sauver();
        self.rafraichir_sauvegardes();
    }

    pub(super) fn exporter(&mut self) {
        let nom = format!(
            "omni_launcher_{}.json",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let Some(chemin) = rfd::FileDialog::new()
            .set_title("Exporter la bibliothèque")
            .set_file_name(nom)
            .add_filter("Configuration Omni Launcher", &["json"])
            .save_file()
        else {
            return;
        };
        self.exporter_vers(&chemin);
    }

    pub(super) fn exporter_vers(&mut self, chemin: &std::path::Path) {
        match sauvegarde::exporter(&self.bib.config, chemin) {
            Ok(()) => self.notifier(format!(
                "Bibliothèque exportée ({}).",
                crate::texte::nb_jeux(self.bib.config.jeux.len())
            )),
            Err(e) => self.notifier_erreur(format!("Export impossible\u{a0}: {e}")),
        }
    }

    pub(super) fn choisir_import(&mut self) {
        let Some(chemin) = rfd::FileDialog::new()
            .set_title("Importer une bibliothèque")
            .add_filter("Configuration Omni Launcher", &["json"])
            .pick_file()
        else {
            return;
        };
        self.lire_import(&chemin);
    }

    pub(super) fn lire_import(&mut self, chemin: &std::path::Path) {
        match sauvegarde::lire(chemin) {
            Ok(mut config) => {
                let ecartes = verif_import::ecarter_non_exe(&mut config);
                if !ecartes.is_empty() {
                    journal::info(format!(
                        "Import\u{a0}: {} {}, programme autre qu'un .exe\u{a0}: {}",
                        crate::texte::nb_jeux(ecartes.len()),
                        crate::texte::mot(ecartes.len(), "écarté", "écartés"),
                        ecartes.join(", ")
                    ));
                }
                self.dialogue = Some(Dialogue::Importer {
                    nouveaux: self.bib.compter_nouveaux(&config),
                    config: Box::new(config),
                    fichier: chemin
                        .file_name()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                });
                if !ecartes.is_empty() {
                    self.notifier(format!(
                        "{} {}\u{a0}: {} programme n'est pas un .exe.",
                        crate::texte::nb_jeux(ecartes.len()),
                        crate::texte::mot(ecartes.len(), "ignoré", "ignorés"),
                        crate::texte::mot(ecartes.len(), "son", "leur")
                    ));
                }
            }
            Err(e) => self.notifier_erreur(e),
        }
    }

    /// Remplace la bibliothèque par une sauvegarde.
    pub(super) fn restaurer_sauvegarde(&mut self, chemin: &std::path::Path, ctx: &egui::Context) {
        match sauvegarde::lire(chemin) {
            Ok(config) => {
                self.remplacer_config(config, ctx);
                self.notifier("Sauvegarde restaurée.");
            }
            Err(e) => self.notifier_erreur(e),
        }
    }

    /// Ajoute les jeux d'un fichier importé absents de la bibliothèque.
    pub(super) fn importer_par_fusion(&mut self, mut config: Config) {
        // Comme pour un remplacement : les images d'un autre PC n'existent pas ici.
        self.bib.oublier_images_absentes(&mut config);
        let n = self.bib.config.fusionner(config);
        self.sauver();
        self.bib.verifier_manquants();
        self.notifier(format!(
            "{} {}.",
            crate::texte::nb_jeux(n),
            crate::texte::mot(n, "importé", "importés")
        ));
    }

    /// Remplace bibliothèque et réglages par ceux d'un fichier importé.
    pub(super) fn importer_par_remplacement(&mut self, config: Config, ctx: &egui::Context) {
        self.remplacer_config(config, ctx);
        self.notifier("Bibliothèque importée.");
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    fn fichier_import(nom: &str, jeux: &str) -> std::path::PathBuf {
        let chemin =
            std::env::temp_dir().join(format!("omni_import_{nom}_{}.json", std::process::id()));
        std::fs::write(&chemin, format!(r#"{{"version":6,"jeux":[{jeux}]}}"#)).unwrap();
        chemin
    }

    #[test]
    fn la_fusion_oublie_les_images_d_un_autre_pc() {
        let mut app = app_de_test("fusion_images", config_de_reference());
        let presente = app.bib.dossiers.jaquettes.join("presente.png");
        std::fs::write(&presente, b"x").unwrap();
        let fichier = fichier_import(
            "fusion_images",
            r#"{"id":50,"nom":"Venu d'ailleurs","exe":"C:/Autre/ailleurs.exe",
                "jaquette":"absente.png","banniere":"presente.png","icone_perso":"autre.ico"}"#,
        );
        app.lire_import(&fichier);
        let Some(Dialogue::Importer { config, .. }) = app.dialogue.take() else {
            panic!("la boîte d'import devrait être ouverte");
        };
        app.importer_par_fusion(*config);
        let jeu = app
            .bib
            .config
            .jeux
            .iter()
            .find(|j| j.nom == "Venu d'ailleurs")
            .expect("jeu fusionné");
        assert_eq!(jeu.jaquette, None, "image absente ici");
        assert_eq!(jeu.icone_perso, None, "icône absente ici");
        assert_eq!(
            jeu.banniere.as_deref(),
            Some("presente.png"),
            "image présente gardée"
        );
    }

    #[test]
    fn l_import_ecarte_les_programmes_qui_ne_sont_pas_des_exe() {
        let mut app = app_de_test("import_non_exe", config_de_reference());
        let fichier = fichier_import(
            "non_exe",
            r#"{"id":1,"nom":"Bon","exe":"C:/Jeux/bon.exe"},
               {"id":2,"nom":"Script","exe":"C:/Jeux/lance.bat"}"#,
        );
        app.lire_import(&fichier);
        let Some(Dialogue::Importer { config, .. }) = &app.dialogue else {
            panic!("la boîte d'import devrait être ouverte");
        };
        let noms: Vec<&str> = config.jeux.iter().map(|j| j.nom.as_str()).collect();
        assert_eq!(noms, ["Bon"]);
        let n = app.notification.as_ref().unwrap();
        assert!(
            n.texte.starts_with("1 jeu ignoré\u{a0}: son programme"),
            "{}",
            n.texte
        );
        let _ = std::fs::remove_file(fichier);
    }

    #[test]
    fn un_import_sain_n_est_pas_modifie() {
        let mut app = app_de_test("import_sain", config_de_reference());
        let fichier = fichier_import("sain", r#"{"id":1,"nom":"Bon","exe":"C:/Jeux/bon.exe"}"#);
        app.lire_import(&fichier);
        assert!(matches!(app.dialogue, Some(Dialogue::Importer { .. })));
        assert!(app.notification.is_none());
        let _ = std::fs::remove_file(fichier);
    }
}
