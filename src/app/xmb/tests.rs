//! Tests de ce module, sortis du fichier principal pour le garder sous le plafond de lignes.

use super::*;
use crate::app::essais::{app_de_test, config_de_reference, textes_dessines};

fn element(visuel: Visuel) -> Element {
    Element {
        titre: String::new(),
        detail: String::new(),
        visuel,
        effet: Effet::Aucun,
    }
}

#[test]
fn un_dossier_se_lit_dans_un_fil_puis_reste_en_memoire_sans_copie() {
    let dir = std::env::temp_dir().join(format!("omni_test_fil_fichiers_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Sous-dossier")).unwrap();
    std::fs::write(dir.join("jeu.exe"), "x").unwrap();

    let mut etat = EtatXmb::default();
    // Premier appel : le disque n'est pas lu ici, l'interface n'attend pas.
    assert!(etat.entrees_fichiers(Some(&dir), &["exe"]).is_none());
    let debut = std::time::Instant::now();
    let entrees = loop {
        if let Some(e) = etat.entrees_fichiers(Some(&dir), &["exe"]) {
            break e;
        }
        assert!(
            debut.elapsed() < std::time::Duration::from_secs(5),
            "lecture trop longue"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let noms: Vec<&str> = entrees.iter().map(|e| e.nom.as_str()).collect();
    assert_eq!(noms, ["Sous-dossier", "jeu.exe"]);
    // Ensuite, la même liste est partagée : pas de copie à chaque image.
    let encore = etat.entrees_fichiers(Some(&dir), &["exe"]).unwrap();
    assert!(Arc::ptr_eq(&entrees, &encore));
    // Changer de dossier relance une lecture.
    assert!(
        etat.entrees_fichiers(Some(&dir.join("Sous-dossier")), &["exe"])
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn le_fond_s_immobilise_apres_une_minute_sans_entree_et_repart_a_la_moindre() {
    let mut etat = EtatXmb::default();
    let sig = (0, 0, 0);
    assert!(!etat.fond_en_veille(sig, false, 1000.0), "premier appel");
    assert!(!etat.fond_en_veille(sig, false, 1059.0));
    assert!(
        etat.fond_en_veille(sig, false, 1061.0),
        "plus d'entrée depuis 61 s"
    );
    // Une entrée (clavier, souris) réveille aussitôt.
    assert!(!etat.fond_en_veille(sig, true, 1062.0));
    // Un changement de sélection, par la manette par exemple, aussi.
    assert!(etat.fond_en_veille(sig, false, 1125.0));
    assert!(!etat.fond_en_veille((0, 0, 3), false, 1126.0));
    // Entrer de nouveau en plein écran repart de zéro.
    assert!(etat.fond_en_veille((0, 0, 3), false, 1200.0));
    etat.reveiller();
    assert!(!etat.fond_en_veille((0, 0, 3), false, 1500.0));
}

#[test]
fn le_menu_s_ouvre_sur_le_dernier_jeu_lance() {
    let mut app = app_de_test("xmb_ouverture_dernier", config_de_reference());
    let ctx = egui::Context::default();
    let dernier = app.bib.config.recents(1).first().copied();
    assert!(
        dernier.is_some(),
        "la configuration de référence a des parties"
    );
    app.basculer_mode_tv(&ctx);
    assert!(app.mode_tv);
    assert_eq!(app.xmb.focus_voulu, dernier);

    // Sans jeu lancé, rien n'est demandé.
    let mut vierge = app_de_test("xmb_ouverture_vierge", crate::config::Config::default());
    vierge.basculer_mode_tv(&ctx);
    assert_eq!(vierge.xmb.focus_voulu, None);
}

/// Titre de la ligne sous le curseur.
fn ligne_choisie(app: &mut App) -> String {
    let focus = app.xmb.focus_courant();
    app.elements_courants()[focus].titre.clone()
}

#[test]
fn une_confirmation_demarre_sur_annuler() {
    let mut app = app_de_test("xmb_focus_confirmation", config_de_reference());
    app.mode_tv = true;
    for dialogue in [
        Dialogue::Retirer(1),
        Dialogue::SupprimerTag("Coop".into()),
        Dialogue::RetirerIntrouvables {
            noms: vec!["Cité Néon".into()],
        },
        Dialogue::Supprimer {
            id: 1,
            cible: PathBuf::from("C:/absent/neon"),
            avertissement: None,
        },
    ] {
        app.dialogue = None;
        app.synchroniser_xmb();
        app.dialogue = Some(dialogue);
        app.synchroniser_xmb();
        assert_eq!(ligne_choisie(&mut app), "Annuler");
    }

    // Un déplacement du joueur n'est pas écrasé à l'image suivante.
    app.xmb.definir_focus(1);
    app.synchroniser_xmb();
    assert_eq!(app.xmb.focus_courant(), 1);
}

#[test]
fn un_jeu_introuvable_propose_d_abord_de_le_localiser() {
    let mut app = app_de_test("xmb_focus_introuvable", config_de_reference());
    app.mode_tv = true;
    app.dialogue = Some(Dialogue::Introuvable(1));
    app.synchroniser_xmb();
    assert_eq!(ligne_choisie(&mut app), "Localiser l'exécutable");
}

#[test]
fn b_sur_la_revue_mene_d_abord_a_annuler_puis_annule() {
    let mut app = app_de_test("xmb_revue_retour", config_de_reference());
    app.mode_tv = true;
    app.revue = Some(Revue::nouvelle(vec![Candidat {
        exe: PathBuf::from("C:/absent/neuf/neuf.exe"),
        nom: "Neuf".into(),
        cible_suppression: PathBuf::from("C:/absent/neuf"),
        coche: true,
        groupe: "Neuf".into(),
        doublon: false,
        ignore: false,
    }]));
    let ctx = egui::Context::default();
    let mut actions = Vec::new();
    app.commande_xmb(Commande::Retour, &ctx, &mut actions);
    assert!(app.revue.is_some(), "un premier B ne doit pas annuler");
    assert_eq!(app.xmb.focus_courant(), INDEX_ANNULER_REVUE);
    app.commande_xmb(Commande::Retour, &ctx, &mut actions);
    assert!(app.revue.is_none(), "un second B annule la revue");
}

#[test]
fn les_reperes_de_position_suivent_les_listes_qu_ils_decrivent() {
    assert_eq!(CATEGORIES[INDEX_PARAMETRES], Categorie::Parametres);

    let mut app = app_de_test("xmb_reperes", config_de_reference());
    app.revue = Some(Revue::nouvelle(vec![Candidat {
        exe: PathBuf::from("C:/absent/neuf/neuf.exe"),
        nom: "Neuf".into(),
        cible_suppression: PathBuf::from("C:/absent/neuf"),
        coche: true,
        groupe: "Neuf".into(),
        doublon: false,
        ignore: false,
    }]));
    let elements = app.elements_revue();
    assert_eq!(elements.len(), ACTIONS_REVUE + 1);
    assert!(matches!(
        elements[INDEX_ANNULER_REVUE].effet,
        Effet::Interne(Interne::AnnulerRevue)
    ));
    assert_eq!(elements[ACTIONS_REVUE].titre, "Neuf");
}

#[test]
fn la_recherche_est_ignoree_pendant_une_confirmation() {
    let mut app = app_de_test("xmb_recherche_bloquee", config_de_reference());
    app.mode_tv = true;
    app.dialogue = Some(Dialogue::Retirer(1));
    let ctx = egui::Context::default();
    app.commande_xmb(Commande::Recherche, &ctx, &mut Vec::new());
    assert!(app.xmb.clavier.is_none());
}

#[test]
fn une_nouvelle_recherche_ne_double_pas_la_page() {
    let mut app = app_de_test("xmb_recherche_unique", config_de_reference());
    app.mode_tv = true;
    let ctx = egui::Context::default();
    app.appliquer_saisie(Saisie::Recherche, "cité".into(), &ctx);
    app.xmb.ouvrir(Page::OptionsJeu(1));
    app.appliquer_saisie(Saisie::Recherche, "forêt".into(), &ctx);
    let n = app
        .xmb
        .pile
        .iter()
        .filter(|n| n.page == Page::Recherche)
        .count();
    assert_eq!(n, 1, "une seule page de résultats");
    app.appliquer_saisie(Saisie::Recherche, "".into(), &ctx);
    assert!(app.xmb.pile.iter().all(|n| n.page != Page::Recherche));
}

#[test]
fn le_lissage_garde_une_vitesse_reguliere_sous_une_cible_qui_avance() {
    // Une répétition toutes les 110 ms, affichée à 60 images par seconde.
    let dt = 1.0 / 60.0;
    let (mut l, mut cible, mut vitesses) = (Lisseur::default(), 0.0, Vec::new());
    for image in 0..240 {
        if image % 7 == 0 {
            cible += 1.0;
        }
        let avant = l.pos;
        l.avancer(cible, dt);
        assert!(l.pos >= avant, "jamais de recul");
        vitesses.push(l.pos - avant);
    }
    // Une fois lancé, le défilement ne s'arrête jamais entre deux répétitions.
    let regime = &vitesses[60..];
    let lente = regime.iter().cloned().fold(f32::INFINITY, f32::min);
    let rapide = regime.iter().cloned().fold(0.0, f32::max);
    assert!(lente > rapide * 0.5, "{lente} contre {rapide}");
}

#[test]
fn le_lissage_arrive_exactement_et_sans_depasser() {
    let (mut l, cible) = (Lisseur::default(), 3.0);
    let mut images = 0;
    while l.pos != cible {
        l.avancer(cible, 1.0 / 60.0);
        assert!(l.pos <= cible);
        images += 1;
        assert!(images < 120, "n'arrive jamais");
    }
}

#[test]
fn le_lissage_reste_stable_sur_une_image_lente() {
    let mut l = Lisseur::a(0.0);
    l.avancer(5.0, 0.05);
    assert!(l.pos > 0.0 && l.pos < 5.0, "{}", l.pos);
}

#[test]
fn seules_les_listes_de_jeux_sont_en_carrousel() {
    assert!(est_carrousel(&[
        element(Visuel::Jeu(1)),
        element(Visuel::Jeu(2))
    ]));
    assert!(!est_carrousel(&[
        element(Visuel::Jeu(1)),
        element(Visuel::Glyphe("x"))
    ]));
    assert!(!est_carrousel(&[]));
}

#[test]
fn le_carrousel_garde_l_ordre_sans_chevauchement() {
    let largeur = 400.0;
    let (centre, echelle) = place_carrousel(0.0, largeur);
    assert_eq!((centre, echelle), (0.0, 1.0));
    let (droite, _) = place_carrousel(1.0, largeur);
    let (gauche, _) = place_carrousel(-1.0, largeur);
    assert_eq!(gauche, -droite);
    assert!(droite >= largeur * (1.0 + ECHELLE_VOISINE) / 2.0);

    // Le mouvement reste continu et monotone entre deux positions.
    let mut precedent = f32::NEG_INFINITY;
    for i in -300..=300 {
        let (x, _) = place_carrousel(i as f32 / 100.0, largeur);
        assert!(x > precedent);
        precedent = x;
    }
}

#[test]
fn le_focus_reste_dans_la_liste() {
    assert_eq!(deplacer_focus(0, 5, -1), 0);
    assert_eq!(deplacer_focus(0, 5, 1), 1);
    assert_eq!(deplacer_focus(4, 5, 1), 4);
    assert_eq!(deplacer_focus(3, 0, 1), 0);
}

#[test]
fn les_categories_bouclent_et_ferment_les_pages() {
    let mut x = EtatXmb::default();
    x.ouvrir(Page::Tri);
    x.changer_categorie(-1);
    assert_eq!(x.categorie, CATEGORIES.len() - 1);
    assert!(x.pile.is_empty());
    x.changer_categorie(1);
    assert_eq!(x.categorie, 0);
}

#[test]
fn chaque_categorie_garde_son_focus() {
    let mut x = EtatXmb::default();
    x.definir_focus(3);
    x.changer_categorie(1);
    assert_eq!(x.focus_courant(), 0);
    x.changer_categorie(-1);
    assert_eq!(x.focus_courant(), 3);
}

#[test]
fn une_sous_page_a_son_propre_focus() {
    let mut x = EtatXmb::default();
    x.definir_focus(2);
    x.ouvrir(Page::Tri);
    x.definir_focus(1);
    assert_eq!(x.focus_courant(), 1);
    x.pile.pop();
    assert_eq!(x.focus_courant(), 2);
}

#[test]
fn une_page_s_ouvre_par_dessus_une_confirmation() {
    let mut x = EtatXmb::default();
    x.synchroniser(true, false);
    assert_eq!(x.pile.len(), 1);
    x.ouvrir(Page::Fichiers(But::Localiser(1), None));
    x.synchroniser(true, false);
    assert_eq!(x.pile.len(), 2, "la confirmation ne repasse pas devant");
    assert!(matches!(x.pile[1].page, Page::Fichiers(..)));
    x.synchroniser(false, false);
    assert_eq!(x.pile.len(), 1, "seule la confirmation disparaît");
    assert!(matches!(x.pile[0].page, Page::Fichiers(..)));
}

#[test]
fn revue_et_confirmation_bloquent_le_changement_de_categorie() {
    let mut x = EtatXmb::default();
    assert!(!x.page_bloquante());
    x.synchroniser(false, true);
    assert!(x.page_bloquante());
    x.synchroniser(false, false);
    assert!(!x.page_bloquante());
}

#[test]
fn lecture_d_une_couleur() {
    assert_eq!(analyser_couleur("ff8800"), Some([255, 136, 0]));
    assert_eq!(analyser_couleur(" #FF8800 "), Some([255, 136, 0]));
    assert_eq!(analyser_couleur("ff88"), None);
    assert_eq!(analyser_couleur("gggggg"), None);
    assert_eq!(analyser_couleur("éééé"), None);
}

#[test]
fn principaux_sans_doublons() {
    let candidat = |groupe: &str, doublon| Candidat {
        exe: PathBuf::from("C:/a.exe"),
        nom: "A".into(),
        cible_suppression: PathBuf::from("C:/"),
        coche: false,
        groupe: groupe.into(),
        doublon,
        ignore: false,
    };
    let mut c = vec![
        candidat("A", false),
        candidat("A", false),
        candidat("B", true),
    ];
    scan::cocher_principaux(&mut c);
    assert_eq!(
        c.iter().map(|x| x.coche).collect::<Vec<_>>(),
        [true, false, false]
    );
}

/// Une application en plein écran XMB, après une commande de la palette.
fn xmb_apres_palette(nom: &str, action: Action) -> App {
    let mut app = app_de_test(nom, config_de_reference());
    app.mode_tv = true;
    app.executer(action, &egui::Context::default());
    app.synchroniser_xmb();
    app
}

fn page_courante(app: &App) -> Option<Page> {
    app.xmb.pile.last().map(|n| n.page.clone())
}

#[test]
fn la_palette_ouvre_les_tags_d_un_jeu_sur_leur_page() {
    let app = xmb_apres_palette("xmb_palette_tags", Action::EditerTags(1));
    assert_eq!(page_courante(&app), Some(Page::TagsJeu(1)));
    assert!(app.dialogue.is_none());
}

#[test]
fn la_palette_mene_au_statut_et_aux_notes_dans_les_options_du_jeu() {
    let mut app = xmb_apres_palette("xmb_palette_notes", Action::EditerNotes(1));
    assert_eq!(page_courante(&app), Some(Page::OptionsJeu(1)));
    let focus = app.xmb.focus_courant();
    assert_eq!(app.elements_courants()[focus].titre, "Statut");
    assert!(app.dialogue.is_none());
}

#[test]
fn la_palette_ouvre_le_clavier_sur_les_arguments_actuels() {
    let mut app = xmb_apres_palette("xmb_palette_arguments", Action::EditerArguments(1));
    assert!(app.dialogue.is_none());
    let clavier = app.xmb.clavier.take().expect("clavier ouvert");
    assert_eq!(clavier.saisie, Saisie::Arguments(1));
    assert_eq!(clavier.texte, "-fenetre");
    // Le jeu reste derrière : la nouvelle valeur se lit après validation.
    assert_eq!(page_courante(&app), Some(Page::OptionsJeu(1)));
}

#[test]
fn la_palette_renomme_un_tag_au_clavier_virtuel() {
    let mut app = xmb_apres_palette(
        "xmb_palette_renommer_tag",
        Action::RenommerTagPartout("Coop".into()),
    );
    assert!(app.dialogue.is_none());
    let clavier = app.xmb.clavier.take().expect("clavier ouvert");
    assert_eq!(clavier.texte, "Coop");
    app.appliquer_saisie(clavier.saisie, "Duo".into(), &egui::Context::default());
    assert!(
        app.bib
            .config
            .tags()
            .iter()
            .any(|(t, n)| t == "Duo" && *n == 2)
    );
    // La page du tag, qui portait l'ancien nom, est refermée.
    assert_eq!(page_courante(&app), None);
}

#[test]
fn le_jeu_vise_suit_la_page_d_options_ouverte() {
    let mut app = xmb_apres_palette("xmb_jeu_vise", Action::EditerTags(3));
    assert_eq!(app.jeu_sous_le_curseur(), Some(3));
    app.sortir_pages();
    app.xmb.categorie = INDEX_PARAMETRES;
    assert_eq!(app.jeu_sous_le_curseur(), None);
}

#[test]
fn la_palette_ouvre_les_images_d_un_jeu_sur_leur_page() {
    let app = xmb_apres_palette("xmb_palette_images", Action::EditerVisuels(1));
    assert_eq!(page_courante(&app), Some(Page::ImagesJeu(1)));
    assert!(app.edition_visuels.is_some());
}

#[test]
fn une_edition_d_images_sans_page_ne_bloque_pas_le_menu() {
    let mut app = app_de_test("xmb_images_orphelines", config_de_reference());
    // Fenêtre ouverte au bureau, puis passage en plein écran : rien ne la dessine.
    app.executer(Action::EditerVisuels(1), &egui::Context::default());
    app.mode_tv = true;
    app.synchroniser_xmb();
    assert!(app.edition_visuels.is_none());
    assert!(app.interface_libre());
}

/// Catégorie affichée et page ouverte après une commande de la palette.
fn destination(nom: &str, action: Action) -> (Categorie, Option<Page>) {
    let app = xmb_apres_palette(nom, action);
    (CATEGORIES[app.xmb.categorie], page_courante(&app))
}

#[test]
fn aller_a_mene_a_la_categorie_ou_a_la_collection_du_menu() {
    use Categorie::*;
    let aller = |nom, section| destination(nom, Action::AllerSection(section));
    assert_eq!(aller("xmb_va_tout", Section::Tout), (Jeux, None));
    assert_eq!(aller("xmb_va_recents", Section::Recents), (Recents, None));
    assert_eq!(aller("xmb_va_favoris", Section::Favoris), (Favoris, None));
    assert_eq!(
        aller("xmb_va_coop", Section::Collection("Coop".into())),
        (Collections, Some(Page::Collection("Coop".into())))
    );
    assert_eq!(
        aller("xmb_va_finir", Section::Intelligente(Intelligente::AFinir)),
        (Collections, Some(Page::Intelligente(Intelligente::AFinir)))
    );
    assert_eq!(
        destination("xmb_va_stats", Action::Ouvrir(Vue::Statistiques)),
        (Parametres, Some(Page::Statistiques))
    );
    assert_eq!(
        destination("xmb_va_param", Action::Ouvrir(Vue::Parametres)),
        (Parametres, None)
    );
}

#[test]
fn la_palette_ouvre_le_navigateur_du_menu_plutot_que_celui_de_windows() {
    for (nom, action, but) in [
        ("xmb_nav_ajout", Action::Ajouter, But::Ajouter),
        ("xmb_nav_scan", Action::Scanner, But::Scanner),
        ("xmb_nav_export", Action::Exporter, But::Exporter),
        ("xmb_nav_import", Action::Importer, But::Importer),
        ("xmb_nav_icone", Action::ChangerIcone(1), But::Icone(1)),
    ] {
        let app = xmb_apres_palette(nom, action);
        assert!(
            matches!(page_courante(&app), Some(Page::Fichiers(b, _)) if b == but),
            "{nom}"
        );
    }
}

#[test]
fn la_palette_saisit_la_cle_et_renomme_un_jeu_au_clavier_virtuel() {
    let mut app = xmb_apres_palette("xmb_palette_cle", Action::SaisirCle);
    assert_eq!(page_courante(&app), Some(Page::Images));
    let clavier = app.xmb.clavier.take().expect("clavier ouvert");
    assert_eq!(clavier.saisie, Saisie::CleApi);

    let mut app = xmb_apres_palette("xmb_palette_renommer", Action::DebuterRenommage(1));
    let clavier = app.xmb.clavier.take().expect("clavier ouvert");
    assert_eq!(clavier.saisie, Saisie::Renommer(1));
    assert_eq!(clavier.texte, "Cité Néon");
    assert!(app.renommage.is_none(), "pas de champ invisible du bureau");
}

#[test]
fn un_reglage_du_bureau_change_depuis_le_plein_ecran_le_dit() {
    for (nom, action) in [
        ("xmb_vue", Action::ChangerAffichage(Affichage::Liste)),
        ("xmb_barre", Action::BasculerBarre),
    ] {
        let app = xmb_apres_palette(nom, action);
        let n = app.notification.as_ref().expect("un message");
        assert!(n.texte.contains("au bureau"), "{}", n.texte);
    }
}

/// Libellés de l'aide affichée en bas pour la ligne sous le curseur.
fn aide(app: &mut App) -> Vec<&'static str> {
    let focus = app.xmb.focus_courant();
    let elements = app.elements_courants();
    let aides = app.aides(elements.get(focus));
    aides.into_iter().map(|(_, texte)| texte).collect()
}

#[test]
fn retour_a_la_racine_propose_de_quitter() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("xmb_quitter", config_de_reference());
    app.mode_tv = true;
    assert!(aide(&mut app).contains(&"Quitter"));

    app.commande_xmb(Commande::Retour, &ctx, &mut Vec::new());
    assert_eq!(page_courante(&app), Some(Page::Quitter));
    assert_eq!(ligne_choisie(&mut app), "Revenir au mode bureau");
    assert!(aide(&mut app).contains(&"Retour"));
    assert!(app.mode_tv, "rien n'est quitté sans confirmation");

    // Un second Retour change d'avis.
    app.commande_xmb(Commande::Retour, &ctx, &mut Vec::new());
    assert_eq!(page_courante(&app), None);

    app.commande_xmb(Commande::Retour, &ctx, &mut Vec::new());
    app.commande_xmb(Commande::Valider, &ctx, &mut Vec::new());
    assert!(!app.mode_tv, "retour au bureau");
}

#[test]
fn changer_l_executable_se_fait_depuis_le_menu_d_un_jeu() {
    let mut app = app_de_test("xmb_changer_exe", config_de_reference());
    let options = app.elements_page(&Page::OptionsJeu(1));
    let ligne = options.iter().find(|e| e.titre == "Changer l'exécutable");
    assert!(matches!(
        &ligne.expect("ligne absente").effet,
        Effet::Ouvrir(Page::Fichiers(But::Localiser(1), _))
    ));

    // Depuis la palette, la même page s'ouvre.
    let mut app = xmb_apres_palette("xmb_changer_exe_palette", Action::ChangerExe(1));
    assert!(matches!(
        page_courante(&app),
        Some(Page::Fichiers(But::Localiser(1), _))
    ));
    let ctx = egui::Context::default();
    app.appliquer_selection(But::Localiser(1), PathBuf::from("C:/absent/neuf.exe"), &ctx);
    assert_eq!(
        app.bib.jeu(1).unwrap().exe,
        PathBuf::from("C:/absent/neuf.exe")
    );
    let message = &app.notification.as_ref().expect("un message").texte;
    assert!(message.contains("neuf.exe"), "{message}");
}

#[test]
fn le_menu_demande_avant_de_remplacer_les_images() {
    let mut app = xmb_apres_palette("xmb_images_remplacer", Action::EditerVisuels(1));
    let jeu = app.bib.config.jeu_mut(1).unwrap();
    (jeu.jaquette, jeu.banniere) = (Some("a.png".into()), None);
    app.appliquer_interne(Interne::Telecharger(42), &egui::Context::default());
    app.synchroniser_xmb();
    assert_eq!(page_courante(&app), Some(Page::Dialogue));
    assert_eq!(ligne_choisie(&mut app), "Annuler");
    let titres: Vec<String> = app
        .elements_courants()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    assert!(
        titres.contains(&"Ajouter seulement la bannière".to_string()),
        "{titres:?}"
    );

    // Renoncer ramène à la page des images, résultats compris.
    app.fermer_page();
    app.synchroniser_xmb();
    assert_eq!(page_courante(&app), Some(Page::ImagesJeu(1)));
    assert!(app.edition_visuels.is_some());
}

#[test]
fn les_gachettes_basses_sautent_de_lettre_en_lettre() {
    let mut config = config_de_reference();
    config.tri = Tri::Nom;
    let mut app = app_de_test("xmb_sauts", config);
    app.mode_tv = true;
    let noms: Vec<String> = app
        .elements_courants()
        .into_iter()
        .map(|e| e.titre)
        .collect();
    let refs: Vec<&str> = noms.iter().map(String::as_str).collect();
    let attendu = saut::par_lettre(&refs, 0, true);
    let ctx = egui::Context::default();
    app.commande_xmb(Commande::SautSuivant, &ctx, &mut Vec::new());
    assert_eq!(app.xmb.position(), (0, attendu));
    assert_ne!(attendu, 0);
    app.commande_xmb(Commande::SautPrecedent, &ctx, &mut Vec::new());
    assert_eq!(app.xmb.position(), (0, 0));
    // Hors d'un tri par nom, un saut franchit une page.
    app.bib.config.tri = Tri::TempsDeJeu;
    app.commande_xmb(Commande::SautSuivant, &ctx, &mut Vec::new());
    assert_eq!(app.xmb.position(), (0, noms.len() - 1));
}

/// Deux exécutables du même jeu, trouvés par un scan.
fn app_en_revue(nom: &str) -> App {
    let mut app = app_de_test(nom, config_de_reference());
    app.mode_tv = true;
    let candidat = |fichier: &str, coche: bool| scan::Candidat {
        exe: PathBuf::from(format!("D:/Jeux/Hades/{fichier}")),
        nom: "Hades".into(),
        groupe: "Hades".into(),
        cible_suppression: PathBuf::from("D:/Jeux/Hades"),
        coche,
        doublon: false,
        ignore: false,
    };
    app.revue = Some(Revue::nouvelle(vec![
        candidat("Hades.exe", true),
        candidat("HadesVK.exe", false),
    ]));
    app.synchroniser_xmb();
    app
}

#[test]
fn la_revue_distingue_deux_executables_du_meme_jeu() {
    let mut app = app_en_revue("xmb_revue_fichiers");
    let details: Vec<String> = app.elements_courants()[ACTIONS_REVUE..]
        .iter()
        .map(|e| e.detail.clone())
        .collect();
    assert!(details[0].contains("Hades.exe"), "{details:?}");
    assert!(details[1].contains("HadesVK.exe"), "{details:?}");
    assert!(app.xmb.details_partout(), "lisible sans viser la ligne");

    // Renommer est annoncé par la barre d'aide, sur les jeux seulement.
    let renommer = |app: &mut App, focus: usize| {
        app.xmb.definir_focus(focus);
        let e = app.elements_courants()[focus].clone();
        app.aides(Some(&e)).iter().any(|(_, t)| *t == "Renommer")
    };
    assert!(renommer(&mut app, ACTIONS_REVUE));
    assert!(!renommer(&mut app, 0));
}

#[test]
fn importer_sans_rien_cocher_garde_la_revue() {
    let mut app = app_en_revue("xmb_revue_vide");
    let ctx = egui::Context::default();
    app.appliquer_interne(Interne::ToutCocher(false), &ctx);
    app.xmb.definir_focus(0);
    app.commande_xmb(Commande::Valider, &ctx, &mut Vec::new());
    assert!(app.revue.is_some(), "les noms corrigés ne sont pas perdus");
    let importer = app.elements_courants().remove(0);
    assert!(matches!(importer.effet, Effet::Aucun));
    assert_eq!(importer.detail, "Cochez au moins un jeu");

    app.appliquer_interne(Interne::ToutCocher(true), &ctx);
    let importer = app.elements_courants().remove(0);
    assert_eq!(importer.titre, "Importer 2 jeux");
    assert!(matches!(
        importer.effet,
        Effet::Interne(Interne::ImporterRevue)
    ));
}

/// Dossier de chaque page du navigateur de fichiers, du fond au sommet.
fn dossiers_ouverts(app: &App) -> Vec<Option<PathBuf>> {
    app.xmb
        .pile
        .iter()
        .filter_map(|n| match &n.page {
            Page::Fichiers(_, dossier) => Some(dossier.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(windows)]
#[test]
fn le_navigateur_rouvre_le_dernier_dossier_et_retour_remonte() {
    let ctx = egui::Context::default();
    let chemins = |liste: &[&str]| -> Vec<Option<PathBuf>> {
        std::iter::once(None)
            .chain(liste.iter().map(|d| Some(PathBuf::from(d))))
            .collect()
    };
    let mut app = app_de_test("xmb_dernier_dossier", config_de_reference());
    app.mode_tv = true;
    let ouvrir = |app: &mut App, but: But| {
        app.sortir_pages();
        app.appliquer_effet(Effet::Ouvrir(Page::Fichiers(but, None)), &ctx, &mut vec![]);
        dossiers_ouverts(app)
    };
    app.bib.config.dernier_dossier_scan = None;
    assert_eq!(ouvrir(&mut app, But::Ajouter), chemins(&[]), "les lecteurs");

    // Le bureau a déjà scanné un dossier : on y revient.
    app.bib.config.dernier_dossier_scan = Some("D:\\Jeux".into());
    let jeux = chemins(&["D:\\", "D:\\Jeux"]);
    assert_eq!(ouvrir(&mut app, But::Scanner), jeux);
    app.fermer_page();
    assert_eq!(dossiers_ouverts(&app), chemins(&["D:\\"]));

    // Une image choisie ailleurs n'emmène pas les jeux dans ce dossier.
    app.retenir_dossier(&But::Icone(1), Path::new("C:\\Images\\a.png"));
    assert_eq!(ouvrir(&mut app, But::Ajouter), jeux);
    let images = chemins(&["C:\\", "C:\\Images"]);
    assert_eq!(ouvrir(&mut app, But::Icone(1)), images);
    // Un export ailleurs n'emmène pas le scan dans son dossier.
    app.retenir_dossier(&But::Exporter, Path::new("F:\\Sauvegardes"));
    assert_eq!(ouvrir(&mut app, But::Scanner), jeux);

    // Changer l'exécutable d'un jeu présent commence dans son dossier.
    let jeu = app.bib.config.jeu_mut(1).unwrap();
    jeu.exe = "E:\\Hades\\Hades.exe".into();
    app.bib.manquants.clear();
    let hades = chemins(&["E:\\", "E:\\Hades"]);
    assert_eq!(ouvrir(&mut app, But::Localiser(1)), hades);
    app.bib.manquants.insert(1);
    assert_eq!(ouvrir(&mut app, But::Localiser(1)), jeux);
}

#[test]
fn le_temps_de_jeu_se_corrige_au_clavier_virtuel() {
    let mut app = xmb_apres_palette("xmb_temps", Action::EditerTemps(1));
    assert_eq!(page_courante(&app), Some(Page::OptionsJeu(1)));
    let clavier = app.xmb.clavier.as_ref().expect("clavier ouvert");
    assert_eq!(clavier.saisie, Saisie::TempsDeJeu(1));
    assert_eq!(clavier.texte, "2 h");
    let ctx = egui::Context::default();
    app.appliquer_saisie(Saisie::TempsDeJeu(1), "3:30".into(), &ctx);
    assert_eq!(app.bib.jeu(1).unwrap().temps_jeu, 12_600);
}

#[test]
fn une_confirmation_montre_sa_question_et_ce_qui_sera_perdu() {
    let mut app = app_de_test("xmb_question", config_de_reference());
    app.mode_tv = true;
    app.dialogue = Some(Dialogue::Supprimer {
        id: 1,
        cible: PathBuf::from("C:/absent"),
        avertissement: None,
    });
    let textes = textes_dessines(|ui| app.vue_xmb(ui));
    let nom = app.bib.jeu(1).unwrap().nom.clone();
    let annuler = app.elements_courants().len() - 1;
    assert_eq!(app.xmb.focus_courant(), annuler, "curseur sur Annuler");
    for attendu in [
        nom.as_str(),
        "part à la corbeille",
        "Seront effacés",
        "Annuler",
    ] {
        assert!(
            textes.iter().any(|t| t.contains(attendu)),
            "{attendu} : {textes:?}"
        );
    }
}

#[test]
fn passer_en_anglais_traduit_le_menu_la_palette_et_les_messages_sans_toucher_aux_noms() {
    let mut app = app_de_test("langue_anglais", config_de_reference());
    let ctx = egui::Context::default();
    let titres = |app: &mut App, page: Page| -> Vec<String> {
        app.elements_page(&page)
            .into_iter()
            .map(|e| e.titre)
            .collect()
    };

    assert!(titres(&mut app, Page::Apparence).contains(&"Thème".to_string()));
    app.executer(Action::ChangerLangue(crate::config::Langue::Anglais), &ctx);

    let apparence = titres(&mut app, Page::Apparence);
    assert!(apparence.contains(&"Theme".to_string()), "{apparence:?}");
    assert!(apparence.contains(&"Language".to_string()), "{apparence:?}");
    let jeu = titres(&mut app, Page::OptionsJeu(1));
    assert!(jeu.contains(&"Play".to_string()), "{jeu:?}");
    let nom = app.bib.jeu(1).unwrap().nom.clone();
    let jeux: Vec<String> = app
        .elements_categorie(Categorie::Jeux)
        .into_iter()
        .map(|e| e.titre)
        .collect();
    assert!(
        jeux.contains(&nom),
        "le nom d'un jeu reste tel quel : {jeux:?}"
    );
    assert_eq!(app.bib.config.langue, crate::config::Langue::Anglais);
    crate::langue::definir(crate::config::Langue::Francais);
}
