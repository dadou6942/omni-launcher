//! Tests de ce module, sortis du fichier principal pour le garder sous le plafond de lignes.

use super::*;

use crate::theme::DUREE_NOTIFICATION as DUREE_NOTIF;
use essais::{app_de_test, config_de_reference};
use notifications::marge_basse_notification;

#[test]
fn une_config_invalide_est_signalee_avec_le_moyen_de_la_restaurer() {
    let mut app = app_de_test("config_invalide", Config::default());
    app.signaler_config_invalide(Some("config.json.2026-12-15_101500.bak"));
    let n = app.notification.as_ref().unwrap();
    assert!(n.erreur);
    assert!(
        n.texte.contains("config.json.2026-12-15_101500.bak"),
        "{}",
        n.texte
    );
    assert!(n.texte.contains("Sauvegardes"), "{}", n.texte);
}

#[test]
fn une_erreur_n_est_pas_recouverte_dans_la_meme_image() {
    let mut app = app_de_test("erreur_visible", config_de_reference());
    app.bib.ecriture_bloquee = Some("verrou".into());
    app.sauver();
    app.notifier("Jeu ajouté.");
    let n = app.notification.as_ref().unwrap();
    assert!(n.erreur, "{}", n.texte);
    assert!(
        n.texte
            .starts_with("Impossible d'enregistrer la bibliothèque")
    );

    // À l'image suivante, les messages ordinaires reprennent leur place.
    app.erreur_du_tour = false;
    app.notifier("Jeu ajouté.");
    assert!(!app.notification.as_ref().unwrap().erreur);
}

#[test]
fn une_suppression_ratee_garde_le_jeu_dans_la_bibliotheque() {
    let mut app = app_de_test("suppression_ratee", config_de_reference());
    let absent = app.bib.dossiers.racine.join("dossier_qui_n_existe_pas");
    app.supprimer(1, absent, &egui::Context::default());
    assert!(
        app.bib.jeu(1).is_some(),
        "le jeu attend la fin de l'opération"
    );

    let limite = Instant::now() + Duration::from_secs(20);
    while !app.suppressions.is_empty() && Instant::now() < limite {
        app.erreur_du_tour = false;
        app.suivre_suppressions();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(app.suppressions.is_empty(), "la corbeille n'a pas répondu");
    assert!(app.bib.jeu(1).is_some());
    let n = app.notification.as_ref().unwrap();
    assert!(
        n.erreur
            && n.texte
                .starts_with("Échec de la suppression de «\u{a0}Cité Néon\u{a0}»")
    );
}

#[test]
fn supprimer_le_tag_affiche_repasse_a_tout() {
    let mut app = app_de_test("section_tag_supprime", config_de_reference());
    app.section = Section::Collection("Rétro".into());
    app.supprimer_tag_partout("Rétro");
    assert_eq!(app.section, Section::Tout);
    // Une autre collection n'est pas touchée.
    app.section = Section::Collection("Coop".into());
    app.supprimer_tag_partout("Rétro");
    assert_eq!(app.section, Section::Collection("Coop".into()));
}

#[test]
fn renommer_le_tag_affiche_suit_la_collection() {
    let mut app = app_de_test("section_tag_renomme", config_de_reference());
    app.section = Section::Collection("coop".into());
    app.renommer_tag_partout("Coop", " Duo ");
    assert_eq!(app.section, Section::Collection("Duo".into()));
    assert!(app.bib.config.jeux.iter().any(|j| j.a_tag("Duo")));
}

#[test]
fn une_collection_vide_est_quittee() {
    let mut app = app_de_test("section_vide", config_de_reference());
    app.section = Section::Collection("Rétro".into());
    app.bib.config.jeux[0].retirer_tag("Rétro");
    app.corriger_section();
    assert_eq!(app.section, Section::Tout);
}

/// Une partie détectée il y a `joue` secondes, dont le dernier point date de
/// `ancien_point`. L'émetteur reste ouvert : un canal fermé vaudrait « fin ».
fn app_avec_partie(
    nom: &str,
    joue: u64,
    ancien_point: Duration,
) -> (App, std::sync::mpsc::Sender<MsgPartie>) {
    let mut app = app_de_test(nom, config_de_reference());
    let (tx, reception) = std::sync::mpsc::channel();
    app.parties.push(PartieEnCours {
        id: 1,
        nom: "Cité Néon".into(),
        debut: Some(maintenant() - joue),
        reception,
        dernier_vu: Arc::new(AtomicU64::new(maintenant() - joue)),
        dernier_point: Instant::now()
            .checked_sub(ancien_point)
            .expect("horloge assez avancée"),
    });
    (app, tx)
}

#[test]
fn lancer_un_jeu_deja_lance_demande_avant_de_le_rouvrir() {
    let (mut app, _emetteur) = app_avec_partie("deja_lance", 600, Duration::ZERO);
    let lancements = app.bib.jeu(1).unwrap().nb_lancements;
    assert!(app.est_lance(1));
    assert!(!app.est_lance(2));
    app.lancer(1, &egui::Context::default());
    assert!(matches!(app.dialogue, Some(Dialogue::DejaLance(1))));
    assert_eq!(app.bib.jeu(1).unwrap().nb_lancements, lancements);
    assert!(app.reduire_a.is_none(), "rien n'est parti");
}

#[test]
fn le_launcher_ne_se_ferme_pas_apres_une_partie_non_detectee() {
    use super::lancement::fermer_apres_partie as ferme;
    assert!(ferme(true, false, true));
    assert!(!ferme(true, false, false), "rien n'a été mesuré");
    assert!(!ferme(false, false, true), "réglage décoché");
    assert!(!ferme(true, true, true), "jamais en plein écran");
}

#[test]
fn une_partie_non_detectee_laisse_le_launcher_ouvert_et_le_dit() {
    let (mut app, emetteur) = app_avec_partie("non_detectee", 0, Duration::ZERO);
    app.bib.config.fermer_apres_lancement = true;
    emetteur.send(MsgPartie::NonDetectee).unwrap();
    app.suivre_parties(&egui::Context::default());
    assert!(app.parties.is_empty());
    let texte = app
        .notification
        .as_ref()
        .map(|n| n.texte.clone())
        .unwrap_or_default();
    assert!(texte.contains("Le launcher reste ouvert"), "{texte}");
}

#[test]
fn choisir_le_programme_suivi_s_enregistre_et_se_retire() {
    let mut app = app_de_test("suivi_choisi", config_de_reference());
    let ctx = egui::Context::default();
    app.adopter_suivi(1, Some(PathBuf::from("C:/Jeux/vrai.exe")));
    assert_eq!(
        app.bib.jeu(1).unwrap().suivi,
        Some(PathBuf::from("C:/Jeux/vrai.exe"))
    );
    assert!(
        app.notification
            .as_ref()
            .unwrap()
            .texte
            .contains("vrai.exe")
    );
    app.executer(Action::OublierSuivi(1), &ctx);
    assert_eq!(app.bib.jeu(1).unwrap().suivi, None);
}

#[test]
fn localiser_un_jeu_propose_de_reparer_ses_voisins_deplaces() {
    let mut app = app_de_test("voisins_app", config_de_reference());
    let racine = app.bib.dossiers.racine.clone();
    let (vieux, neuf) = (racine.join("ancien"), racine.join("nouveau"));
    for (id, nom) in [(1, "un"), (2, "deux")] {
        app.bib.config.jeu_mut(id).unwrap().exe = vieux.join(nom).join(format!("{nom}.exe"));
        let present = neuf.join(nom).join(format!("{nom}.exe"));
        std::fs::create_dir_all(present.parent().unwrap()).unwrap();
        std::fs::write(&present, "x").unwrap();
    }
    app.adopter_exe(1, neuf.join("un/un.exe"));
    let Some(Dialogue::VoisinsDeplaces { voisins }) = &app.dialogue else {
        panic!("la proposition est attendue");
    };
    assert_eq!(voisins.len(), 1);

    app.deplacer_les_voisins();
    assert!(app.dialogue.is_none());
    assert_eq!(app.bib.jeu(2).unwrap().exe, neuf.join("deux/deux.exe"));
    assert!(app.notification.as_ref().unwrap().texte.contains("1 jeu"));
    let _ = std::fs::remove_dir_all(&racine);
}

#[test]
fn un_clic_dans_les_statistiques_ouvre_la_fiche_du_jeu() {
    let mut app = app_de_test("stats_fiche", config_de_reference());
    let ctx = egui::Context::default();
    app.vue = Vue::Statistiques;
    app.section = Section::Favoris;
    app.executer(Action::AllerAuJeu(2), &ctx);
    assert_eq!(app.vue, Vue::Bibliotheque);
    assert_eq!(app.selection, Some(2));
    assert!(app.defiler_bureau);
}

#[test]
fn vider_le_cache_dit_ce_qui_n_a_pas_pu_etre_efface() {
    let mut app = app_de_test("cache_refus", config_de_reference());
    let cache = app.bib.dossiers.cache.clone();
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("a.png"), b"x").unwrap();
    app.vider_cache();
    assert!(!cache.join("a.png").exists());
    assert!(app.notification.as_ref().unwrap().texte.contains("vidé"));

    // Un élément que `remove_file` ne peut pas retirer (ici un dossier) reste.
    std::fs::create_dir_all(cache.join("verrou")).unwrap();
    app.vider_cache();
    let texte = app.notification.as_ref().unwrap().texte.clone();
    assert!(!texte.contains("vidé"), "{texte}");
    assert!(texte.contains("1 élément"), "{texte}");
}

