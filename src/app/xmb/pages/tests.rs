use super::*;
use crate::app::essais::{app_de_test, config_de_reference, verifier_reference};

fn ligne(e: &Element) -> String {
    let visuel = match e.visuel {
        Visuel::Jeu(id) => format!("jeu {id}"),
        Visuel::Vignette(id) => format!("vignette {id}"),
        Visuel::Glyphe(g) => g.to_string(),
    };
    let effet = match &e.effet {
        Effet::Aucun => "-".to_string(),
        Effet::Action(a) => format!("{a:?}"),
        Effet::Ouvrir(p) => format!("Ouvrir({p:?})"),
        Effet::Saisir(titre, initial, s) => format!("Saisir({titre:?}, {initial:?}, {s:?})"),
        Effet::Interne(i) => format!("{i:?}"),
    };
    format!("  {visuel} | {} | {} | {effet}", e.titre, e.detail)
}

#[test]
fn une_collection_ou_un_statut_vide_affiche_une_ligne_d_information() {
    let mut app = app_de_test("pages_vides", config_de_reference());
    let e = app.elements_page(&Page::Collection("Inexistant".into()));
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].titre, "Aucun jeu dans cette collection");
    assert!(matches!(e[0].effet, Effet::Aucun));
    for j in &mut app.bib.config.jeux {
        j.statut = crate::config::Statut::Aucun;
    }
    let e = app.elements_page(&Page::ParStatut(crate::config::Statut::Termine));
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].titre, "Aucun jeu avec ce statut");
}

fn bloc(titre: &str, elements: &[Element]) -> String {
    let lignes: Vec<String> = elements.iter().map(ligne).collect();
    format!("[{titre}]\n{}\n", lignes.join("\n"))
}

/// Tout le contenu du menu plein écran sur la bibliothèque de référence :
/// titres, détails, glyphes, effets et ordre des éléments.
#[test]
fn contenu_des_pages_fige() {
    let mut app = app_de_test("pages", config_de_reference());
    app.recherche = "coop".into();
    let racine = app.bib.dossiers.racine.display().to_string();
    let mut texte = String::new();
    for categorie in [
        Categorie::Jeux,
        Categorie::Recents,
        Categorie::Favoris,
        Categorie::Collections,
        Categorie::Parametres,
        Categorie::Quitter,
    ] {
        texte += &bloc(
            &format!("{categorie:?}"),
            &app.elements_categorie(categorie),
        );
    }
    let pages = [
        Page::Collection("Coop".into()),
        Page::Intelligente(Intelligente::AFinir),
        Page::ParStatut(Statut::EnCours),
        Page::Recherche,
        Page::OptionsJeu(1),
        Page::OptionsJeu(3),
        Page::StatutJeu(1),
        Page::TagsJeu(1),
        Page::ImagesJeu(1),
        Page::Selection,
        Page::StatutSelection,
        Page::TagsSelection,
        Page::Tri,
        Page::Bibliotheque,
        Page::DossiersDeJeux,
        Page::Apparence,
        Page::Themes,
        Page::Accents,
        Page::TaillesTuile,
        Page::PleinEcran,
        Page::StyleEcran,
        Page::ChoixGlyphes,
        Page::TaillesInterface,
        Page::Images,
        Page::Tags,
        Page::OptionsTag("Coop".into()),
        Page::Sauvegardes,
        Page::Donnees,
        Page::MisesAJour,
        Page::Statistiques,
        Page::Astuces,
        Page::Revue,
        Page::Dialogue,
        Page::Quitter,
    ];
    for p in &pages {
        let titre = format!("{p:?} : {}", app.titre_page_xmb(p));
        texte += &bloc(&titre, &app.elements_page(p));
    }
    let texte = texte
        .replace(&racine, "<donnees>")
        .replace(maj::VERSION_ACTUELLE, "<version>");
    verifier_reference("src/app/xmb/pages_reference.txt", &texte);
}

