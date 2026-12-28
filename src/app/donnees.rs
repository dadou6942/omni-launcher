//! Sauvegardes, export et import de la bibliothèque.

use super::*;
use crate::config::cle_chemin;
use crate::transfert;

/// Au plus, le temps laissé à un export pour finir quand le launcher se ferme.
const ATTENTE_TRANSFERT: Duration = Duration::from_secs(20);

/// Ce que devient la bibliothèque actuelle pendant un import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ModeImport {
    /// Les jeux absents s'ajoutent aux autres.
    Fusion,
    /// Bibliothèque et réglages sont remplacés.
    Remplacement,
}

/// Résultat du fil d'export ou d'import.
pub(super) enum FinTransfert {
    Export(Result<transfert::Bilan, String>),
    Import(Box<Config>, ModeImport),
}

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

    /// À la fermeture, attend un instant la réparation qui court encore : la
    /// configuration est déjà à jour, elle ne serait plus jamais recalculée.
    pub(super) fn terminer_reparation(&mut self) {
        let Some(rx) = self.reparation_en_cours.take() else {
            return;
        };
        match rx.recv_timeout(ATTENTE_REPARATION) {
            Ok(reparations) => {
                if self.bib.appliquer_reparations(reparations) > 0 {
                    self.sauver();
                }
            }
            Err(e) => journal::erreur("Réparation des dossiers", format!("abandonnée : {e}")),
        }
    }

    /// Vrai tant que la liste des sauvegardes est en cours de lecture.
    pub(super) fn sauvegardes_en_cours_de_lecture(&self) -> bool {
        self.sauvegardes_en_lecture.is_some()
    }

    /// Remplace toute la configuration (restauration ou import).
    /// Renvoie `false` quand rien n'a été remplacé.
    pub(super) fn remplacer_config(&mut self, mut nouvelle: Config, ctx: &egui::Context) -> bool {
        // Les numéros de jeux changent : le temps d'une partie en cours irait
        // à un autre jeu.
        if !self.parties.is_empty() {
            self.notifier_erreur(
                "Une partie est en cours : terminez-la avant de remplacer la bibliothèque.",
            );
            return false;
        }
        // La copie de sécurité reprend `config.json` : il doit être à jour.
        self.ecrivain.vider();
        if let Err(e) = sauvegarde::sauvegarde_immediate(&self.bib.dossiers, "avant-remplacement") {
            self.notifier_erreur(format!(
                "Copie de sécurité impossible, opération annulée\u{a0}: {e}"
            ));
            return false;
        }
        self.bib.oublier_images_absentes(&mut nouvelle);
        self.bib.config = nouvelle;
        self.oublier_retraits();
        self.section = Section::Tout;
        self.filtre_statut = None;
        self.selection = None;
        self.selectionnes.clear();
        self.renommage = None;
        self.icones.tout_invalider();
        self.bib.verifier_manquants();
        self.appliquer_theme(ctx);
        self.sauver();
        self.rafraichir_sauvegardes();
        true
    }

    pub(super) fn exporter(&mut self, ctx: &egui::Context) {
        let Some(dossier) = rfd::FileDialog::new()
            .set_title("Où exporter la bibliothèque\u{a0}?")
            .pick_folder()
        else {
            return;
        };
        self.exporter_dans(dossier, ctx);
    }

    /// Exporte la bibliothèque et ses images dans un nouveau dossier de
    /// `parent`. Les copies se font dans un fil.
    pub(super) fn exporter_dans(&mut self, parent: PathBuf, ctx: &egui::Context) {
        let (config, donnees) = (self.bib.config.clone(), self.bib.dossiers.clone());
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.lancer_transfert("Export en cours…", ctx, move || {
            FinTransfert::Export(transfert::exporter(&config, &donnees, &parent, &date))
        });
    }

    /// Importe les jeux d'un fichier. Ses images, s'il en a, sont d'abord
    /// copiées dans un fil.
    pub(super) fn lancer_import(
        &mut self,
        mut config: Config,
        source: Option<PathBuf>,
        mode: ModeImport,
        ctx: &egui::Context,
    ) {
        let Some(source) = source else {
            self.finir_import(config, mode, ctx);
            return;
        };
        if mode == ModeImport::Fusion {
            // Les jeux déjà là gardent leurs images : celles du fichier ne
            // serviraient à rien.
            let connus = self.bib.cles_exes();
            config
                .jeux
                .retain(|j| !connus.contains(&cle_chemin(&j.exe)));
        }
        let donnees = self.bib.dossiers.clone();
        self.lancer_transfert("Import en cours…", ctx, move || {
            let config = transfert::recuperer_images(config, &source, &donnees);
            FinTransfert::Import(Box::new(config), mode)
        });
    }

    fn finir_import(&mut self, config: Config, mode: ModeImport, ctx: &egui::Context) {
        match mode {
            ModeImport::Fusion => self.importer_par_fusion(config),
            ModeImport::Remplacement => self.importer_par_remplacement(config, ctx),
        }
    }

    fn lancer_transfert(
        &mut self,
        annonce: &str,
        ctx: &egui::Context,
        travail: impl FnOnce() -> FinTransfert + Send + 'static,
    ) {
        if self.transfert.is_some() {
            self.notifier("Un export ou un import est déjà en cours.");
            return;
        }
        let (envoi, reception) = channel();
        let ctx = ctx.clone();
        let lancement = std::thread::Builder::new()
            .name("transfert".into())
            .spawn(move || {
                let _ = envoi.send(travail());
                ctx.request_repaint();
            });
        match journal::noter("Export ou import", lancement) {
            Ok(_) => {
                self.transfert = Some(reception);
                self.notifier(annonce);
            }
            Err(e) => self.notifier_erreur(format!("Opération impossible\u{a0}: {e}")),
        }
    }

    /// Prend le résultat de l'export ou de l'import en cours dès qu'il arrive.
    pub(super) fn suivre_transfert(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.transfert else { return };
        let fin = match rx.try_recv() {
            Ok(fin) => fin,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.transfert = None;
                self.notifier_erreur("L'export ou l'import s'est interrompu.");
                return;
            }
        };
        self.transfert = None;
        match fin {
            FinTransfert::Export(resultat) => self.annoncer_export(resultat),
            FinTransfert::Import(config, mode) => self.finir_import(*config, mode, ctx),
        }
    }

    fn annoncer_export(&mut self, resultat: Result<transfert::Bilan, String>) {
        match resultat {
            Ok(bilan) => self.notifier(format!(
                "Bibliothèque exportée dans {}\u{a0}: {}, {}.",
                bilan.dossier.display(),
                crate::texte::nb_jeux(bilan.jeux),
                crate::texte::compte(bilan.images, "image", "images")
            )),
            Err(e) => self.notifier_erreur(format!("Export impossible\u{a0}: {e}")),
        }
    }

    /// À la fermeture : laisse un export se terminer, plutôt qu'un dossier à
    /// moitié rempli. Un import interrompu n'a rien changé à la bibliothèque.
    pub(super) fn attendre_transfert(&mut self) {
        let Some(rx) = self.transfert.take() else {
            return;
        };
        if let Ok(FinTransfert::Export(Err(e))) = rx.recv_timeout(ATTENTE_TRANSFERT) {
            journal::erreur("Export", e);
        }
    }

    pub(super) fn choisir_import(&mut self) {
        let Some(chemin) = rfd::FileDialog::new()
            .set_title("Importer une bibliothèque")
            .add_filter("Bibliothèque Omni Launcher", &["json"])
            .pick_file()
        else {
            return;
        };
        self.lire_import(&chemin);
    }

    pub(super) fn lire_import(&mut self, chemin: &std::path::Path) {
        match sauvegarde::lire(chemin) {
            Ok(mut config) => {
                let ecartes = ecarter_programmes_douteux(&mut config);
                self.dialogue = Some(Dialogue::Importer {
                    nouveaux: self.bib.compter_nouveaux(&config),
                    config: Box::new(config),
                    fichier: chemin
                        .file_name()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    images: transfert::dossier_d_images(chemin),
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
            Ok(mut config) => {
                let ecartes = ecarter_programmes_douteux(&mut config);
                if self.remplacer_config(config, ctx) {
                    self.notifier(message_restauration(ecartes.len()));
                }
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
        if self.remplacer_config(config, ctx) {
            self.notifier("Bibliothèque importée.");
        }
    }
}

/// Retire d'une configuration venue d'un fichier les jeux dont le programme
/// n'est pas un `.exe`, et le note au journal.
fn ecarter_programmes_douteux(config: &mut Config) -> Vec<String> {
    let ecartes = verif_import::ecarter_non_exe(config);
    if !ecartes.is_empty() {
        journal::info(format!(
            "Import\u{a0}: {} {}, programme autre qu'un .exe\u{a0}: {}",
            crate::texte::nb_jeux(ecartes.len()),
            crate::texte::mot(ecartes.len(), "écarté", "écartés"),
            ecartes.join(", ")
        ));
    }
    ecartes
}

fn message_restauration(ecartes: usize) -> String {
    if ecartes == 0 {
        return "Sauvegarde restaurée.".into();
    }
    format!(
        "Sauvegarde restaurée\u{a0}; {} {}\u{a0}: {} programme n'est pas un .exe.",
        crate::texte::nb_jeux(ecartes),
        crate::texte::mot(ecartes, "ignoré", "ignorés"),
        crate::texte::mot(ecartes, "son", "leur")
    )
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    #[test]
    fn remplacer_la_bibliotheque_est_refuse_pendant_une_partie() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("remplacement_en_partie", config_de_reference());
        let (_, reception) = std::sync::mpsc::channel();
        app.parties.push(crate::app::PartieEnCours {
            id: 1,
            nom: "Cité Néon".into(),
            debut: None,
            reception,
            dernier_vu: Arc::new(AtomicU64::new(0)),
            dernier_point: Instant::now(),
        });
        let avant = app.bib.config.jeux.len();
        app.importer_par_remplacement(Config::default(), &ctx);
        assert_eq!(app.bib.config.jeux.len(), avant, "rien n'est remplacé");
        let message = app.notification.as_ref().expect("message").texte.clone();
        assert!(message.contains("partie est en cours"), "{message}");
        assert!(!message.contains("importée"), "{message}");
    }

    #[test]
    fn restaurer_une_sauvegarde_ecarte_les_programmes_autres_qu_un_exe() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("restauration_script", config_de_reference());
        let fichier = fichier_import(
            "restauration_script",
            r#"{"id":50,"nom":"Script","exe":"C:/Autre/lance.bat"},
               {"id":51,"nom":"Vrai","exe":"C:/Autre/vrai.exe"}"#,
        );
        app.restaurer_sauvegarde(&fichier, &ctx);
        let noms: Vec<&str> = app.bib.config.jeux.iter().map(|j| j.nom.as_str()).collect();
        assert!(!noms.contains(&"Script"), "{noms:?}");
        assert!(noms.contains(&"Vrai"), "{noms:?}");
    }

    #[test]
    fn fermer_attend_la_reparation_des_dossiers_en_cours() {
        let mut app = app_de_test("reparation_fermeture", config_de_reference());
        let ancien = PathBuf::from("C:/Jeux/Collection");
        let nouveau = PathBuf::from("C:/Jeux/Collection/Neon");
        app.bib.config.jeu_mut(1).unwrap().cible_suppression = Some(ancien.clone());
        let (envoi, reception) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let _ = envoi.send(vec![crate::bibliotheque::Reparation::pour_test(
                1, ancien, nouveau,
            )]);
        });
        app.reparation_en_cours = Some(reception);
        app.terminer_reparation();
        assert!(app.reparation_en_cours.is_none());
        assert_eq!(
            app.bib.jeu(1).unwrap().cible_suppression,
            Some(PathBuf::from("C:/Jeux/Collection/Neon")),
            "la réparation attendue est appliquée"
        );
    }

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

    /// Attend la fin de l'export ou de l'import en cours.
    fn finir_transfert(app: &mut App) {
        let ctx = egui::Context::default();
        let debut = Instant::now();
        while app.transfert.is_some() {
            assert!(debut.elapsed() < Duration::from_secs(10), "trop long");
            app.suivre_transfert(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn exporter_puis_importer_ramene_les_images() {
        let ctx = egui::Context::default();
        let mut ici = app_de_test("export_images", config_de_reference());
        let jaquettes = ici.bib.dossiers.jaquettes.clone();
        std::fs::write(jaquettes.join("ma_jaquette.png"), b"image").unwrap();
        ici.bib.config.jeu_mut(1).unwrap().jaquette = Some("ma_jaquette.png".into());
        let racine = ici.bib.dossiers.racine.clone();
        ici.exporter_dans(racine.clone(), &ctx);
        finir_transfert(&mut ici);
        let message = ici.notification.as_ref().unwrap().texte.clone();
        assert!(message.contains("1 image"), "{message}");

        let dossier = std::fs::read_dir(&racine)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.display().to_string().contains("omni_launcher_"))
            .expect("dossier exporté");
        let mut ailleurs = app_de_test("import_images", Config::default());
        ailleurs.lire_import(&dossier.join(transfert::FICHIER));
        let Some(Dialogue::Importer { config, images, .. }) = ailleurs.dialogue.take() else {
            panic!("la boîte d'import devrait être ouverte");
        };
        ailleurs.lancer_import(*config, images, ModeImport::Fusion, &ctx);
        finir_transfert(&mut ailleurs);
        let jaquettes: Vec<&str> = ailleurs
            .bib
            .config
            .jeux
            .iter()
            .filter_map(|j| j.jaquette.as_deref())
            .collect();
        assert_eq!(jaquettes, ["ma_jaquette.png"]);
        let copie = ailleurs.bib.dossiers.jaquettes.join("ma_jaquette.png");
        assert_eq!(std::fs::read(copie).unwrap(), b"image");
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
