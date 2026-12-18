// Pas de console noire au lancement sous Windows (équivalent de --noconsole).
#![cfg_attr(windows, windows_subsystem = "windows")]
// Chaque bloc `unsafe` dit, dans un commentaire SAFETY, pourquoi il est sûr.
#![warn(clippy::undocumented_unsafe_blocks)]

mod app;
mod astuces;
mod bibliotheque;
mod config;
mod corbeille;
mod icons;
mod instance;
mod journal;
mod maj;
mod manette;
mod partie;
mod platform;
mod raccourci;
mod reseau;
mod sauvegarde;
mod scan;
mod sons;
mod stats;
mod steamgriddb;
mod texte;
mod theme;
mod transfert;
mod verif_import;

use eframe::egui;

const TITRE: &str = "Omni Launcher";

fn main() -> eframe::Result<()> {
    // Journal et crochet de panique avant tout : une erreur du verrou ou une
    // panique au démarrage y sont notées.
    let dossiers = config::Dossiers::detecter();
    let racine = dossiers.racine.clone();
    let chemin_fenetre = dossiers.fenetre.clone();
    journal::initialiser(&racine);
    journal::installer_crochet_panique();

    // Gardé jusqu'à la fin de `main`, donc de la session.
    let _verrou = match instance::verrouiller(&instance::nom_verrou(&racine)) {
        Ok(Some(verrou)) => Some(verrou),
        Ok(None) => {
            instance::montrer_fenetre_existante(TITRE);
            return Ok(());
        }
        // Sans verrou, mieux vaut ouvrir le launcher que refuser de démarrer.
        Err(e) => {
            journal::erreur("Verrou d'instance unique", &e);
            None
        }
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITRE)
        .with_inner_size(theme::TAILLE_FENETRE)
        .with_min_inner_size(theme::TAILLE_MIN_FENETRE)
        .with_drag_and_drop(true);

    if let Some(icone) = charger_icone_fenetre() {
        viewport = viewport.with_icon(icone);
    }

    let options = eframe::NativeOptions {
        viewport,
        // Mémorise taille et position de la fenêtre entre deux sessions.
        persist_window: true,
        // Dans `donnees\` (mode portable), pas dans %APPDATA%.
        persistence_path: Some(chemin_fenetre),
        ..Default::default()
    };

    let resultat = eframe::run_native(
        TITRE,
        options,
        Box::new(|cc| {
            theme::initialiser(&cc.egui_ctx);
            Ok(Box::new(app::App::nouveau(&cc.egui_ctx, dossiers)))
        }),
    );
    // Sans console, un OpenGL indisponible fermerait le launcher sans un mot.
    if let Err(e) = &resultat {
        journal::erreur("Démarrage de la fenêtre", e);
        platform::boite_erreur(
            TITRE,
            &journal::message_echec_demarrage(e, &journal::chemin_du_journal(&racine)),
        );
    }
    resultat
}

/// Icône de la fenêtre : celle intégrée à la compilation, sinon un
/// `omni_launcher.ico` posé à côté de l'exécutable.
fn charger_icone_fenetre() -> Option<std::sync::Arc<egui::IconData>> {
    #[cfg(icone_integree)]
    let octets: Option<Vec<u8>> = Some(include_bytes!("../omni_launcher.ico").to_vec());
    #[cfg(not(icone_integree))]
    let octets: Option<Vec<u8>> = None;

    let octets = match octets {
        Some(o) => o,
        None => std::fs::read(
            std::env::current_exe()
                .ok()?
                .parent()?
                .join("omni_launcher.ico"),
        )
        .ok()?,
    };
    let img = image::load_from_memory(&octets).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(std::sync::Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}