#[test]
fn le_menu_d_un_jeu_dit_toutes_ses_valeurs_et_rien_d_autre() {
    let mut app = app_de_test("pages_valeurs", config_de_reference());
    for id in [1, 3] {
        for e in app.elements_page(&Page::OptionsJeu(id)) {
            let a_une_valeur = matches!(e.effet, Effet::Ouvrir(_) | Effet::Saisir(..));
            assert!(
                !a_une_valeur || !e.detail.is_empty(),
                "jeu {id}, « {} » ne dit pas sa valeur",
                e.titre
            );
            assert_ne!(e.titre, "Trier la bibliothèque", "ne concerne pas ce jeu");
        }
    }
    // Le tri reste proposé avec les réglages de la bibliothèque.
    let reglages = app.elements_page(&Page::Bibliotheque);
    assert!(
        reglages
            .iter()
            .any(|e| matches!(&e.effet, Effet::Ouvrir(Page::Tri)))
    );
}

#[test]
fn favoris_et_recents_vides_ne_proposent_pas_d_ajouter_un_jeu() {
    let app = app_de_test("pages_vide_sans_ajout", Config::default());
    let titres = |e: Vec<Element>| e.into_iter().map(|e| e.titre).collect::<Vec<_>>();
    assert_eq!(
        titres(app.elements_categorie(Categorie::Favoris)),
        ["Aucun favori pour l'instant"]
    );
    assert_eq!(
        titres(app.elements_categorie(Categorie::Recents)),
        ["Aucun jeu lancé pour l'instant"]
    );
    // La catégorie « Jeux » garde ses boutons d'ajout.
    let jeux = titres(app.elements_categorie(Categorie::Jeux));
    assert!(jeux.contains(&"Ajouter un jeu".to_string()), "{jeux:?}");

    // Une bibliothèque garnie mais sans favori : pas de boutons non plus.
    let garnie = app_de_test("pages_garnie_sans_favori", {
        let mut c = config_de_reference();
        c.jeux.iter_mut().for_each(|j| j.favori = false);
        c
    });
    let favoris = titres(garnie.elements_categorie(Categorie::Favoris));
    assert_eq!(favoris, ["Aucun favori pour l'instant"]);
}

#[test]
fn bibliotheque_vide_et_recherche_sans_resultat() {
    let mut app = app_de_test("pages_vide", Config::default());
    let titres = |e: Vec<Element>| e.into_iter().map(|e| e.titre).collect::<Vec<_>>();
    let premiere = app.elements_categorie(Categorie::Jeux).remove(0);
    assert_eq!(premiere.titre, "Ajouter un jeu");
    assert!(
        premiere
            .detail
            .starts_with("Aucun jeu dans la bibliothèque")
    );
    assert!(
        matches!(premiere.effet, Effet::Ouvrir(_)),
        "le curseur démarre sur une ligne qui agit"
    );
    assert_eq!(
        titres(app.elements_categorie(Categorie::Collections)),
        ["Aucune collection"]
    );
    app.recherche = "zzz".into();
    assert_eq!(
        titres(app.elements_page(&Page::Recherche)),
        ["Aucun résultat pour «\u{a0}zzz\u{a0}»"]
    );
}

#[test]
fn les_lignes_qui_ouvrent_une_fenetre_windows_le_disent() {
    let mut app = app_de_test("pages_souris", config_de_reference());
    let mut vues = 0;
    for page in [
        Page::OptionsJeu(1),
        Page::Images,
        Page::Donnees,
        Page::Sauvegardes,
    ] {
        for e in app.elements_page(&page) {
            let externe = matches!(
                e.effet,
                Effet::Action(
                    Action::OuvrirEmplacement(_)
                        | Action::OuvrirPageCle
                        | Action::OuvrirDonnees
                        | Action::OuvrirSauvegardes
                        | Action::OuvrirJournal
                )
            );
            if externe {
                vues += 1;
                assert!(e.detail.contains("souris"), "{} : {}", e.titre, e.detail);
            }
        }
    }
    assert_eq!(vues, 5);
}

#[test]
fn le_jeu_tire_au_hasard_s_ouvre_sur_jouer() {
    let mut app = app_de_test("pages_hasard", config_de_reference());
    app.dialogue = Some(Dialogue::Hasard(1));
    let lignes = app.elements_page(&Page::Dialogue);
    assert!(lignes[0].visuel == Visuel::Jeu(1), "le jeu se voit");
    let titres: Vec<&str> = lignes[1..].iter().map(|e| e.titre.as_str()).collect();
    assert_eq!(titres, ["Jouer", "Un autre", "Annuler"]);
    assert_eq!(super::super::focus_de_depart(&lignes), 1);
}

