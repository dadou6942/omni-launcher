use super::*;

use crate::app::essais::{app_de_test, config_de_reference};
use crate::config::StylePleinEcran;

#[test]
fn filtres_et_ordre_des_jeux_en_grille() {
    let mut app = app_de_test("tv", config_de_reference());
    let filtres: Vec<String> = app.filtres_tv().iter().map(|f| format!("{f:?}")).collect();
    assert_eq!(
        filtres,
        [
            "Tous",
            "Favoris",
            "Recents",
            "Statut(AJouer)",
            "Statut(EnCours)",
            "Statut(Termine)",
            "Tag(\"Coop\")",
            "Tag(\"Rétro\")",
        ]
    );
    // Favoris en tête, puis les autres, chacun trié par nom. Un filtre
    // hors limites retombe sur « Tous ».
    let attendus: [&[u64]; 9] = [
        &[1, 4, 2, 3],
        &[1, 4],
        &[1, 2],
        &[3],
        &[1],
        &[2],
        &[1, 2],
        &[1],
        &[1, 4, 2, 3],
    ];
    let filtres = app.filtres_tv();
    for (i, attendu) in attendus.iter().enumerate() {
        app.tv.filtre = filtres
            .get(i)
            .cloned()
            .unwrap_or(FiltreTv::Tag("Disparu".into()));
        assert_eq!(app.ids_tv(), *attendu, "filtre {i}");
    }
}

#[test]
fn la_grille_s_ouvre_sur_le_dernier_jeu_joue() {
    let mut app = app_de_test("tv_dernier", config_de_reference());
    let ids = app.ids_tv();
    assert_eq!(app.selection_par_defaut(&ids), Some(1), "joué à 9000");
    app.bib.config.jeu_mut(3).unwrap().dernier_lancement = Some(20_000);
    assert_eq!(app.selection_par_defaut(&ids), Some(3));
    // Rien n'a jamais été lancé : le premier de la liste.
    for j in &mut app.bib.config.jeux {
        j.dernier_lancement = None;
    }
    assert_eq!(app.selection_par_defaut(&ids), ids.first().copied());
    assert_eq!(app.selection_par_defaut(&[]), None);
}

#[test]
fn le_jeu_au_hasard_se_tire_parmi_les_jeux_que_l_ecran_montre() {
    let mut app = app_de_test("tv_hasard", config_de_reference());
    let tous = app.ids_visibles();
    assert!(tous.len() > 2);
    // Bureau : la liste affichée, ici filtrée par la section Favoris.
    app.section = Section::Favoris;
    let favoris = app.ids_visibles();
    assert!(favoris.len() < tous.len());
    assert_eq!(app.ids_a_tirer(), favoris);
    // Menu XMB : toute la bibliothèque, sans les filtres du bureau.
    app.mode_tv = true;
    app.bib.config.style_plein_ecran = StylePleinEcran::Xmb;
    let mut vus = app.ids_a_tirer();
    vus.sort_unstable();
    let mut attendus = app.bib.config.jeux.iter().map(|j| j.id).collect::<Vec<_>>();
    attendus.sort_unstable();
    assert_eq!(vus, attendus);
    // Grille : le filtre de la grille.
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.tv.filtre = FiltreTv::Favoris;
    assert_eq!(app.ids_a_tirer(), app.ids_tv());
    assert!(app.ids_a_tirer().len() < attendus.len());
}

#[test]
fn le_jeu_au_hasard_sans_jeu_previent_et_ne_lance_rien() {
    let mut app = app_de_test("tv_hasard_vide", crate::config::Config::default());
    app.executer(Action::JeuAuHasard, &egui::Context::default());
    assert_eq!(
        app.notification.as_ref().map(|n| n.texte.as_str()),
        Some("Aucun jeu à tirer au hasard.")
    );
    assert!(app.parties.is_empty());
}

#[test]
fn une_image_de_la_grille_ne_calcule_les_filtres_qu_une_fois() {
    let mut app = app_de_test("tv_filtres_une_fois", config_de_reference());
    let ctx = egui::Context::default();
    let mut actions = Vec::new();
    CALCULS_FILTRES.with(|c| c.set(0));
    ctx.run_ui(egui::RawInput::default(), |ui| app.vue_tv(ui, &mut actions))
        .textures_delta
        .clear();
    assert_eq!(CALCULS_FILTRES.with(|c| c.get()), 1);
}