#[test]
fn un_dossier_illisible_au_scan_est_signale() {
    let mut app = app_de_test("scan_illisible", config_de_reference());
    let bilan = scan::Bilan {
        illisibles: vec![PathBuf::from("D:/Jeux")],
        ..Default::default()
    };
    app.signaler_problemes_de_scan(&bilan);
    let texte = app.notification.as_ref().unwrap().texte.clone();
    assert!(
        texte.contains("illisible") && texte.contains("D:/Jeux"),
        "{texte}"
    );
}

#[test]
fn le_rappel_du_launcher_n_est_permis_que_quand_le_jeu_ne_tourne_plus() {
    // Vu il y a dix minutes : il est fermé, le launcher attend la fin de la partie.
    let (app, _emetteur) = app_avec_partie("rappel_ferme", 600, Duration::ZERO);
    assert!(app.rappel_permis());
    // Vu à l'instant : le jeu tourne, la manette lui appartient.
    let (app, _emetteur) = app_avec_partie("rappel_en_jeu", 0, Duration::ZERO);
    assert!(!app.rappel_permis());
    // Aucune partie : rien à rappeler.
    assert!(!app_de_test("rappel_aucun", config_de_reference()).rappel_permis());
}

#[test]
fn la_fermeture_du_launcher_compte_jusqu_au_dernier_releve_du_jeu() {
    // Le jeu s'est fermé il y a 5 minutes ; le launcher se ferme maintenant, avant
    // que la surveillance ait conclu : la durée s'arrête au dernier relevé.
    let (mut app, _tx) = app_avec_partie("fermeture_duree", 1200, Duration::ZERO);
    let debut = app.parties[0].debut.unwrap();
    app.parties[0]
        .dernier_vu
        .store(debut + 900, Ordering::Relaxed);
    app.enregistrer_parties_en_cours();
    let session = *app.bib.jeu(1).unwrap().sessions.last().unwrap();
    assert_eq!(session.debut, debut);
    assert_eq!(session.duree, 900);
}

