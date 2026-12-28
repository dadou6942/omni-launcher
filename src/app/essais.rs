//! Outils communs aux tests de l'interface : un état complet sur un dossier
//! temporaire, sans manette, sans réseau et sans toucher aux vraies données.

use super::*;

/// Bibliothèque de référence : dates anciennes et fixes, pour que rien ne
/// dépende du jour où les tests tournent.
const CONFIG_DE_REFERENCE: &str = r#"{"version":6,"prochain_id":5,"verifier_maj":false,"jeux":[
    {"id":1,"nom":"Cité Néon","exe":"C:/absent/cite.exe","favori":true,"ajoute_le":4000,
     "dernier_lancement":9000,"temps_jeu":7200,"nb_lancements":3,"statut":"EnCours",
     "tags":["Coop","Rétro"],"notes":"Reprendre au chapitre 3","arguments":"-fenetre",
     "sessions":[{"debut":8000,"duree":3600},{"debut":9000,"duree":3600}]},
    {"id":2,"nom":"aventure polaire","exe":"C:/absent/aventure.exe","ajoute_le":3000,
     "dernier_lancement":5000,"temps_jeu":600,"nb_lancements":1,"statut":"Termine",
     "tags":["Coop"],"sessions":[{"debut":5000,"duree":600}]},
    {"id":3,"nom":"Forêt Perdue","exe":"C:/absent/foret.exe","ajoute_le":2000,"statut":"AJouer"},
    {"id":4,"nom":"Dernier Train","exe":"C:/absent/train.exe","ajoute_le":1000,"favori":true}]}"#;

pub(super) fn config_de_reference() -> Config {
    Config::depuis_json(CONFIG_DE_REFERENCE).expect("configuration de référence valide")
}

pub(super) fn app_de_test(nom: &str, config: Config) -> App {
    let racine = std::env::temp_dir().join(format!("omni_app_{nom}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&racine);
    let (_envoi, manette) = channel();
    let mut app = App::avec_donnees(
        &egui::Context::default(),
        Dossiers::depuis_racine(racine),
        config,
        manette,
    );
    // Les essais relisent `config.json` aussitôt après une action.
    app.ecrivain = crate::ecriture::Ecrivain::synchrone();
    app
}

/// Compare un texte à sa référence enregistrée dans `src/`. Pour accepter
/// un changement voulu : `OMNI_MAJ_REFERENCES=1 cargo test`.
pub(super) fn verifier_reference(chemin_relatif: &str, obtenu: &str) {
    let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(chemin_relatif);
    if std::env::var_os("OMNI_MAJ_REFERENCES").is_some() {
        std::fs::write(&chemin, obtenu).expect("écriture de la référence");
        return;
    }
    let attendu = std::fs::read_to_string(&chemin)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        attendu == obtenu,
        "{chemin_relatif} ne correspond plus.\n--- obtenu ---\n{obtenu}"
    );
}

/// Textes dessinés par une interface, ligne par ligne et dans l'ordre.
pub(super) fn textes_dessines(mut contenu: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    fn relever(forme: &egui::Shape, textes: &mut Vec<String>) {
        match forme {
            egui::Shape::Text(t) => textes.push(t.galley.text().to_string()),
            egui::Shape::Vec(formes) => formes.iter().for_each(|f| relever(f, textes)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    theme::initialiser(&ctx);
    let entree = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut sortie = ctx.run_ui(entree, |ui| contenu(ui));
    sortie.textures_delta.clear();
    let mut textes = Vec::new();
    for forme in &sortie.shapes {
        relever(&forme.shape, &mut textes);
    }
    textes
}
