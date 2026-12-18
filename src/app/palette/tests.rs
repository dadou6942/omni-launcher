//! Tests de la palette de commandes.

use super::*;

use crate::app::essais::{app_de_test, config_de_reference, verifier_reference};

fn lignes(entrees: &[EntreePalette]) -> String {
    entrees
        .iter()
        .map(|e| format!("  {} | {} | {:?}\n", e.libelle, e.raccourci, e.action))
        .collect()
}

/// Commandes de la palette, dans l'ordre : sans saisie, avec un jeu
/// sélectionné, puis en tapant le nom d'un jeu.
#[test]
fn commandes_de_la_palette_figees() {
    let mut app = app_de_test("palette", config_de_reference());
    let mut texte = format!("[sans saisie]\n{}", lignes(&app.resultats_palette("")));
    app.palette = Some(EtatPalette::pour(Some(1)));
    texte += &format!(
        "[jeu 1 sélectionné, « favoris »]\n{}",
        lignes(&app.resultats_palette("favoris"))
    );
    app.palette = None;
    texte += &format!("[« foret »]\n{}", lignes(&app.resultats_palette("foret")));
    texte += &format!(
        "[« theme o »]\n{}",
        lignes(&app.resultats_palette("theme o"))
    );
    verifier_reference("src/app/palette_reference.txt", &texte);
}

/// Exécute l'entrée de la palette qui porte exactement ce libellé.
fn lancer_entree(app: &mut App, libelle: &str) {
    let entree = app
        .resultats_palette(libelle)
        .into_iter()
        .find(|e| e.libelle == libelle)
        .unwrap_or_else(|| panic!("entrée absente de la palette : {libelle}"));
    app.executer(entree.action, &egui::Context::default());
}

#[test]
fn les_reglages_du_menu_plein_ecran_sont_aussi_dans_la_palette() {
    use crate::config::{Glyphes, StylePleinEcran};
    let mut app = app_de_test("palette_reglages", config_de_reference());
    let sons = app.bib.config.sons;
    lancer_entree(
        &mut app,
        &format!(
            "Sons de navigation : {}",
            if sons { "désactiver" } else { "activer" }
        ),
    );
    assert_eq!(app.bib.config.sons, !sons);

    lancer_entree(&mut app, "Style du plein écran : Grille");
    assert_eq!(app.bib.config.style_plein_ecran, StylePleinEcran::Grille);
    lancer_entree(&mut app, "Boutons affichés : PlayStation");
    assert_eq!(app.bib.config.glyphes, Glyphes::PlayStation);
    lancer_entree(&mut app, "Couleur d'accent : Bleu");
    assert_eq!(app.bib.config.accent_perso, Some([0x5a, 0xa9, 0xff]));
    lancer_entree(&mut app, "Couleur d'accent : celle du thème");
    assert_eq!(app.bib.config.accent_perso, None);
    lancer_entree(&mut app, "Taille des tuiles : 180 px");
    assert_eq!(app.bib.config.taille_tuile, 180.0);
}

#[test]
fn la_palette_gere_les_tags_partout_et_la_restauration() {
    let mut app = app_de_test("palette_tags_sauv", config_de_reference());
    let tag = app.bib.config.tags()[0].0.clone();
    lancer_entree(&mut app, &format!("Collection : renommer « {tag} »"));
    assert!(matches!(&app.dialogue, Some(Dialogue::RenommerTag { ancien, .. }) if *ancien == tag));
    lancer_entree(&mut app, &format!("Collection : supprimer « {tag} »"));
    assert!(matches!(&app.dialogue, Some(Dialogue::SupprimerTag(t)) if *t == tag));

    app.sauvegardes = vec![
        InfoSauvegarde {
            chemin: PathBuf::from("a.json"),
            date: 1_700_000_000,
            nb_jeux: Some(3),
        },
        InfoSauvegarde {
            chemin: PathBuf::from("b.json"),
            date: 1_600_000_000,
            nb_jeux: None,
        },
    ];
    let restaurations: Vec<_> = app
        .resultats_palette("restaurer")
        .into_iter()
        .map(|e| e.action)
        .collect();
    assert_eq!(
        restaurations.len(),
        1,
        "une sauvegarde illisible n'est pas proposée"
    );
    app.executer(restaurations[0].clone(), &egui::Context::default());
    assert!(matches!(&app.dialogue, Some(Dialogue::Restaurer(s)) if s.nb_jeux == Some(3)));
}