#[test]
fn une_partie_longue_est_enregistree_avant_sa_fin() {
    let (mut app, _tx) = app_avec_partie("point_controle", 600, POINT_DE_CONTROLE * 2);
    let avant = app.bib.jeu(1).unwrap().temps_jeu;
    app.suivre_parties(&egui::Context::default());
    let jeu = app.bib.jeu(1).unwrap();
    assert!(
        jeu.temps_jeu >= avant + 600,
        "{} -> {}",
        avant,
        jeu.temps_jeu
    );
    let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
    assert!(ecrit.contains(&format!(
        "\"duree\": {}",
        jeu.sessions.last().unwrap().duree
    )));
    assert_eq!(app.parties.len(), 1, "la partie continue");
}

#[test]
fn la_liste_des_sauvegardes_arrive_sans_bloquer_l_interface() {
    let mut app = app_de_test("sauvegardes_fil", config_de_reference());
    let dossier = app.bib.dossiers.sauvegardes.clone();
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(dossier.join("config_2026-02-01.json"), "{\"jeux\": []}").unwrap();
    app.rafraichir_sauvegardes();
    // L'appel rend la main ; la liste arrive ensuite, image après image.
    let debut = Instant::now();
    while app.sauvegardes_en_cours_de_lecture() && debut.elapsed() < Duration::from_secs(5) {
        app.suivre_sauvegardes(&egui::Context::default());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.sauvegardes_en_cours_de_lecture());
    assert_eq!(app.sauvegardes.len(), 1);
    assert_eq!(app.sauvegardes[0].nb_jeux, Some(0));
}

#[test]
fn un_fil_de_surveillance_mort_libere_la_partie() {
    let (mut app, tx) = app_avec_partie("fil_mort", 600, Duration::from_secs(10));
    drop(tx);
    app.suivre_parties(&egui::Context::default());
    assert!(app.parties.is_empty(), "la partie ne reste pas en cours");
    let n = app.notification.as_ref().unwrap();
    assert!(n.texte.contains("n'a pas pu être mesuré"), "{}", n.texte);
}

#[test]
fn une_fin_suivie_de_la_fermeture_du_canal_n_est_comptee_qu_une_fois() {
    let (mut app, tx) = app_avec_partie("fin_puis_ferme", 600, Duration::from_secs(10));
    let debut = app.parties[0].debut.unwrap();
    let avant = app.bib.jeu(1).unwrap().sessions.len();
    tx.send(MsgPartie::Fin {
        debut,
        fin: debut + 900,
    })
    .unwrap();
    drop(tx);
    app.suivre_parties(&egui::Context::default());
    assert_eq!(app.bib.jeu(1).unwrap().sessions.len(), avant + 1);
    assert!(
        app.notification
            .as_ref()
            .unwrap()
            .texte
            .contains("terminée")
    );
}

#[test]
fn un_point_de_controle_recent_n_ecrit_rien() {
    let (mut app, _tx) = app_avec_partie("point_recent", 600, Duration::from_secs(10));
    let avant = app.bib.jeu(1).unwrap().sessions.len();
    app.suivre_parties(&egui::Context::default());
    assert_eq!(app.bib.jeu(1).unwrap().sessions.len(), avant);
}

#[test]
fn la_fin_de_partie_remplace_le_point_de_controle() {
    let (mut app, tx) = app_avec_partie("point_puis_fin", 600, POINT_DE_CONTROLE * 2);
    let debut = app.parties[0].debut.unwrap();
    let avant = app.bib.jeu(1).unwrap().clone();
    app.suivre_parties(&egui::Context::default());
    tx.send(MsgPartie::Fin {
        debut,
        fin: debut + 1500,
    })
    .unwrap();
    app.suivre_parties(&egui::Context::default());
    let jeu = app.bib.jeu(1).unwrap();
    assert_eq!(
        jeu.sessions.len(),
        avant.sessions.len() + 1,
        "une seule session"
    );
    assert_eq!(jeu.temps_jeu, avant.temps_jeu + 1500);
    assert_eq!(jeu.sessions.last().unwrap().duree, 1500);
}

#[test]
fn rejouer_le_dernier_message_le_remontre_sans_le_remplacer() {
    let mut app = app_de_test("rejouer", config_de_reference());
    app.rejouer_dernier_message();
    assert!(app.notification.is_none(), "rien à rejouer au départ");
    app.notifier_erreur("Impossible d'enregistrer.");
    app.notification = None;
    app.erreur_du_tour = false;
    app.notifier("Jeu ajouté.");
    app.notification = None;
    app.rejouer_dernier_message();
    let n = app.notification.as_ref().unwrap();
    assert_eq!(n.texte, "Jeu ajouté.");
    assert!(!n.erreur);
    assert_eq!(app.dernier_message.as_ref().unwrap().0, "Jeu ajouté.");
}

#[test]
fn la_notification_se_pose_au_dessus_de_la_barre_d_aide_en_plein_ecran() {
    assert_eq!(marge_basse_notification(false, true, 0.0), 20.0);
    assert_eq!(marge_basse_notification(false, false, 90.0), 20.0);
    assert_eq!(
        marge_basse_notification(true, true, 0.0),
        20.0 + xmb::HAUTEUR_BARRE_AIDE
    );
    assert_eq!(marge_basse_notification(true, false, 90.0), 110.0);
}