#[test]
fn le_filtre_suit_son_tag_quand_la_liste_des_tags_change() {
    let mut app = app_de_test("tv_filtre_stable", config_de_reference());
    app.tv.filtre = FiltreTv::Tag("Rétro".into());
    assert_eq!(app.ids_tv(), [1]);
    // « Action » se classe avant « Coop » : tous les index suivants glissent.
    app.bib.config.jeux[1].ajouter_tag("Action");
    assert_eq!(app.filtre_tv(), FiltreTv::Tag("Rétro".into()));
    assert_eq!(app.ids_tv(), [1]);
}

#[test]
fn un_filtre_disparu_retombe_sur_tous_et_le_cycle_reste_coherent() {
    let mut app = app_de_test("tv_filtre_disparu", config_de_reference());
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.mode_tv = true;
    app.tv.filtre = FiltreTv::Tag("Rétro".into());
    app.bib.config.supprimer_tag("Rétro");
    assert_eq!(app.filtre_tv(), FiltreTv::Tous);
    // Cycle : Tous -> Favoris, puis retour arrière.
    let ctx = egui::Context::default();
    app.tv.filtre = FiltreTv::Tous;
    app.commande_tv(Commande::FiltreSuivant, &ctx, &mut Vec::new());
    assert_eq!(app.tv.filtre, FiltreTv::Favoris);
    app.commande_tv(Commande::FiltrePrecedent, &ctx, &mut Vec::new());
    assert_eq!(app.tv.filtre, FiltreTv::Tous);
    app.commande_tv(Commande::FiltrePrecedent, &ctx, &mut Vec::new());
    assert_eq!(app.tv.filtre, FiltreTv::Tag("Coop".into()));
}

/// Une app en plein écran, style Grille, avec une boîte de dialogue ouverte.
fn app_grille_avec_dialogue(nom: &str) -> App {
    let mut app = app_de_test(nom, config_de_reference());
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.mode_tv = true;
    app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
    app
}

#[test]
fn grille_une_boite_ouverte_bloque_lancer_et_quitter() {
    let ctx = egui::Context::default();
    let mut app = app_grille_avec_dialogue("tv_dialogue_bloque");
    for commande in [Commande::Valider, Commande::Options, Commande::Parametres] {
        let mut actions = Vec::new();
        app.commande_tv(commande, &ctx, &mut actions);
        assert!(actions.is_empty(), "{commande:?} a produit une action");
        assert!(app.mode_tv, "{commande:?} a quitté le plein écran");
        assert!(app.dialogue.is_some(), "{commande:?} a fermé la boîte");
    }
}

#[test]
fn grille_retour_ferme_la_boite_sans_quitter_le_plein_ecran() {
    let ctx = egui::Context::default();
    let mut app = app_grille_avec_dialogue("tv_dialogue_retour");
    let mut actions = Vec::new();
    app.commande_tv(Commande::Retour, &ctx, &mut actions);
    assert!(app.dialogue.is_none());
    assert!(app.mode_tv, "le premier Retour ne ferme que la boîte");
    assert!(actions.is_empty());

    // Interface libre : Retour demande de quitter le plein écran.
    app.commande_tv(Commande::Retour, &ctx, &mut actions);
    assert!(app.mode_tv, "rien n'est quitté sans confirmation");
}