/// Nom du jeu dont la palette propose les actions, juste ouverte.
fn jeu_de_la_palette(app: &mut App) -> Option<String> {
    app.executer(Action::Palette, &egui::Context::default());
    let premiere = app.resultats_palette("jouer").into_iter().next()?;
    app.palette = None;
    premiere
        .libelle
        .strip_suffix(" : jouer")
        .map(str::to_string)
}

#[test]
fn en_grille_la_palette_ne_propose_pas_d_entree_morte() {
    let mut app = app_de_test("palette_grille", config_de_reference());
    app.bib.config.style_plein_ecran = crate::config::StylePleinEcran::Grille;
    app.mode_tv = true;
    app.tv.retrouver_jeu(1);
    app.executer(Action::Palette, &egui::Context::default());
    let mortes: Vec<String> = app
        .resultats_palette("")
        .into_iter()
        .filter(|e| {
            matches!(
                e.action,
                Action::AllerSection(_)
                    | Action::Ouvrir(_)
                    | Action::DebuterRenommage(_)
                    | Action::SaisirCle
            )
        })
        .map(|e| e.libelle)
        .collect();
    assert!(mortes.is_empty(), "{mortes:?}");
    assert!(!app.resultats_palette("Thème").is_empty());
}

#[test]
fn la_palette_vise_le_jeu_que_l_ecran_montre() {
    use crate::config::StylePleinEcran;
    let mut app = app_de_test("palette_jeu_vise", config_de_reference());
    assert_eq!(jeu_de_la_palette(&mut app), None);
    app.selection = Some(1);
    assert_eq!(jeu_de_la_palette(&mut app).as_deref(), Some("Cité Néon"));

    // Au menu XMB, la sélection du bureau ne compte plus : c'est le jeu
    // sous le curseur (le premier par ordre alphabétique).
    app.mode_tv = true;
    assert_eq!(
        jeu_de_la_palette(&mut app).as_deref(),
        Some("aventure polaire")
    );
    // En Grille non plus.
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.tv.retrouver_jeu(3);
    assert_eq!(jeu_de_la_palette(&mut app).as_deref(), Some("Forêt Perdue"));
}

#[test]
fn retablir_l_icone_n_est_propose_qu_avec_une_icone_choisie() {
    let mut app = app_de_test("palette_icone", config_de_reference());
    app.palette = Some(EtatPalette::pour(Some(1)));
    let existe = |app: &App| {
        app.resultats_palette("icone")
            .iter()
            .any(|e| e.libelle.contains("rétablir l'icône"))
    };
    app.bib.config.jeu_mut(1).unwrap().icone_perso = None;
    assert!(!existe(&app));
    app.bib.config.jeu_mut(1).unwrap().icone_perso = Some("1.png".into());
    assert!(existe(&app));
}

#[test]
fn palette_limitee_au_maximum_de_resultats() {
    let mut config = Config::default();
    for i in 0..RESULTATS_MAX + 40 {
        let id = config.nouvel_id();
        let exe = PathBuf::from(format!("C:/{i}.exe"));
        config
            .jeux
            .push(Jeu::nouveau(id, format!("Jeu {i}"), exe, None));
    }
    let app = app_de_test("palette_max", config);
    assert_eq!(app.resultats_palette("jeu").len(), RESULTATS_MAX);
}

#[test]
fn tous_les_mots_doivent_correspondre() {
    assert!(correspond("Vérifier les mises à jour", "mises jour"));
    assert!(correspond("Vérifier les mises à jour", "VÉRIFIER"));
    assert!(correspond("Thème : Clair", "theme"));
    assert!(!correspond("Vérifier les mises à jour", "mises tags"));
    assert!(correspond("Quitter", ""));
}

