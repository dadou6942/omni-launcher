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