#[test]
fn l_echelle_choisie_prime_et_l_automatique_ne_change_rien_au_bureau() {
    use crate::config::Echelle;
    let ctx = egui::Context::default();
    let mut app = app_de_test("echelle", config_de_reference());
    assert_eq!(app.facteur_echelle(&ctx), 1.0);
    app.mode_tv = true;
    // Sans taille d'écran connue, « Automatique » reste à 100 %.
    assert_eq!(app.facteur_echelle(&ctx), 1.0);
    app.changer_echelle(Echelle::Pct150);
    assert_eq!(app.facteur_echelle(&ctx), 1.5);
    app.mode_tv = false;
    assert_eq!(app.facteur_echelle(&ctx), 1.5);
    // egui applique le nouveau zoom au début de la passe suivante.
    ctx.run_ui(Default::default(), |_| app.appliquer_echelle(&ctx))
        .textures_delta
        .clear();
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    assert_eq!(ctx.zoom_factor(), 1.5);
    let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
    assert!(ecrit.contains("Pct150"), "le choix n'est pas enregistré");
}

#[test]
fn fermer_une_boite_introuvable_vaut_plus_tard() {
    let mut app = app_de_test("introuvable_fermee", config_de_reference());
    app.dialogue = Some(Dialogue::Introuvable(1));
    app.introuvables_a_proposer = vec![2, 3];
    app.fermer_dialogue();
    assert!(app.dialogue.is_none());
    assert!(
        app.introuvables_a_proposer.is_empty(),
        "la file doit être vidée"
    );
}

#[test]
fn fermer_une_autre_boite_garde_la_file_des_introuvables() {
    let mut app = app_de_test("autre_boite_fermee", config_de_reference());
    app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
    app.introuvables_a_proposer = vec![2, 3];
    app.fermer_dialogue();
    assert!(app.dialogue.is_none());
    assert_eq!(app.introuvables_a_proposer, [2, 3]);
}

#[test]
fn config_illisible_bloque_l_ecriture_et_previent() {
    let mut app = app_de_test("illisible", Config::default());
    std::fs::write(&app.bib.dossiers.config, "contenu d'origine").unwrap();
    app.bloquer_ecriture("accès refusé".into());
    assert!(
        app.notification
            .as_ref()
            .unwrap()
            .texte
            .contains("accès refusé")
    );
    app.sauver();
    assert_eq!(
        std::fs::read_to_string(&app.bib.dossiers.config).unwrap(),
        "contenu d'origine"
    );
}

#[test]
fn une_erreur_qui_bloque_l_enregistrement_reste_affichee() {
    let mut app = app_de_test("erreur_persistante", Config::default());
    app.bloquer_ecriture("accès refusé".into());
    let n = app.notification.as_mut().unwrap();
    assert!(n.persistante);
    n.depuis = Instant::now()
        .checked_sub(DUREE_NOTIF * 20)
        .expect("horloge assez avancée");
    assert!(!n.expiree(), "une erreur bloquante ne s'efface pas seule");

    // Une notification ordinaire ou une autre erreur ne la recouvre pas.
    app.erreur_du_tour = false;
    app.notifier("Jeu ajouté.");
    app.notifier_erreur("Autre erreur.");
    assert!(texte_notification(&app).contains("accès refusé"));
}

#[test]
fn une_notification_ordinaire_s_efface_apres_quelques_secondes() {
    let mut app = app_de_test("notif_ordinaire", Config::default());
    app.notifier("Jeu ajouté.");
    let n = app.notification.as_mut().unwrap();
    assert!(!n.persistante && !n.expiree());
    n.depuis = Instant::now()
        .checked_sub(DUREE_NOTIF * 2)
        .expect("horloge assez avancée");
    assert!(n.expiree());
}

#[test]
fn la_config_invalide_est_aussi_persistante() {
    let mut app = app_de_test("invalide_persistante", Config::default());
    app.signaler_config_invalide(None);
    assert!(app.notification.as_ref().unwrap().persistante);
}

#[test]
fn une_config_plus_recente_bloque_l_ecriture_et_previent() {
    let mut app = app_de_test("config_recente", config_de_reference());
    app.signaler_config_plus_recente(99);
    let n = app.notification.as_ref().unwrap();
    assert!(n.erreur && n.persistante);
    assert!(n.texte.contains("plus récente"), "{}", n.texte);
    assert!(app.bib.ecriture_bloquee.is_some());
    assert!(app.bib.sauver().is_err(), "aucune écriture sur le fichier");
}

#[test]
fn le_repli_des_donnees_est_signale_a_l_utilisateur() {
    let mut app = app_de_test("repli_donnees", config_de_reference());
    app.signaler_repli(crate::config::Repli::AppData);
    let n = app.notification.as_ref().unwrap();
    assert!(!n.persistante && n.texte.contains("pas accessible en écriture"));
    // Dans %TEMP%, les données peuvent disparaître : le message reste.
    app.notification = None;
    app.signaler_repli(crate::config::Repli::Temp);
    let n = app.notification.as_ref().unwrap();
    assert!(n.erreur && n.persistante, "{}", n.texte);
    assert!(n.texte.contains("disparaître"));
}

fn texte_notification(app: &App) -> &str {
    app.notification.as_ref().map_or("", |n| n.texte.as_str())
}