#[test]
fn la_selection_se_retrouve_dans_la_palette() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("palette_selection", config_de_reference());
    app.selection = Some(3);
    app.executer(Action::Palette, &ctx);
    let nom = app.bib.jeu(3).unwrap().nom.clone();
    lancer_entree(&mut app, &format!("{nom} : ajouter à la sélection"));
    assert_eq!(app.groupe(), [3]);
    lancer_entree(&mut app, "Sélection : statut « Abandonné »");
    assert_eq!(app.bib.jeu(3).unwrap().statut, Statut::Abandonne);
    lancer_entree(&mut app, "Sélection : collections");
    assert!(matches!(app.dialogue, Some(Dialogue::TagsSelection { .. })));
    app.dialogue = None;
    lancer_entree(&mut app, "Tout désélectionner");
    assert!(app.groupe().is_empty());
    let restes: Vec<String> = app
        .resultats_palette("Sélection")
        .into_iter()
        .map(|e| e.libelle)
        .filter(|l| l.starts_with("Sélection :"))
        .collect();
    assert!(restes.is_empty(), "{restes:?}");
}

#[test]
fn le_menu_du_jeu_au_clavier_ne_montre_que_ses_actions() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("palette_menu_jeu", config_de_reference());
    app.executer(Action::MenuJeu(3), &ctx);
    let nom = app.bib.jeu(3).unwrap().nom.clone();
    let libelles: Vec<String> = app
        .resultats_palette("")
        .into_iter()
        .map(|e| e.libelle)
        .collect();
    assert!(!libelles.is_empty());
    let autres: Vec<&String> = libelles
        .iter()
        .filter(|l| !l.starts_with(&format!("{nom} :")))
        .collect();
    assert!(autres.is_empty(), "{autres:?}");
    // Taper filtre encore, parmi les actions du jeu.
    let renommer = app.resultats_palette("renommer");
    assert_eq!(renommer.len(), 1);
    assert_eq!(renommer[0].raccourci, "F2");
}

#[test]
fn la_palette_dit_jouer_et_parametres() {
    let mut app = app_de_test("palette_mots", config_de_reference());
    app.selection = Some(1);
    app.executer(Action::Palette, &egui::Context::default());
    let mut textes: Vec<String> = app
        .resultats_palette("a")
        .into_iter()
        .map(|e| e.libelle)
        .collect();
    textes.extend(RACCOURCIS.iter().map(|(_, effet)| effet.to_string()));
    for mot in [
        "Lancer",
        "lancer",
        "Réglages",
        "réglages",
        "Configuration",
        "Options",
    ] {
        let fautifs: Vec<&String> = textes.iter().filter(|t| t.contains(mot)).collect();
        assert!(fautifs.is_empty(), "{mot} : {fautifs:?}");
    }
}

#[test]
fn l_historique_d_un_jeu_joue_est_dans_la_palette() {
    let mut app = app_de_test("palette_historique", config_de_reference());
    for (id, attendu) in [(1, true), (3, false)] {
        app.selection = Some(id);
        app.executer(Action::Palette, &egui::Context::default());
        let trouve = app
            .resultats_palette("historique")
            .iter()
            .any(|e| matches!(e.action, Action::Historique(i) if i == id));
        assert_eq!(trouve, attendu, "jeu {id}");
    }
}

#[test]
fn la_palette_propose_d_annuler_la_recuperation_des_images_tant_qu_elle_tourne() {
    let app = app_de_test("palette_lot", config_de_reference());
    let libelles = |app: &App| -> Vec<String> {
        app.entrees_generales()
            .into_iter()
            .map(|e| e.libelle)
            .collect()
    };
    assert!(libelles(&app).contains(&"Récupérer les images manquantes".to_string()));
    assert!(!libelles(&app).contains(&"Annuler la récupération des images".to_string()));

    let mut app = app;
    app.lot_visuels = Some(crate::app::visuels::lot_factice());
    assert!(libelles(&app).contains(&"Annuler la récupération des images".to_string()));
    assert!(!libelles(&app).contains(&"Récupérer les images manquantes".to_string()));
}