#[test]
fn les_collections_du_menu_ne_se_repetent_pas() {
    let app = app_de_test("pages_doublons", config_de_reference());
    let titres: Vec<String> = app
        .elements_collections()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    for statut in ["En cours", "Terminé"] {
        assert!(titres.iter().any(|t| t == statut), "{statut} : {titres:?}");
    }
    for doublon in ["À finir", "Terminés"] {
        assert!(
            !titres.iter().any(|t| t == doublon),
            "{doublon} : {titres:?}"
        );
    }
    assert!(titres.iter().any(|t| t == "Jamais lancés"));
}

#[test]
fn la_selection_se_compose_et_s_edite_dans_le_menu() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("pages_selection", config_de_reference());
    app.mode_tv = true;
    app.selection = Some(1);
    let titres = |app: &mut App, page: Page| -> Vec<String> {
        app.elements_page(&page)
            .into_iter()
            .map(|e| e.titre)
            .collect()
    };
    let options = titres(&mut app, Page::OptionsJeu(3));
    assert!(
        options.iter().any(|t| t == "Ajouter à la sélection"),
        "{options:?}"
    );
    assert!(!options.iter().any(|t| t == "Sélection"));
    app.executer(Action::BasculerSelection(3), &ctx);
    app.executer(Action::BasculerSelection(2), &ctx);
    assert_eq!(
        app.groupe(),
        [3, 2],
        "le jeu choisi au bureau n'en fait pas partie"
    );
    let options = titres(&mut app, Page::OptionsJeu(3));
    assert!(
        options.iter().any(|t| t == "Retirer de la sélection"),
        "{options:?}"
    );
    assert!(options.iter().any(|t| t == "Sélection"));
    let lot = titres(&mut app, Page::Selection);
    assert_eq!(lot[1..], ["Statut", "Collections", "Tout désélectionner"]);
    let tags = app.elements_page(&Page::TagsSelection);
    let coop = tags.iter().find(|e| e.titre == "Coop").expect("Coop");
    assert_eq!(coop.detail, "1 sur 2");
    app.appliquer_interne(Interne::BasculerTagSelection("Coop".into()), &ctx);
    assert_eq!(app.bib.compte_tag(&[2, 3], "Coop"), 2);
    let statuts = app.elements_page(&Page::StatutSelection);
    assert_eq!(statuts.len(), Statut::TOUS.len());
    app.executer(Action::ViderSelection, &ctx);
    assert_eq!(titres(&mut app, Page::Selection), ["Aucun jeu sélectionné"]);
}

#[test]
fn un_jeu_selectionne_le_dit_sous_son_nom() {
    let mut app = app_de_test("pages_marque", config_de_reference());
    app.mode_tv = true;
    let Visuel::Jeu(premier) = app.elements_courants()[0].visuel else {
        panic!("la catégorie Jeux commence par un jeu");
    };
    app.executer(
        Action::BasculerSelection(premier),
        &egui::Context::default(),
    );
    let textes = crate::app::essais::textes_dessines(|ui| app.vue_xmb(ui));
    let marque = "Sélectionné\u{a0}· ";
    assert!(textes.iter().any(|t| t.starts_with(marque)), "{textes:?}");
}

#[test]
fn le_menu_dit_jouer_et_parametres() {
    let mut app = app_de_test("pages_mots", config_de_reference());
    let options = app.elements_page(&Page::OptionsJeu(1));
    let jeu = app.elements_categorie(Categorie::Jeux).into_iter().next();
    let mut textes: Vec<String> = options.into_iter().map(|e| e.titre).collect();
    textes.extend(
        app.aides(jeu.as_ref())
            .into_iter()
            .map(|(_, t)| t.to_string()),
    );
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
    assert!(textes.iter().any(|t| t == "Jouer"), "{textes:?}");
}

#[test]
fn l_historique_d_un_jeu_est_dans_ses_actions() {
    let mut app = app_de_test("pages_historique", config_de_reference());
    let ligne = |app: &mut App, id| {
        app.elements_page(&Page::OptionsJeu(id))
            .into_iter()
            .find(|e| e.titre == "Historique des parties")
    };
    let ligne_1 = ligne(&mut app, 1).expect("ligne de l'historique");
    assert!(matches!(ligne_1.effet, Effet::Ouvrir(Page::Historique(1))));
    assert!(ligne(&mut app, 3).is_none(), "aucune partie, aucune ligne");
    let parties = app.elements_page(&Page::Historique(1));
    let durees: Vec<&str> = parties.iter().map(|e| e.detail.as_str()).collect();
    assert_eq!(
        durees.iter().filter(|d| **d == "1 h").count(),
        2,
        "{durees:?}"
    );
}