#[test]
fn actions_de_navigation_et_de_reglage() {
    let mut app = app_de_test("actions", config_de_reference());
    let ctx = egui::Context::default();
    app.filtre_statut = Some(Statut::EnCours);
    app.vue = Vue::Statistiques;
    app.executer(Action::AllerSection(Section::Favoris), &ctx);
    assert_eq!(app.vue, Vue::Bibliotheque);
    assert_eq!(app.section, Section::Favoris);
    assert_eq!(app.filtre_statut, None);

    app.executer(Action::ChangerTri(Tri::TempsDeJeu), &ctx);
    app.executer(Action::ChangerAffichage(Affichage::Liste), &ctx);
    app.executer(Action::BasculerBarre, &ctx);
    let relue = Config::charger(&app.bib.dossiers.config);
    assert_eq!(relue.tri, Tri::TempsDeJeu);
    assert_eq!(relue.affichage, Affichage::Liste);
    assert!(relue.barre_repliee);

    app.executer(Action::VerifierIntrouvables, &ctx);
    assert_eq!(texte_notification(&app), "4 jeux introuvables.");
    app.executer(Action::Rescanner, &ctx);
    assert_eq!(
        texte_notification(&app),
        "Aucun dossier scanné pour l'instant."
    );
    app.executer(Action::RecupererImages, &ctx);
    assert!(texte_notification(&app).starts_with("Ajoutez d'abord votre clé SteamGridDB"));
}

#[test]
fn actions_sur_un_jeu() {
    let mut app = app_de_test("actions_jeu", config_de_reference());
    let ctx = egui::Context::default();
    app.executer(Action::BasculerFavori(3), &ctx);
    app.executer(Action::Renommer(3, "Forêt Retrouvée".into()), &ctx);
    app.executer(Action::Selectionner(3), &ctx);
    assert_eq!(app.selection, Some(3));
    let relue = Config::charger(&app.bib.dossiers.config);
    let jeu = relue.jeux.iter().find(|j| j.id == 3).unwrap();
    assert!(jeu.favori);
    assert_eq!(jeu.nom, "Forêt Retrouvée");

    app.executer(Action::EditerNotes(1), &ctx);
    assert!(matches!(
        &app.dialogue,
        Some(Dialogue::Notes { id: 1, statut: Statut::EnCours, texte }) if texte == "Reprendre au chapitre 3"
    ));
    app.executer(Action::EditerArguments(1), &ctx);
    assert!(matches!(
        &app.dialogue,
        Some(Dialogue::Arguments { id: 1, texte }) if texte == "-fenetre"
    ));
    app.executer(Action::DemanderRetrait(2), &ctx);
    assert!(matches!(app.dialogue, Some(Dialogue::Retirer(2))));
}

#[test]
fn tags_ajoutes_retires_et_supprimes_partout() {
    let mut app = app_de_test("tags", config_de_reference());
    app.ajouter_tag(3, "Coop");
    app.retirer_tag(1, "Rétro");
    let tags = |app: &App| app.bib.config.tags();
    assert_eq!(tags(&app), vec![("Coop".to_string(), 3)]);
    app.supprimer_tag_partout("coop");
    assert!(tags(&app).is_empty());
    assert!(Config::charger(&app.bib.dossiers.config).tags().is_empty());
}

fn candidat(exe: &str, nom: &str) -> Candidat {
    Candidat {
        exe: PathBuf::from(exe),
        nom: nom.into(),
        cible_suppression: PathBuf::from(exe).parent().unwrap().to_path_buf(),
        coche: true,
        groupe: nom.into(),
        doublon: false,
        ignore: false,
    }
}

#[test]
fn les_jeux_introuvables_sont_proposes_un_par_un() {
    let mut app = app_de_test("introuvables_file", config_de_reference());
    assert_eq!(app.bib.manquants.len(), 4);
    app.proposer_introuvables();

    // Rien ne s'ouvre par-dessus une autre fenêtre.
    app.aide_ouverte = true;
    app.proposer_introuvable_suivant();
    assert!(app.dialogue.is_none());
    app.aide_ouverte = false;

    app.proposer_introuvable_suivant();
    assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));
    // Le dialogue ouvert n'est pas remplacé.
    app.proposer_introuvable_suivant();
    assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));

    app.retirer(1);
    app.dialogue = None;
    app.proposer_introuvable_suivant();
    assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(2))));

    app.reporter_introuvables();
    app.proposer_introuvable_suivant();
    assert!(app.dialogue.is_none(), "« Plus tard » vide la file");
}

#[test]
fn un_import_sans_cle_ne_lance_pas_la_recuperation_d_images() {
    let mut app = app_de_test("import_sans_cle", config_de_reference());
    app.cle_sgdb.clear();
    let ctx = egui::Context::default();
    app.importer_revue(vec![candidat("C:/absent/neuf/neuf.exe", "Neuf")], &ctx);
    assert!(app.lot_visuels.is_none());
    assert_eq!(app.notification.as_ref().unwrap().texte, "1 jeu importé.");
}

#[test]
fn seuls_les_jeux_importes_sont_completes() {
    let mut app = app_de_test("import_cible", config_de_reference());
    let ids = app.bib.importer_candidats(vec![
        candidat("C:/absent/a/a.exe", "A"),
        candidat("C:/absent/b/b.exe", "B"),
    ]);
    assert_eq!(ids, vec![5, 6]);
    let vises: Vec<u64> = app
        .jeux_incomplets(Some(&ids))
        .iter()
        .map(|j| j.0)
        .collect();
    assert_eq!(vises, vec![5, 6]);
    assert_eq!(app.jeux_incomplets(None).len(), 6);
}

