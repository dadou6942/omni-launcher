//! Sauvegardes, export et import de la bibliothèque.

use super::*;

impl App {
    pub(super) fn rafraichir_sauvegardes(&mut self) {
        self.sauvegardes = sauvegarde::lister(&self.bib.dossiers.sauvegardes);
    }

    /// Remplace toute la configuration (restauration ou import).
    pub(super) fn remplacer_config(&mut self, mut nouvelle: Config, ctx: &egui::Context) {
        if let Err(e) = sauvegarde::sauvegarde_immediate(&self.bib.dossiers, "avant-remplacement") {
            self.notifier_erreur(format!(
                "Copie de sécurité impossible, opération annulée : {e}"
            ));
            return;
        }
        self.bib.oublier_images_absentes(&mut nouvelle);
        self.bib.config = nouvelle;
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
                "Bibliothèque exportée ({} jeux).",
                self.bib.config.jeux.len()
            )),
            Err(e) => self.notifier_erreur(format!("Export impossible : {e}")),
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
            Ok(config) => {
                self.dialogue = Some(Dialogue::Importer {
                    nouveaux: self.bib.compter_nouveaux(&config),
                    config: Box::new(config),
                    fichier: chemin
                        .file_name()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                });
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
    pub(super) fn importer_par_fusion(&mut self, config: Config) {
        let n = self.bib.config.fusionner(config);
        self.sauver();
        self.bib.verifier_manquants();
        self.notifier(format!("{n} jeu(x) importé(s)."));
    }

    /// Remplace bibliothèque et réglages par ceux d'un fichier importé.
    pub(super) fn importer_par_remplacement(&mut self, config: Config, ctx: &egui::Context) {
        self.remplacer_config(config, ctx);
        self.notifier("Bibliothèque importée.");
    }
}