#[test]
fn la_palette_ouvre_l_historique_en_page_du_menu() {
    let mut app = app_de_test("pages_historique_palette", config_de_reference());
    app.mode_tv = true;
    app.executer(Action::Historique(1), &egui::Context::default());
    app.transposer_fenetres();
    assert!(app.dialogue.is_none());
    let page = app.xmb.pile.last().map(|n| n.page.clone());
    assert_eq!(page, Some(Page::Historique(1)));
}

#[test]
fn la_question_jeu_deja_lance_propose_de_lancer_quand_meme_ou_d_annuler() {
    let mut app = app_de_test("deja_lance_xmb", config_de_reference());
    app.dialogue = Some(Dialogue::DejaLance(1));
    let titres: Vec<String> = app
        .elements_dialogue()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    assert!(
        titres.iter().any(|t| t == "Lancer quand même"),
        "{titres:?}"
    );
    assert!(titres.iter().any(|t| t == "Annuler"), "{titres:?}");
}

#[test]
fn le_menu_propose_d_annuler_la_recuperation_des_images_tant_qu_elle_tourne() {
    let mut app = app_de_test("images_lot_xmb", config_de_reference());
    let titres =
        |app: &App| -> Vec<String> { app.elements_images().into_iter().map(|e| e.titre).collect() };
    assert!(titres(&app).contains(&"Récupérer les images manquantes".to_string()));
    app.lot_visuels = Some(crate::app::visuels::lot_factice());
    assert!(titres(&app).contains(&"Annuler la récupération des images".to_string()));
    assert!(!titres(&app).contains(&"Récupérer les images manquantes".to_string()));
}

#[test]
fn la_suppression_dit_quand_la_corbeille_ne_gardera_pas_le_dossier() {
    let mut app = app_de_test("suppression_definitive", config_de_reference());
    let dialogue = |avertissement| Dialogue::Supprimer {
        id: 1,
        cible: PathBuf::from("C:/absent"),
        avertissement,
    };
    app.dialogue = Some(dialogue(None));
    let titres: Vec<String> = app
        .elements_dialogue()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    assert!(
        titres.contains(&"Mettre à la corbeille".to_string()),
        "{titres:?}"
    );

    app.dialogue = Some(dialogue(Some("Ce disque n'a pas de corbeille.".into())));
    let elements = app.elements_dialogue();
    let titres: Vec<&str> = elements.iter().map(|e| e.titre.as_str()).collect();
    assert!(titres.contains(&"Effacer définitivement"), "{titres:?}");
    assert!(
        elements
            .iter()
            .any(|e| e.detail.contains("pas de corbeille")),
        "l'avertissement est lisible"
    );
}

#[test]
fn la_proposition_de_reparer_les_voisins_est_dans_le_menu() {
    let mut app = app_de_test("voisins_xmb", config_de_reference());
    app.dialogue = Some(Dialogue::VoisinsDeplaces {
        voisins: vec![(2, PathBuf::from("E:/Jeux/deux/deux.exe"))],
    });
    let titres: Vec<String> = app
        .elements_dialogue()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    assert!(
        titres.contains(&"Les réparer (1)".to_string()),
        "{titres:?}"
    );
    assert!(titres.contains(&"Annuler".to_string()), "{titres:?}");
}

#[test]
fn les_statistiques_disent_l_annee_en_cours() {
    let mut app = app_de_test("stats_annee", config_de_reference());
    let titres =
        |app: &App| -> Vec<String> { app.elements_stats().into_iter().map(|e| e.titre).collect() };
    assert!(!titres(&app).iter().any(|t| t.contains("Jeu de l'année")));

    let maintenant = crate::config::maintenant();
    app.bib.config.jeux[0].sessions = vec![crate::config::Session {
        debut: maintenant,
        duree: 3600,
    }];
    let titres = titres(&app);
    assert!(titres.contains(&"Jeu de l'année".to_string()), "{titres:?}");
    assert!(
        titres.contains(&"Mois le plus actif".to_string()),
        "{titres:?}"
    );
}