/// Une image où un champ de texte a le focus, comme un nom en cours de
/// correction dans la revue du scan. Renvoie les commandes produites.
fn commandes_pendant_une_saisie(app: &mut App, touche: Key) -> Vec<Commande> {
    let ctx = egui::Context::default();
    let mut texte = String::from("Neuf");
    let mut image = |app: &mut App, events: Vec<egui::Event>| {
        app.commandes.clear();
        let entree = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(entree, |ui| {
            app.clavier_tv(&ctx);
            ui.text_edit_singleline(&mut texte).request_focus();
        })
        .textures_delta
        .clear();
        std::mem::take(&mut app.commandes)
    };
    image(app, Vec::new());
    image(app, Vec::new());
    image(
        app,
        vec![egui::Event::Key {
            key: touche,
            physical_key: Some(touche),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    )
}

#[test]
fn les_touches_tapees_dans_un_champ_ne_pilotent_pas_la_grille() {
    let mut app = app_de_test("tv_saisie", config_de_reference());
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.mode_tv = true;
    for touche in [Key::Backspace, Key::F, Key::P, Key::Space, Key::ArrowLeft] {
        let commandes = commandes_pendant_une_saisie(&mut app, touche);
        assert!(commandes.is_empty(), "{touche:?} : {commandes:?}");
    }
    // Échap reste le moyen de sortir.
    let commandes = commandes_pendant_une_saisie(&mut app, Key::Escape);
    assert_eq!(commandes, [Commande::Retour]);
}

/// Une app en plein écran, style Grille.
fn app_en_grille(nom: &str, config: Config) -> App {
    let mut app = app_de_test(nom, config);
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.mode_tv = true;
    app
}

#[test]
fn la_grille_ouvre_le_menu_puis_y_revient_sans_changer_de_style() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_menu", config_de_reference());
    assert!(app.aides_grille().iter().any(|(_, t)| *t == "Menu"));

    app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
    assert!(app.mode_tv && app.style_xmb(), "le menu remplace la grille");
    assert_eq!(app.bib.config.style_plein_ecran, StylePleinEcran::Grille);

    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    assert!(app.mode_tv && !app.style_xmb(), "retour à la grille");
}

#[test]
fn quitter_le_plein_ecran_ou_choisir_la_grille_ferme_le_menu() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_menu_ferme", config_de_reference());
    app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
    app.basculer_mode_tv(&ctx);
    app.basculer_mode_tv(&ctx);
    assert!(!app.style_xmb(), "le plein écran rouvre sur la grille");

    app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
    app.appliquer_parametre(Parametre::Style(StylePleinEcran::Grille), &ctx);
    assert!(!app.style_xmb());
}

#[test]
fn grille_vide_valider_mene_a_l_ajout_d_un_jeu() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_vide", Config::default());
    let (_, suite) = app.textes_grille_vide();
    assert!(suite.contains("Entrée"), "{suite}");
    let aides: Vec<&str> = app.aides_grille().into_iter().map(|(_, t)| t).collect();
    assert!(!aides.contains(&"Favori"), "{aides:?}");

    app.commande_tv(Commande::Valider, &ctx, &mut Vec::new());
    assert!(app.style_xmb(), "le menu propose d'ajouter un jeu");
    assert_eq!(app.xmb.position().0, 0, "catégorie Jeux");
}

#[test]
fn navigation_dans_la_grille() {
    // 7 jeux sur 3 colonnes :  0 1 2 / 3 4 5 / 6
    assert_eq!(deplacer(0, 7, 3, Commande::Gauche), 0);
    assert_eq!(deplacer(0, 7, 3, Commande::Droite), 1);
    assert_eq!(deplacer(6, 7, 3, Commande::Droite), 6);
    assert_eq!(deplacer(1, 7, 3, Commande::Bas), 4);
    assert_eq!(deplacer(4, 7, 3, Commande::Bas), 6, "ligne incomplète");
    assert_eq!(deplacer(6, 7, 3, Commande::Bas), 6);
    assert_eq!(deplacer(4, 7, 3, Commande::Haut), 1);
    assert_eq!(deplacer(1, 7, 3, Commande::Haut), 1);
    assert_eq!(deplacer(0, 0, 3, Commande::Bas), 0);
}

#[test]
fn l_aide_de_la_grille_nomme_y_actions() {
    let mut app = app_en_grille("tv_aide_actions", config_de_reference());
    app.tv.retrouver_jeu(1);
    let aides: Vec<&str> = app.aides_grille().into_iter().map(|(_, t)| t).collect();
    assert!(aides.contains(&"Actions"), "{aides:?}");
    assert!(!aides.contains(&"Favori"), "{aides:?}");
}
