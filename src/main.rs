// Pas de console noire au lancement sous Windows (équivalent de --noconsole).
#![cfg_attr(windows, windows_subsystem = "windows")]
// Chaque bloc `unsafe` dit, dans un commentaire SAFETY, pourquoi il est sûr.
#![warn(clippy::undocumented_unsafe_blocks)]

mod app;
mod astuces;
mod bibliotheque;
mod config;
mod corbeille;
mod ecriture;
mod icons;
mod installation;
mod instance;
mod journal;
mod langue;
mod ligne_de_commande;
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

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let demande = ligne_de_commande::lire(&arguments);

    // Gardé jusqu'à la fin de `main`, donc de la session.
    let nom_verrou = instance::nom_verrou(&racine);
    let verrou = if ligne_de_commande::apres_mise_a_jour(&arguments) {
        attendre_verrou(&nom_verrou)
    } else {
        instance::verrouiller(&nom_verrou)
    };
    let _verrou = match verrou {
        Ok(Some(verrou)) => Some(verrou),
        Ok(None) => {
            confier_a_l_instance_ouverte(&racine, demande);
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
            Ok(Box::new(app::App::nouveau(&cc.egui_ctx, dossiers, demande)))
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

/// Durée pendant laquelle un launcher relancé après une mise à jour attend que
/// le précédent ait quitté.
const ATTENTE_RELANCE: std::time::Duration = std::time::Duration::from_secs(15);
const PAUSE_RELANCE: std::time::Duration = std::time::Duration::from_millis(200);

/// Prend le verrou dès que le launcher précédent le lâche.
fn attendre_verrou(nom: &str) -> Result<Option<instance::Verrou>, String> {
    let debut = std::time::Instant::now();
    loop {
        match instance::verrouiller(nom) {
            Ok(None) if debut.elapsed() < ATTENTE_RELANCE => std::thread::sleep(PAUSE_RELANCE),
            autre => return autre,
        }
    }
}

/// Une seconde ouverture ne reste pas : elle passe la main à la première. Pour
/// un jeu à lancer, la fenêtre n'a pas besoin de revenir devant.
fn confier_a_l_instance_ouverte(
    racine: &std::path::Path,
    demande: Option<ligne_de_commande::Demande>,
) {
    match demande {
        Some(ligne_de_commande::Demande::Lancer(id)) => {
            if let Err(e) = instance::deposer_demande(racine, id) {
                journal::erreur("Demande de lancement", e);
            }
        }
        None => instance::montrer_fenetre_existante(TITRE),
    }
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