#[test]
fn import_par_fusion_n_ajoute_que_les_jeux_absents() {
    let mut app = app_de_test("fusion", config_de_reference());
    let mut autre = Config::default();
    for exe in ["C:/ABSENT/cite.exe", "C:/ailleurs/nouveau.exe"] {
        let id = autre.nouvel_id();
        autre
            .jeux
            .push(Jeu::nouveau(id, "Importé".into(), PathBuf::from(exe), None));
    }
    app.importer_par_fusion(autre);
    assert_eq!(app.bib.config.jeux.len(), 5);
    assert_eq!(texte_notification(&app), "1 jeu importé.");
    assert!(app.bib.manquants.contains(&5));
    assert_eq!(Config::charger(&app.bib.dossiers.config).jeux.len(), 5);
}

#[test]
fn fenetre_minuscule_detectee() {
    assert!(fenetre_trop_petite(egui::vec2(64.0, 64.0)));
    assert!(fenetre_trop_petite(egui::vec2(1200.0, 100.0)));
    assert!(!fenetre_trop_petite(egui::Vec2::from(
        theme::TAILLE_MIN_FENETRE
    )));
    assert!(!fenetre_trop_petite(egui::Vec2::from(
        theme::TAILLE_FENETRE
    )));
}

#[test]
fn apercu_des_notes_sur_une_ligne() {
    assert_eq!(apercu_notes("  a\n\n b  c "), "a b c");
    assert_eq!(apercu_notes(""), "");
}

#[test]
fn apercu_des_notes_coupe_les_longs_textes() {
    let long = "é".repeat(APERCU_NOTES_MAX + 10);
    let apercu = apercu_notes(&long);
    assert_eq!(apercu.chars().count(), APERCU_NOTES_MAX + 1);
    assert!(apercu.ends_with('…'));
    assert_eq!(
        apercu_notes(&"é".repeat(APERCU_NOTES_MAX)).chars().count(),
        APERCU_NOTES_MAX
    );
}

#[test]
fn la_migration_des_dossiers_de_collection_ne_bloque_pas_le_demarrage() {
    let base = std::env::temp_dir().join(format!("omni_app_migration_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let exe = base.join("collection/5132/Jeu/Jeu/jeu.exe");
    // Deux jeux dans la collection : c'est ce qui la fait reconnaître comme telle.
    let autre = base.join("collection/5329/Autre/Autre/autre.exe");
    for chemin in [&exe, &autre] {
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        std::fs::write(chemin, b"x").unwrap();
    }
    let ancien = format!(
        r#"{{"version":5,"prochain_id":2,"jeux":[
        {{"id":1,"nom":"Jeu","exe":{exe:?},"cible_suppression":{coll:?}}}]}}"#,
        coll = base.join("collection"),
    );
    let config = Config::depuis_json(&ancien).unwrap();
    let mut app = app_de_test("migration_fil", config);

    // Au retour du constructeur, rien n'est encore réparé : le parcours est parti
    // dans un fil.
    assert!(app.reparation_en_cours.is_some());
    assert_eq!(
        app.bib.config.jeux[0].cible_suppression,
        Some(base.join("collection"))
    );

    let ctx = egui::Context::default();
    for _ in 0..200 {
        app.suivre_reparation(&ctx);
        if app.reparation_en_cours.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(app.reparation_en_cours.is_none(), "le fil n'a pas conclu");
    assert_eq!(
        app.bib.config.jeux[0].cible_suppression,
        Some(base.join("collection/5132"))
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn l_echelle_automatique_se_stabilise_sur_la_taille_de_l_ecran() {
    for (physique, attendu) in [(1080.0_f32, 1.25), (1440.0, 1.5), (2160.0, 2.5)] {
        let ctx = egui::Context::default();
        let mut app = app_de_test("echelle_stable", config_de_reference());
        app.mode_tv = true;
        let mut suite = Vec::new();
        for _ in 0..8 {
            // Comme egui-winit : la taille de l'écran est divisée par le zoom du moment.
            let mut entree = egui::RawInput::default();
            let vue = entree.viewports.entry(egui::ViewportId::ROOT).or_default();
            vue.native_pixels_per_point = Some(1.0);
            vue.monitor_size = Some(egui::vec2(2560.0, physique) / ctx.zoom_factor());
            ctx.run_ui(entree, |_| app.appliquer_echelle(&ctx))
                .textures_delta
                .clear();
            suite.push(ctx.zoom_factor());
        }
        // La première image décide, la deuxième applique : ensuite rien ne bouge.
        assert_eq!(
            suite[2..],
            [attendu; 6],
            "écran de {physique} px : {suite:?}"
        );
    }
}

/// Une app dont la boîte « Statut et notes » du jeu 1 contient une saisie.
fn app_avec_notes_tapees(nom: &str) -> App {
    let mut app = app_de_test(nom, config_de_reference());
    app.dialogue = Some(Dialogue::Notes {
        id: 1,
        statut: Statut::Termine,
        texte: "Code du coffre : 4512".into(),
    });
    app
}

#[test]
fn fermer_les_notes_les_enregistre() {
    let mut app = app_avec_notes_tapees("notes_fermees");
    app.fermer_dialogue();
    assert!(app.dialogue.is_none());
    let jeu = app.bib.jeu(1).unwrap();
    assert_eq!(jeu.notes, "Code du coffre : 4512");
    assert_eq!(jeu.statut, Statut::Termine);
    let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
    assert!(ecrit.contains("Code du coffre"), "écrit sur le disque");
    assert!(app.notification.is_some(), "l'enregistrement est dit");
}

#[test]
fn les_notes_survivent_a_la_fermeture_du_launcher_et_au_plein_ecran() {
    let mut app = app_avec_notes_tapees("notes_sortie");
    eframe::App::on_exit(&mut app, None);
    assert_eq!(app.bib.jeu(1).unwrap().notes, "Code du coffre : 4512");

    let mut app = app_avec_notes_tapees("notes_plein_ecran");
    app.basculer_mode_tv(&egui::Context::default());
    assert_eq!(app.bib.jeu(1).unwrap().notes, "Code du coffre : 4512");
}

#[test]
fn fermer_des_notes_inchangees_ne_dit_rien() {
    let mut app = app_de_test("notes_inchangees", config_de_reference());
    app.executer(Action::EditerNotes(1), &egui::Context::default());
    app.fermer_dialogue();
    assert!(app.notification.is_none());
}

#[test]
fn le_temps_de_jeu_se_corrige_a_la_main() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("temps_corrige", config_de_reference());
    let sessions = app.bib.jeu(1).unwrap().sessions.len();
    app.executer(Action::EditerTemps(1), &ctx);
    assert!(matches!(
        &app.dialogue,
        Some(Dialogue::TempsDeJeu { id: 1, texte }) if texte == "2 h"
    ));
    assert!(app.corriger_temps(1, "12 h 30"));
    let jeu = app.bib.jeu(1).unwrap();
    assert_eq!(jeu.temps_jeu, 45_000);
    assert_eq!(jeu.sessions.len(), sessions, "les parties datées restent");
    let relue = Config::charger(&app.bib.dossiers.config);
    assert_eq!(relue.jeux[0].temps_jeu, 45_000);

    assert!(!app.corriger_temps(1, "douze"));
    assert_eq!(app.bib.jeu(1).unwrap().temps_jeu, 45_000);
    assert!(app.notification.as_ref().unwrap().erreur);
}

#[test]
fn l_ecran_vide_propose_de_restaurer_la_bibliotheque() {
    let mut app = app_de_test("vide_restaurer", Config::default());
    let textes = essais::textes_dessines(|ui| app.bibliotheque(ui, &mut Vec::new()));
    assert!(
        textes
            .iter()
            .any(|t| t.contains("Restaurer ma bibliothèque")),
        "{textes:?}"
    );
    let sauvegarde = |date, nb_jeux| sauvegarde::InfoSauvegarde {
        chemin: PathBuf::from(format!("{date}.json")),
        date,
        nb_jeux,
    };
    // Une sauvegarde vide ou illisible ne restaurerait rien.
    app.sauvegardes = vec![
        sauvegarde(3, Some(0)),
        sauvegarde(2, None),
        sauvegarde(1, Some(8)),
    ];
    let dates: Vec<u64> = app.sauvegardes_utiles().iter().map(|s| s.date).collect();
    assert_eq!(dates, [1]);
}

#[test]
fn le_jeu_au_hasard_est_propose_avant_d_etre_lance() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("hasard_propose", config_de_reference());
    let tire = |app: &App| match app.dialogue {
        Some(Dialogue::Hasard(id)) => id,
        _ => panic!("un jeu doit être proposé"),
    };
    app.executer(Action::JeuAuHasard, &ctx);
    assert!(app.parties.is_empty(), "rien n'est lancé");
    // « Un autre » ne repropose jamais le même jeu.
    for _ in 0..20 {
        let avant = tire(&app);
        app.executer(Action::JeuAuHasard, &ctx);
        assert_ne!(tire(&app), avant);
    }
    // Avec un seul jeu, il n'y en a pas d'autre : il reste proposé.
    app.recherche = app.bib.jeu(1).unwrap().nom.clone();
    app.dialogue = None;
    app.executer(Action::JeuAuHasard, &ctx);
    app.executer(Action::JeuAuHasard, &ctx);
    assert_eq!(tire(&app), 1);
}

