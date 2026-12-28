//! Recherche d'une nouvelle version et son affichage. La recherche se fait en
//! arrière-plan ; au démarrage, un échec reste silencieux (pas de réseau, par
//! exemple).

use super::*;
use crate::installation;
use crate::maj::{self, Publication};

type ResultatMaj = Result<Option<Publication>, String>;

pub(super) enum EtatMaj {
    Inconnu,
    Recherche {
        manuelle: bool,
        reception: Receiver<ResultatMaj>,
    },
    AJour,
    Disponible(Publication),
    /// Le nouvel exécutable se télécharge puis prend la place de l'ancien.
    Installation {
        version: String,
        /// Emplacement du launcher avant le remplacement : il ne se relit pas
        /// après, car Windows peut annoncer le nom de l'exemplaire renommé.
        courant: PathBuf,
        reception: Receiver<Result<(), String>>,
    },
    /// Installée : elle sert au prochain démarrage.
    Installee {
        version: String,
        courant: PathBuf,
    },
    Erreur(String),
}

impl App {
    pub(super) fn chercher_maj(&mut self, ctx: &egui::Context, manuelle: bool) {
        if matches!(self.maj, EtatMaj::Recherche { .. }) {
            return;
        }
        let (tx, reception) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(maj::verifier());
            ctx.request_repaint();
        });
        self.maj = EtatMaj::Recherche {
            manuelle,
            reception,
        };
    }

    /// Télécharge la version annoncée et la met à la place du launcher. Le
    /// remplacement ne prend effet qu'au redémarrage, choisi par l'utilisateur.
    pub(super) fn installer_maj(&mut self, ctx: &egui::Context) {
        let EtatMaj::Disponible(publication) = &self.maj else {
            self.notifier("Aucune mise à jour à installer.");
            return;
        };
        let Some(url) = publication.executable.clone() else {
            self.notifier_erreur(
                "Cette version n'a pas de fichier à installer\u{a0}: ouvrez la page de téléchargement.",
            );
            return;
        };
        let version = publication.version.clone();
        let courant = match std::env::current_exe() {
            Ok(c) => c,
            Err(e) => {
                self.notifier_erreur(format!("Emplacement du launcher introuvable\u{a0}: {e}"));
                return;
            }
        };
        let (tx, reception) = channel();
        let (ctx_fil, chemin) = (ctx.clone(), courant.clone());
        std::thread::spawn(move || {
            let resultat = installation::telecharger_nouveau(&url, &chemin)
                .and_then(|nouveau| installation::remplacer(&chemin, &nouveau).map(|_| ()));
            let _ = tx.send(resultat);
            ctx_fil.request_repaint();
        });
        self.notifier(format!("Téléchargement de la version {version}…"));
        self.maj = EtatMaj::Installation {
            version,
            courant,
            reception,
        };
    }

    /// Ferme le launcher et démarre la version installée.
    pub(super) fn redemarrer_apres_maj(&mut self, ctx: &egui::Context) {
        let EtatMaj::Installee { courant, .. } = &self.maj else {
            self.notifier("Aucune mise à jour installée à démarrer.");
            return;
        };
        match installation::relancer(courant) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.notifier_erreur(e),
        }
    }

    fn suivre_installation(&mut self) {
        let EtatMaj::Installation {
            version,
            courant,
            reception,
        } = &self.maj
        else {
            return;
        };
        let resultat = match reception.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("L'installation s'est interrompue.".to_string())
            }
        };
        let (version, courant) = (version.clone(), courant.clone());
        match resultat {
            Ok(()) => {
                self.notifier_avec_bouton(
                    format!(
                        "Version {version} installée\u{a0}: elle servira au prochain démarrage."
                    ),
                    "Redémarrer maintenant",
                    Action::RedemarrerMaj,
                );
                self.maj = EtatMaj::Installee { version, courant };
            }
            Err(e) => {
                self.notifier_erreur(&e);
                self.maj = EtatMaj::Erreur(e);
            }
        }
    }

    pub(super) fn suivre_maj(&mut self) {
        self.suivre_installation();
        let EtatMaj::Recherche {
            manuelle,
            reception,
        } = &self.maj
        else {
            return;
        };
        let manuelle = *manuelle;
        let resultat = match reception.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("La recherche s'est interrompue.".to_string())
            }
        };
        self.maj = match resultat {
            Ok(Some(publication)) => EtatMaj::Disponible(publication),
            Ok(None) => EtatMaj::AJour,
            Err(e) if manuelle => EtatMaj::Erreur(e),
            Err(_) => EtatMaj::Inconnu,
        };
    }

    /// Une version est annoncée avec un fichier à installer.
    pub(super) fn maj_installable(&self) -> bool {
        matches!(&self.maj, EtatMaj::Disponible(p) if p.executable.is_some())
    }

    pub(super) fn ouvrir_page_maj(&mut self, url: &str) {
        if let Err(e) = platform::ouvrir_url(url) {
            self.notifier_erreur(e);
        }
    }

    /// Bouton de l'en-tête, visible seulement si une version est disponible.
    pub(super) fn bouton_maj(&mut self, ui: &mut egui::Ui) {
        let EtatMaj::Disponible(publication) = &self.maj else {
            return;
        };
        let p = theme::p();
        let url = publication.url.clone();
        let texte = format!("⬆  Version {} disponible", publication.version);
        if ui
            .button(RichText::new(texte).color(p.accent))
            .on_hover_text("Ouvre la page de téléchargement sur GitHub")
            .clicked()
        {
            self.ouvrir_page_maj(&url);
        }
    }

    pub(super) fn carte_maj(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = theme::p();
        ui.label(format!(
            "Version installée\u{a0}: {}",
            maj::VERSION_ACTUELLE
        ));
        match &self.maj {
            EtatMaj::Inconnu => {}
            EtatMaj::Recherche { .. } => {
                ui.label(RichText::new("Recherche en cours…").color(p.fg_muted));
            }
            EtatMaj::AJour => {
                ui.label(RichText::new("Le launcher est à jour.").color(p.fg_muted));
            }
            EtatMaj::Disponible(publication) => {
                ui.label(
                    RichText::new(format!("Version {} disponible.", publication.version))
                        .color(p.accent)
                        .strong(),
                );
            }
            EtatMaj::Installation { version, .. } => {
                let texte = format!("Installation de la version {version}…");
                ui.label(RichText::new(texte).color(p.fg_muted));
            }
            EtatMaj::Installee { version, .. } => {
                let texte =
                    format!("Version {version} installée\u{a0}: redémarrez pour l'utiliser.");
                ui.label(RichText::new(texte).color(p.accent).strong());
            }
            EtatMaj::Erreur(e) => {
                ui.label(RichText::new(e.as_str()).color(p.danger));
            }
        }
        let url = match &self.maj {
            EtatMaj::Disponible(publication) => Some(publication.url.clone()),
            _ => None,
        };
        ui.horizontal_wrapped(|ui| {
            let recherche = matches!(self.maj, EtatMaj::Recherche { .. });
            if ui
                .add_enabled(!recherche, egui::Button::new("🔄  Vérifier maintenant"))
                .clicked()
            {
                self.chercher_maj(ctx, true);
            }
            if self.maj_installable()
                && ui
                    .button("⬇  Installer la mise à jour")
                    .on_hover_text("Télécharge la version, garde l'ancienne à côté, puis propose de redémarrer")
                    .clicked()
            {
                self.installer_maj(ctx);
            }
            if matches!(self.maj, EtatMaj::Installee { .. })
                && ui.button("↻  Redémarrer maintenant").clicked()
            {
                self.redemarrer_apres_maj(ctx);
            }
            if let Some(url) = url
                && ui.button("Ouvrir la page de téléchargement").clicked()
            {
                self.ouvrir_page_maj(&url);
            }
        });
        if ui
            .checkbox(&mut self.bib.config.verifier_maj, "Vérifier au démarrage")
            .changed()
        {
            self.sauver();
        }
        ui.label(
            RichText::new(
                "Le launcher interroge GitHub. Il ne télécharge une version que si vous le demandez, et garde l'ancienne à côté.",
            )
            .small()
            .color(p.fg_muted),
        );
    }
}