#[test]
fn valider_le_temps_propose_garde_les_secondes() {
    let mut app = app_de_test("temps_inchange", config_de_reference());
    let temps = 3 * 3600 + 59 * 60 + 40;
    app.bib.definir_temps(1, temps);
    let propose = actions::temps_a_corriger(app.bib.jeu(1).unwrap());
    assert!(app.corriger_temps(1, &propose));
    assert_eq!(app.bib.jeu(1).unwrap().temps_jeu, temps);
    assert!(app.corriger_temps(1, "4 h"));
    assert_eq!(app.bib.jeu(1).unwrap().temps_jeu, 4 * 3600);
}

/// Une image présentée avant le dessin ne doit pas assombrir la fenêtre.
#[test]
fn la_fenetre_s_efface_avec_le_fond_du_theme() {
    let app = app_de_test("fond_efface", config_de_reference());
    let ctx = egui::Context::default();
    theme::appliquer(&ctx, crate::config::Theme::Nord, None);
    let couleur = eframe::App::clear_color(&app, &ctx.global_style().visuals);
    assert_eq!(couleur, theme::p().bg_main.to_normalized_gamma_f32());
    assert_eq!(couleur[3], 1.0, "opaque");
}

#[test]
fn les_options_de_lancement_d_un_jeu_se_changent_par_les_actions() {
    let mut app = app_de_test("options_lancement", config_de_reference());
    let ctx = egui::Context::default();
    app.executer(Action::BasculerAdministrateur(1), &ctx);
    assert!(app.bib.jeu(1).unwrap().administrateur);
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("administrateur"), "{message}");
    app.executer(Action::BasculerAdministrateur(1), &ctx);
    assert!(!app.bib.jeu(1).unwrap().administrateur);

    app.adopter_dossier_travail(1, Some(PathBuf::from("C:/jeux/donnees")));
    assert_eq!(
        app.bib.jeu(1).unwrap().dossier_travail,
        Some(PathBuf::from("C:/jeux/donnees"))
    );
    app.executer(Action::OublierDossierTravail(1), &ctx);
    assert!(app.bib.jeu(1).unwrap().dossier_travail.is_none());
    let relue = Config::charger(&app.bib.dossiers.config);
    assert!(relue.jeux[0].dossier_travail.is_none(), "enregistré");
}

#[test]
fn un_jeu_demande_de_l_exterieur_passe_par_le_lancement_normal() {
    let mut app = app_de_test("demande_externe", config_de_reference());
    let ctx = egui::Context::default();
    // L'exécutable du jeu 1 n'existe pas : on arrive à la question « introuvable »
    // sans rien lancer.
    app.lancer_demande(1, &ctx);
    assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));

    app.dialogue = None;
    app.lancer_demande(9999, &ctx);
    assert!(app.dialogue.is_none());
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("plus dans la bibliothèque"), "{message}");
}

#[test]
fn une_demande_deposee_par_une_autre_ouverture_est_suivie() {
    let mut app = app_de_test("demande_deposee", config_de_reference());
    let ctx = egui::Context::default();
    let (envoi, reception) = channel();
    app.demandes = Some(reception);
    envoi.send(1).unwrap();
    app.suivre_demandes(&ctx);
    assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));
}

#[cfg(windows)]
#[test]
fn un_raccourci_de_bureau_lance_le_jeu_par_son_numero() {
    let mut app = app_de_test("raccourci_jeu", config_de_reference());
    let dossier = app.bib.dossiers.racine.join("bureau_essai");
    std::fs::create_dir_all(&dossier).unwrap();
    app.bib.config.jeux[0].nom = "Cité: Néon?".into();

    let premier = app
        .creer_raccourci_dans(1, &dossier)
        .expect("raccourci créé");
    assert_eq!(premier.file_name().unwrap(), "Cité Néon.lnk");
    assert_eq!(
        crate::raccourci::cible(&premier),
        std::env::current_exe().ok(),
        "le raccourci ouvre le launcher"
    );
    let second = app
        .creer_raccourci_dans(1, &dossier)
        .expect("second raccourci");
    assert_eq!(
        second.file_name().unwrap(),
        "Cité Néon (2).lnk",
        "rien n'est écrasé"
    );
    assert!(premier.is_file() && second.is_file());
}

#[test]
fn ajouter_un_fichier_avec_un_programme_selectionne_le_nouveau_jeu() {
    let mut app = app_de_test("avec_programme", config_de_reference());
    let ctx = egui::Context::default();
    app.ajouter_avec_programme(
        PathBuf::from("C:/emu/snes.exe"),
        vec![PathBuf::from("D:/roms/Zelda_3.sfc")],
        &ctx,
    );
    let nouveau = app.bib.config.jeux.last().unwrap();
    assert_eq!(nouveau.nom, "Zelda 3");
    assert_eq!(app.selection, Some(nouveau.id));
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("Zelda 3"), "{message}");
}

#[test]
fn les_informations_du_formulaire_s_enregistrent_ou_sont_refusees_en_bloc() {
    let mut app = app_de_test("infos_formulaire", config_de_reference());
    assert!(app.enregistrer_infos(1, "1998", "RPG", "Square", "Long."));
    let jeu = app.bib.jeu(1).unwrap();
    assert_eq!((jeu.annee, jeu.genre.as_str()), (Some(1998), "RPG"));
    let relue = Config::charger(&app.bib.dossiers.config);
    assert_eq!(relue.jeux[0].annee, Some(1998), "enregistré");

    // Une année fausse n'enregistre rien, pas même le genre.
    assert!(!app.enregistrer_infos(1, "abc", "Autre", "Autre", "Autre"));
    assert_eq!(app.bib.jeu(1).unwrap().genre, "RPG");
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("année"), "{message}");
}

#[test]
fn une_mise_a_jour_installee_propose_de_redemarrer() {
    use crate::app::mises_a_jour::EtatMaj;
    use std::sync::mpsc::channel;

    let mut app = app_de_test("maj_installee", config_de_reference());
    let (envoi, reception) = channel();
    app.maj = EtatMaj::Installation {
        version: "3.1.2".into(),
        courant: PathBuf::from("C:/jeux/omni_launcher.exe"),
        reception,
    };
    app.suivre_maj();
    assert!(
        matches!(app.maj, EtatMaj::Installation { .. }),
        "rien reçu : on attend"
    );

    envoi.send(Ok(())).unwrap();
    app.suivre_maj();

    assert!(matches!(&app.maj, EtatMaj::Installee { version, .. } if version == "3.1.2"));
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("3.1.2"), "{message}");
}

#[test]
fn un_echec_d_installation_se_dit_et_laisse_la_version_disponible_a_reessayer() {
    use crate::app::mises_a_jour::EtatMaj;
    use std::sync::mpsc::channel;

    let mut app = app_de_test("maj_echec", config_de_reference());
    let (envoi, reception) = channel();
    app.maj = EtatMaj::Installation {
        version: "3.1.2".into(),
        courant: PathBuf::from("C:/jeux/omni_launcher.exe"),
        reception,
    };
    envoi.send(Err("Connexion impossible".to_string())).unwrap();
    app.suivre_maj();

    assert!(matches!(&app.maj, EtatMaj::Erreur(m) if m.contains("Connexion impossible")));
}

#[test]
fn sans_executable_dans_la_release_l_installation_renvoie_vers_la_page() {
    use crate::app::mises_a_jour::EtatMaj;
    use crate::maj::Publication;

    let mut app = app_de_test("maj_sans_exe", config_de_reference());
    app.maj = EtatMaj::Disponible(Publication {
        version: "3.1.2".into(),
        url: crate::maj::PAGE_RELEASES.into(),
        executable: None,
    });
    app.installer_maj(&egui::Context::default());

    assert!(matches!(app.maj, EtatMaj::Disponible(_)), "rien ne démarre");
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("page"), "{message}");
}
