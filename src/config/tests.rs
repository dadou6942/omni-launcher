use super::dossiers::choisir_racine;
use super::*;

/// Format exact de `config.json` : noms et ordre des champs, variantes
/// d'enum, options à `null`. Toute différence casserait la compatibilité
/// avec les fichiers des utilisateurs.
const JSON_DE_REFERENCE: &str = r#"{
  "version": 6,
  "taille_tuile": 140.0,
  "fermer_apres_lancement": true,
  "tri": "TempsDeJeu",
  "affichage": "Jaquettes",
  "afficher_recents": true,
  "verifier_maj": true,
  "barre_repliee": false,
  "style_plein_ecran": "Xmb",
  "glyphes": "PlayStation",
  "fond_anime": true,
  "sons": true,
  "demarrer_plein_ecran": false,
  "bascule_manette": false,
  "dernier_dossier_scan": null,
  "theme": "OledNoir",
  "accent_perso": [
    10,
    20,
    30
  ],
  "prochain_id": 2,
  "jeux": [
    {
      "id": 1,
      "nom": "Jeu",
      "exe": "C:/Jeux/jeu.exe",
      "arguments": "-fenetre",
      "favori": true,
      "icone_perso": null,
      "cible_suppression": "C:/Jeux",
      "ajoute_le": 100,
      "dernier_lancement": 200,
      "temps_jeu": 60,
      "nb_lancements": 1,
      "sessions": [
        {
          "debut": 200,
          "duree": 60
        }
      ],
      "tags": [
        "Coop"
      ],
      "statut": "AJouer",
      "notes": "note",
      "jaquette": "1_jaquette_5.png",
      "banniere": null
    }
  ]
}"#;

fn config_de_reference() -> Config {
    let mut jeu = Jeu::nouveau(
        1,
        "Jeu".into(),
        PathBuf::from("C:/Jeux/jeu.exe"),
        Some(PathBuf::from("C:/Jeux")),
    );
    jeu.arguments = "-fenetre".into();
    jeu.favori = true;
    jeu.ajoute_le = 100;
    jeu.dernier_lancement = Some(200);
    jeu.nb_lancements = 1;
    jeu.ajouter_session(200, 60);
    jeu.ajouter_tag("Coop");
    jeu.statut = Statut::AJouer;
    jeu.notes = "note".into();
    jeu.jaquette = Some("1_jaquette_5.png".into());
    Config {
        fermer_apres_lancement: true,
        tri: Tri::TempsDeJeu,
        affichage: Affichage::Jaquettes,
        glyphes: Glyphes::PlayStation,
        theme: Theme::OledNoir,
        accent_perso: Some([10, 20, 30]),
        prochain_id: 2,
        jeux: vec![jeu],
        ..Config::default()
    }
}

#[test]
fn format_du_fichier_fige() {
    let json = serde_json::to_string_pretty(&config_de_reference()).unwrap();
    assert_eq!(json, JSON_DE_REFERENCE);
}

#[test]
fn l_echelle_par_defaut_n_ecrit_rien_et_se_relit() {
    let json = serde_json::to_string(&Config::default()).unwrap();
    assert!(!json.contains("echelle"), "{json}");
    let c = Config {
        echelle: Echelle::Pct150,
        ..Config::default()
    };
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains(r#""echelle":"Pct150""#), "{json}");
    assert_eq!(Config::depuis_json(&json).unwrap().echelle, Echelle::Pct150);
    // Un fichier d'avant ce réglage reste lisible.
    assert_eq!(Config::depuis_json("{}").unwrap().echelle, Echelle::Auto);
}

#[test]
fn les_champs_du_scan_ne_s_ecrivent_que_s_ils_servent() {
    let json = serde_json::to_string(&Config::default()).unwrap();
    assert!(!json.contains("fichiers_ecartes"), "{json}");
    assert!(!json.contains("dossiers_scan"), "{json}");
    let c = Config {
        dossiers_scan: vec!["D:/Jeux".into()],
        fichiers_ecartes: vec!["D:/Jeux/a.exe".into()],
        ..Config::default()
    };
    let json = serde_json::to_string(&c).unwrap();
    let relue = Config::depuis_json(&json).unwrap();
    assert_eq!(relue.fichiers_ecartes, c.fichiers_ecartes);
    assert_eq!(relue.dossiers_scan, c.dossiers_scan);
    // Un fichier d'avant ces champs reste lisible.
    let ancienne = Config::depuis_json("{}").unwrap();
    assert!(ancienne.fichiers_ecartes.is_empty());
}

#[test]
fn facteur_automatique_selon_la_hauteur_de_l_ecran() {
    assert_eq!(Echelle::facteur_auto(720.0), 1.0);
    assert_eq!(Echelle::facteur_auto(1080.0), 1.25);
    assert_eq!(Echelle::facteur_auto(1440.0), 1.5);
    assert_eq!(Echelle::facteur_auto(2160.0), 2.5);
    assert_eq!(Echelle::facteur_auto(4320.0), 2.5);
    assert_eq!(Echelle::Auto.facteur(), None);
    assert_eq!(Echelle::Pct125.facteur(), Some(1.25));
}

fn config_avec_ids(prochain: &str, ids: &[u64]) -> String {
    let jeux: Vec<String> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| format!(r#"{{"id":{id},"nom":"J{i}","exe":"C:/Jeux/j{i}.exe"}}"#))
        .collect();
    format!(
        r#"{{"version":6,"prochain_id":{prochain},"jeux":[{}]}}"#,
        jeux.join(",")
    )
}

#[test]
fn la_fenetre_est_memorisee_dans_le_dossier_des_donnees() {
    let d = Dossiers::depuis_racine(PathBuf::from("C:/Jeux/Omni/donnees"));
    assert_eq!(d.fenetre, PathBuf::from("C:/Jeux/Omni/donnees/fenetre.ron"));
}

#[test]
fn le_repli_des_donnees_suit_l_ordre_exe_appdata_temp() {
    let exe = Some(PathBuf::from("C:/Jeux/Omni/donnees"));
    let appdata = Some(PathBuf::from("C:/Users/x/AppData/Roaming"));
    let temp = PathBuf::from("C:/Temp");
    let (r, repli) = choisir_racine(exe.clone(), appdata.clone(), temp.clone(), |_| true);
    assert_eq!((r, repli), (PathBuf::from("C:/Jeux/Omni/donnees"), None));

    let sauf_exe = |d: &Path| !d.starts_with("C:/Jeux");
    let (r, repli) = choisir_racine(exe.clone(), appdata.clone(), temp.clone(), sauf_exe);
    assert_eq!(r, PathBuf::from("C:/Users/x/AppData/Roaming/OmniLauncher"));
    assert_eq!(repli, Some(Repli::AppData));

    let (r, repli) = choisir_racine(exe, appdata, temp, |_| false);
    assert_eq!(r, PathBuf::from("C:/Temp/OmniLauncher"));
    assert_eq!(repli, Some(Repli::Temp));
    let texte = Repli::Temp.message(&r);
    assert!(texte.contains("temporaire") && texte.contains("OmniLauncher"));
}

#[test]
fn l_ecriture_atomique_laisse_l_ancien_fichier_si_elle_echoue() {
    let dir = std::env::temp_dir().join(format!("omni_test_atomique_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cible = dir.join("donnees.txt");
    ecrire_atomiquement(&cible, b"ancien").unwrap();
    assert_eq!(fs::read(&cible).unwrap(), b"ancien");
    assert!(
        !chemin_temporaire(&cible).exists(),
        "pas de reste après succès"
    );

    // Le fichier temporaire ne peut pas être créé : la cible n'est pas touchée.
    fs::create_dir(chemin_temporaire(&cible)).unwrap();
    assert!(ecrire_atomiquement(&cible, b"nouveau").is_err());
    assert_eq!(fs::read(&cible).unwrap(), b"ancien");
    let _ = fs::remove_dir_all(&dir);
}

/// Ouvre `chemin` en interdisant son renommage, comme le ferait un antivirus.
#[cfg(windows)]
fn verrouiller(chemin: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    const PARTAGE_LECTURE_SEULE: u32 = 1; // FILE_SHARE_READ
    fs::OpenOptions::new()
        .read(true)
        .share_mode(PARTAGE_LECTURE_SEULE)
        .open(chemin)
        .unwrap()
}

#[cfg(windows)]
#[test]
fn un_verrou_bref_sur_le_fichier_ne_fait_pas_echouer_l_ecriture() {
    let dir = std::env::temp_dir().join(format!("omni_test_verrou_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cible = dir.join("config.json");
    fs::write(&cible, "ancien").unwrap();

    let verrou = verrouiller(&cible);
    let liberation = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(70));
        drop(verrou);
    });
    ecrire_atomiquement(&cible, b"nouveau").expect("le renommage est retenté");
    liberation.join().unwrap();
    assert_eq!(fs::read(&cible).unwrap(), b"nouveau");
    assert!(!chemin_temporaire(&cible).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn un_verrou_durable_laisse_l_ancien_fichier_et_aucun_reste() {
    let dir = std::env::temp_dir().join(format!("omni_test_verrou_long_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cible = dir.join("config.json");
    fs::write(&cible, "ancien").unwrap();
    let _verrou = verrouiller(&cible);
    assert!(ecrire_atomiquement(&cible, b"nouveau").is_err());
    assert!(!chemin_temporaire(&cible).exists(), "le .tmp est nettoyé");
    drop(_verrou);
    assert_eq!(fs::read(&cible).unwrap(), b"ancien");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn un_temps_de_jeu_demesure_sature_au_lieu_de_deborder() {
    let json = format!(
        r#"{{"version":6,"jeux":[{{"id":1,"nom":"A","exe":"C:/a.exe","temps_jeu":{},"sessions":[{{"debut":1,"duree":{}}}]}}]}}"#,
        u64::MAX - 5,
        u64::MAX - 5
    );
    let mut c = Config::depuis_json(&json).unwrap();
    let j = &mut c.jeux[0];
    j.ajouter_session(10, 100);
    assert_eq!(j.temps_jeu, u64::MAX);
    j.mettre_a_jour_session(10, 200);
    assert_eq!(j.temps_jeu, u64::MAX);
}

#[test]
fn les_collections_accentuees_se_rangent_avec_leur_lettre() {
    let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
    for tag in ["Zen", "Énigmes", "Fantaisie"] {
        j.ajouter_tag(tag);
    }
    assert_eq!(j.tags, ["Énigmes", "Fantaisie", "Zen"]);
    let c = Config {
        jeux: vec![j],
        ..Config::default()
    };
    let noms: Vec<String> = c.tags().into_iter().map(|(n, _)| n).collect();
    assert_eq!(noms, ["Énigmes", "Fantaisie", "Zen"]);
}

#[test]
fn les_tags_accentues_ne_different_pas_par_la_casse() {
    let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
    assert!(j.ajouter_tag("Rétro"));
    assert!(!j.ajouter_tag("RÉTRO"), "même tag, casse différente");
    assert!(j.a_tag("rétro"));
    let mut k = Jeu::nouveau(2, "B".into(), PathBuf::from("C:/b.exe"), None);
    k.ajouter_tag("RÉTRO");
    let c = Config {
        jeux: vec![j.clone(), k],
        ..Config::default()
    };
    assert_eq!(c.tags().len(), 1, "une seule collection : {:?}", c.tags());
    assert_eq!(c.tags()[0].1, 2);
    j.retirer_tag("rÉtRo");
    assert!(j.tags.is_empty());
}

#[test]
fn un_identifiant_en_double_est_renumerote_au_chargement() {
    let c = Config::depuis_json(&config_avec_ids("3", &[2, 2, 1])).unwrap();
    let mut ids: Vec<u64> = c.jeux.iter().map(|j| j.id).collect();
    assert_eq!(c.jeux[0].id, 2, "le premier garde son identifiant");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids.len(),
        3,
        "plus aucun doublon : {:?}",
        c.jeux.iter().map(|j| j.id).collect::<Vec<_>>()
    );
    assert!(c.prochain_id > *ids.last().unwrap());
}

#[test]
fn un_identifiant_demesure_ne_fait_pas_deborder_le_compteur() {
    let mut c = Config::depuis_json(&config_avec_ids("1", &[u64::MAX, 5])).unwrap();
    assert!(
        c.jeux.iter().all(|j| j.id <= ID_MAX),
        "id démesuré renuméroté"
    );
    assert_eq!(c.jeux[1].id, 5);
    let a = c.nouvel_id();
    let b = c.nouvel_id();
    assert_ne!(a, b);
    assert!(c.jeux.iter().all(|j| j.id != a && j.id != b));

    let mut c = Config::depuis_json(&config_avec_ids("18446744073709551615", &[1])).unwrap();
    assert!(c.prochain_id <= ID_MAX);
    assert_ne!(c.nouvel_id(), c.nouvel_id());
}

#[test]
fn une_session_mise_a_jour_remplace_la_precedente_sans_compter_deux_fois() {
    let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
    j.mettre_a_jour_session(1000, 300);
    assert_eq!((j.temps_jeu, j.sessions.len()), (300, 1));
    j.mettre_a_jour_session(1000, 900);
    assert_eq!((j.temps_jeu, j.sessions.len()), (900, 1));
    // Une autre partie est une autre session.
    j.mettre_a_jour_session(5000, 60);
    assert_eq!((j.temps_jeu, j.sessions.len()), (960, 2));
}

#[test]
fn fichier_de_reference_relu_a_l_identique() {
    let relu = Config::depuis_json(JSON_DE_REFERENCE).unwrap();
    assert_eq!(relu.jeux, config_de_reference().jeux);
    assert_eq!(
        serde_json::to_string_pretty(&relu).unwrap(),
        JSON_DE_REFERENCE
    );
    assert!(!relu.dossiers_a_reparer);
}

#[test]
fn le_launcher_reste_ouvert_apres_une_partie_sur_une_nouvelle_installation() {
    assert!(!Config::default().fermer_apres_lancement);
    // Une installation existante garde son comportement, même si son
    // fichier ne dit rien de ce réglage.
    assert!(Config::depuis_json("{}").unwrap().fermer_apres_lancement);
}

#[test]
fn fichier_vide_prend_les_valeurs_par_defaut() {
    let c = Config::depuis_json("{}").unwrap();
    assert_eq!(c.version, VERSION_CONFIG);
    assert_eq!(c.taille_tuile, 140.0);
    assert!(c.fermer_apres_lancement && c.afficher_recents && c.verifier_maj);
    assert!(c.fond_anime && c.sons);
    assert!(!c.barre_repliee && !c.demarrer_plein_ecran && !c.bascule_manette);
    assert_eq!(c.tri, Tri::Nom);
    assert_eq!(c.affichage, Affichage::Grille);
    assert_eq!(c.style_plein_ecran, StylePleinEcran::Xmb);
    assert_eq!(c.glyphes, Glyphes::Auto);
    assert_eq!(c.theme, Theme::Omni);
    assert_eq!(c.accent_perso, None);
    assert_eq!(c.dernier_dossier_scan, None);
    assert_eq!(c.prochain_id, 1);
    assert!(c.jeux.is_empty());
}

#[test]
fn jeu_minimal_et_champs_inconnus_acceptes() {
    let c = Config::depuis_json(
        r#"{"version":4,"inconnu":1,"taille_tuile":999,"prochain_id":1,
            "jeux":[{"id":7,"nom":"A","exe":"C:/a.exe","futur":true}]}"#,
    )
    .unwrap();
    assert_eq!(c.version, VERSION_CONFIG);
    assert!(c.dossiers_a_reparer);
    assert_eq!(c.taille_tuile, TAILLE_TUILE_MAX);
    assert_eq!(c.prochain_id, 8);
    let j = &c.jeux[0];
    assert_eq!((j.temps_jeu, j.nb_lancements, j.ajoute_le), (0, 0, 0));
    assert_eq!(j.statut, Statut::Aucun);
    assert!(j.tags.is_empty() && j.sessions.is_empty() && !j.favori);
}

/// Copies `config.json.*.bak` d'un dossier de données.
fn bak_du_dossier(dir: &Path) -> Vec<PathBuf> {
    let Ok(entrees) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entrees
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".bak"))
        .collect()
}

/// L'unique copie `.bak` d'un dossier de données.
fn copie_bak(dir: &Path) -> PathBuf {
    let mut copies = bak_du_dossier(dir);
    assert_eq!(copies.len(), 1, "{copies:?}");
    copies.remove(0)
}

#[test]
fn une_config_d_une_version_plus_recente_n_est_ni_copiee_ni_ecrasee() {
    let dir = std::env::temp_dir().join(format!("omni_test_recente_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let d = Dossiers::depuis_racine(dir.clone());
    let futur = format!(
        r#"{{"version":{},"jeux":[{{"id":1,"nom":"X","exe":"C:/x.exe","statut":"VarianteDuFutur"}}]}}"#,
        VERSION_CONFIG + 1
    );
    fs::write(&d.config, &futur).unwrap();
    match Config::lire_fichier(&d.config) {
        Chargement::PlusRecente(v) => assert_eq!(v, VERSION_CONFIG + 1),
        autre => panic!("attendu PlusRecente, obtenu {autre:?}"),
    }
    assert_eq!(fs::read_to_string(&d.config).unwrap(), futur);
    assert!(bak_du_dossier(&dir).is_empty());
    // Le format courant reste lu normalement.
    Config::default().sauvegarder(&d.config).unwrap();
    assert!(matches!(
        Config::lire_fichier(&d.config),
        Chargement::Lue(_)
    ));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn les_copies_bak_sont_horodatees_et_ne_s_ecrasent_pas() {
    let dir = std::env::temp_dir().join(format!("omni_test_horo_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let d = Dossiers::depuis_racine(dir.clone());
    fs::write(&d.config, "{ premier").unwrap();
    let Chargement::Corrompue(Some(nom)) = Config::lire_fichier(&d.config) else {
        panic!("attendu Corrompue avec une copie");
    };
    assert!(
        nom.starts_with("config.json.") && nom.ends_with(".bak"),
        "{nom}"
    );
    assert!(dir.join(&nom).is_file());
    // Une seconde copie, d'un autre contenu, garde le premier .bak.
    fs::write(dir.join("config.json.2000-01-01_000000.bak"), "ancien").unwrap();
    fs::write(&d.config, "{ second").unwrap();
    let _ = Config::lire_fichier(&d.config);
    assert_eq!(
        fs::read_to_string(dir.join("config.json.2000-01-01_000000.bak")).unwrap(),
        "ancien"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fichier_corrompu_copie_en_bak_et_ecriture_sans_reste() {
    let dir = std::env::temp_dir().join(format!("omni_test_bak_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let d = Dossiers::depuis_racine(dir.clone());
    fs::write(&d.config, "{ pas du json").unwrap();

    let c = Config::charger(&d.config);
    assert!(c.jeux.is_empty());
    let bak = copie_bak(&dir);
    assert_eq!(fs::read_to_string(&bak).unwrap(), "{ pas du json");

    c.sauvegarder(&d.config).unwrap();
    assert!(!d.config.with_extension("json.tmp").exists());
    assert!(Config::depuis_json(&fs::read_to_string(&d.config).unwrap()).is_ok());
    let _ = fs::remove_dir_all(&dir);
}

/// Chemin Windows qui n'est pas de l'UTF-8 valide (substitut isolé).
#[cfg(windows)]
fn chemin_non_utf8() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    let mut large: Vec<u16> = "C:\\Jeux\\".encode_utf16().collect();
    large.extend([0xD800, u16::from(b'a')]);
    PathBuf::from(std::ffi::OsString::from_wide(&large))
}

#[cfg(windows)]
#[test]
fn un_chemin_non_utf8_n_empeche_pas_d_enregistrer_les_autres_jeux() {
    let dir = std::env::temp_dir().join(format!("omni_test_utf8_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let d = Dossiers::depuis_racine(dir.clone());
    let mut c = Config::default();
    let (bon, mauvais) = (c.nouvel_id(), c.nouvel_id());
    c.jeux.push(Jeu::nouveau(
        bon,
        "Bon".into(),
        PathBuf::from("C:/Jeux/bon.exe"),
        Some(PathBuf::from("C:/Jeux")),
    ));
    c.jeux.push(Jeu::nouveau(
        mauvais,
        "Mauvais".into(),
        chemin_non_utf8(),
        Some(chemin_non_utf8()),
    ));

    c.sauvegarder(&d.config)
        .expect("la bibliothèque s'enregistre");
    let relue = Config::depuis_json(&fs::read_to_string(&d.config).unwrap()).unwrap();
    assert_eq!(relue.jeux.len(), 2);
    assert_eq!(relue.jeux[0].exe, PathBuf::from("C:/Jeux/bon.exe"));
    assert!(relue.jeux[1].exe.to_string_lossy().contains('\u{fffd}'));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fichier_enregistre_par_le_bloc_notes_reste_lisible() {
    // Le Bloc-notes ajoute une marque d'ordre des octets en tête du fichier.
    let json = serde_json::to_string(&Config::default()).unwrap();
    let config = Config::depuis_json(&format!("\u{feff}{json}"));
    assert!(config.is_ok(), "{config:?}");
}

#[test]
fn lecture_distingue_absent_invalide_et_illisible() {
    let dir = std::env::temp_dir().join(format!("omni_test_lecture_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let d = Dossiers::depuis_racine(dir.clone());
    assert!(matches!(
        Config::lire_fichier(&d.config),
        Chargement::Absente
    ));

    Config::default().sauvegarder(&d.config).unwrap();
    assert!(matches!(
        Config::lire_fichier(&d.config),
        Chargement::Lue(_)
    ));

    // Octets qui ne sont pas de l'UTF-8 : le fichier existe, sa lecture échoue.
    fs::write(&d.config, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(
        Config::lire_fichier(&d.config),
        Chargement::Illisible(_)
    ));
    assert!(
        bak_du_dossier(&dir).is_empty(),
        "rien n'est copié ni écrasé quand la lecture échoue"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn emplacements_des_donnees_figes() {
    let racine = std::env::temp_dir().join(format!("omni_test_dos_{}", std::process::id()));
    let d = Dossiers::depuis_racine(racine.clone());
    assert_eq!(d.config, racine.join("config.json"));
    assert_eq!(d.icones, racine.join("icones"));
    assert_eq!(d.cache, racine.join("cache_icones"));
    assert_eq!(d.sauvegardes, racine.join("sauvegardes"));
    assert_eq!(d.jaquettes, racine.join("jaquettes"));
    assert_eq!(d.cle_api, racine.join("cle_steamgriddb.txt"));
    assert!(d.icones.is_dir() && d.cache.is_dir());
    assert!(d.sauvegardes.is_dir() && d.jaquettes.is_dir());
    let _ = fs::remove_dir_all(&racine);
}

#[test]
fn aller_retour_json() {
    let dir = std::env::temp_dir().join(format!("omni_test_cfg_{}", std::process::id()));
    let d = Dossiers::depuis_racine(dir.clone());
    let mut c = Config::default();
    let id = c.nouvel_id();
    c.jeux.push(Jeu::nouveau(
        id,
        "Test".into(),
        PathBuf::from("C:/Jeux/Test/test.exe"),
        None,
    ));
    c.sauvegarder(&d.config).unwrap();
    let relu = Config::charger(&d.config);
    assert_eq!(relu.jeux, c.jeux);
    assert_eq!(relu.prochain_id, 2);
    assert!(relu.contient_exe(Path::new("c:\\jeux\\test\\TEST.EXE")));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn config_corrompue_donne_defaut() {
    let dir = std::env::temp_dir().join(format!("omni_test_bad_{}", std::process::id()));
    let d = Dossiers::depuis_racine(dir.clone());
    fs::write(&d.config, "{ pas du json").unwrap();
    let c = Config::charger(&d.config);
    assert!(c.jeux.is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn config_v2_se_charge() {
    let v2 = r#"{"version":2,"taille_tuile":140.0,"fermer_apres_lancement":true,
            "tri":"Nom","dernier_dossier_scan":null,"prochain_id":2,
            "jeux":[{"id":1,"nom":"Ancien","exe":"C:/Jeux/a.exe","ajoute_le":5}]}"#;
    let c = Config::depuis_json(v2).unwrap();
    assert_eq!(c.version, VERSION_CONFIG);
    assert_eq!(c.theme, Theme::Omni);
    assert_eq!(c.jeux[0].temps_jeu, 0);
    assert!(c.jeux[0].tags.is_empty());
}

#[test]
fn config_v3_se_charge() {
    let v3 = r#"{"version":3,"taille_tuile":140.0,"tri":"Nom","prochain_id":2,
            "jeux":[{"id":1,"nom":"Ancien","exe":"C:/Jeux/a.exe","tags":["Coop"]}]}"#;
    let c = Config::depuis_json(v3).unwrap();
    assert_eq!(c.version, VERSION_CONFIG);
    assert_eq!(c.affichage, Affichage::Grille);
    assert!(c.afficher_recents);
    assert!(c.verifier_maj);
    assert!(c.fond_anime && c.sons);
    assert!(!c.demarrer_plein_ecran && !c.bascule_manette);
    assert_eq!(c.style_plein_ecran, StylePleinEcran::Xmb);
    assert_eq!(c.jeux[0].statut, Statut::Aucun);
    assert!(c.jeux[0].notes.is_empty());
    assert!(c.jeux[0].jaquette.is_none());
}

#[test]
fn un_nom_d_image_hors_du_dossier_est_oublie() {
    let json = r#"{"prochain_id":5,"jeux":[
            {"id":1,"nom":"A","exe":"C:/a.exe","jaquette":"C:\\Users\\moi\\doc.png"},
            {"id":2,"nom":"B","exe":"C:/b.exe","banniere":"..\\..\\config.json"},
            {"id":3,"nom":"C","exe":"C:/c.exe","icone_perso":"../secret.png"},
            {"id":4,"nom":"D","exe":"C:/d.exe","jaquette":"4_jaquette_1.png"}]}"#;
    let c = Config::depuis_json(json).unwrap();
    assert_eq!(c.jeux[0].jaquette, None);
    assert_eq!(c.jeux[1].banniere, None);
    assert_eq!(c.jeux[2].icone_perso, None);
    assert_eq!(c.jeux[3].jaquette.as_deref(), Some("4_jaquette_1.png"));
}

#[test]
fn statut_et_notes_survivent_a_l_aller_retour() {
    let mut c = Config::default();
    c.jeux
        .push(Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None));
    c.jeux[0].statut = Statut::Termine;
    c.jeux[0].notes = "Fin secrète à faire".into();
    let relu = Config::depuis_json(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(relu.jeux, c.jeux);
}

#[test]
fn statuts_utilises_avec_leur_compte() {
    let mut c = Config::default();
    for (i, s) in [
        Statut::Termine,
        Statut::Aucun,
        Statut::Termine,
        Statut::AJouer,
    ]
    .into_iter()
    .enumerate()
    {
        let chemin = PathBuf::from(format!("C:/{i}.exe"));
        c.jeux
            .push(Jeu::nouveau(i as u64, "J".into(), chemin, None));
        c.jeux[i].statut = s;
    }
    assert_eq!(c.statuts(), vec![(Statut::AJouer, 1), (Statut::Termine, 2)]);
}

#[test]
fn recents_tries_et_limites() {
    let mut c = Config::default();
    for (i, t) in [Some(10), None, Some(30), Some(20)].into_iter().enumerate() {
        let chemin = PathBuf::from(format!("C:/{i}.exe"));
        c.jeux
            .push(Jeu::nouveau(i as u64, "J".into(), chemin, None));
        c.jeux[i].dernier_lancement = t;
    }
    assert_eq!(c.recents(2), vec![2, 3]);
    assert_eq!(c.recents(10), vec![2, 3, 0], "jamais lancé : exclu");
}

#[test]
fn tags_sans_doublon_et_renommage() {
    let mut c = Config::default();
    for nom in ["A", "B"] {
        let id = c.nouvel_id();
        c.jeux.push(Jeu::nouveau(
            id,
            nom.into(),
            PathBuf::from(format!("C:/{nom}.exe")),
            None,
        ));
    }
    assert!(c.jeux[0].ajouter_tag("Coop"));
    assert!(!c.jeux[0].ajouter_tag(" coop "));
    c.jeux[1].ajouter_tag("COOP");
    c.jeux[1].ajouter_tag("Rétro");
    assert_eq!(
        c.tags(),
        vec![("Coop".to_string(), 2), ("Rétro".to_string(), 1)]
    );
    c.renommer_tag("coop", "Multi");
    assert!(c.jeux.iter().all(|j| j.a_tag("multi")));
    c.supprimer_tag("Multi");
    assert_eq!(c.tags(), vec![("Rétro".to_string(), 1)]);
}

#[test]
fn fusion_ignore_les_doublons() {
    let mut a = Config::default();
    let id = a.nouvel_id();
    a.jeux.push(Jeu::nouveau(
        id,
        "A".into(),
        PathBuf::from("C:/a.exe"),
        None,
    ));
    let mut b = Config::default();
    b.jeux.push(Jeu::nouveau(
        1,
        "A bis".into(),
        PathBuf::from("c:\\A.EXE"),
        None,
    ));
    b.jeux
        .push(Jeu::nouveau(2, "B".into(), PathBuf::from("C:/b.exe"), None));
    assert_eq!(a.fusionner(b), 1);
    assert_eq!(a.jeux.len(), 2);
    assert_ne!(a.jeux[0].id, a.jeux[1].id);
}

#[test]
fn sessions_plafonnees_cumul_conserve() {
    let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
    for i in 0..(SESSIONS_MAX as u64 + 5) {
        j.ajouter_session(i, 10);
    }
    assert_eq!(j.sessions.len(), SESSIONS_MAX);
    assert_eq!(j.temps_jeu, 10 * (SESSIONS_MAX as u64 + 5));
    assert_eq!(j.sessions[0].debut, 5);
}

#[test]
fn les_options_de_lancement_ne_s_ecrivent_que_si_elles_servent() {
    let jeu = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/jeux/a.exe"), None);
    let json = serde_json::to_string(&jeu).unwrap();
    assert!(!json.contains("dossier_travail"), "{json}");
    assert!(!json.contains("administrateur"), "{json}");

    let choisi = Jeu {
        dossier_travail: Some(PathBuf::from("C:/jeux/donnees")),
        administrateur: true,
        ..jeu
    };
    let json = serde_json::to_string(&choisi).unwrap();
    let relu: Jeu = serde_json::from_str(&json).unwrap();
    assert_eq!(relu, choisi);
    // Un jeu d'avant ces options reste lisible.
    let ancien = r#"{"id":1,"nom":"A","exe":"C:/jeux/a.exe"}"#;
    let ancien: Jeu = serde_json::from_str(ancien).unwrap();
    assert!(ancien.dossier_travail.is_none() && !ancien.administrateur);
}

#[test]
fn un_jeu_ouvert_par_un_programme_garde_son_fichier_et_le_cite_au_lancement() {
    let mut jeu = Jeu::nouveau(1, "Zelda".into(), PathBuf::from("C:/emu/snes.exe"), None);
    assert!(!serde_json::to_string(&jeu).unwrap().contains("fichier"));
    assert_eq!(jeu.arguments_complets(), "", "rien à ajouter");

    jeu.fichier = Some(PathBuf::from("D:/roms/Zelda 3.sfc"));
    let json = serde_json::to_string(&jeu).unwrap();
    assert_eq!(serde_json::from_str::<Jeu>(&json).unwrap(), jeu);
    assert_eq!(jeu.arguments_complets(), "\"D:/roms/Zelda 3.sfc\"");

    jeu.arguments = "-f".into();
    assert_eq!(jeu.arguments_complets(), "-f \"D:/roms/Zelda 3.sfc\"");
}

#[test]
fn les_informations_d_un_jeu_ne_s_ecrivent_que_si_elles_sont_saisies() {
    let jeu = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/jeux/a.exe"), None);
    let json = serde_json::to_string(&jeu).unwrap();
    for champ in ["annee", "genre", "editeur", "description"] {
        assert!(!json.contains(champ), "{champ} : {json}");
    }
    let rempli = Jeu {
        annee: Some(1998),
        genre: "RPG".into(),
        editeur: "Square".into(),
        description: "Une longue aventure.".into(),
        ..jeu
    };
    let json = serde_json::to_string(&rempli).unwrap();
    assert_eq!(serde_json::from_str::<Jeu>(&json).unwrap(), rempli);
}

#[test]
fn le_tri_par_annee_se_lit_et_s_ecrit() {
    let c = Config {
        tri: Tri::Annee,
        ..Config::default()
    };
    let json = serde_json::to_string(&c).unwrap();
    assert_eq!(Config::depuis_json(&json).unwrap().tri, Tri::Annee);
}

#[test]
fn les_informations_se_resument_sur_une_ligne_sans_trou() {
    let mut jeu = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/jeux/a.exe"), None);
    assert_eq!(jeu.infos_en_ligne(), "");
    jeu.genre = "RPG".into();
    assert_eq!(jeu.infos_en_ligne(), "RPG");
    jeu.annee = Some(1998);
    jeu.editeur = "Square".into();
    assert_eq!(jeu.infos_en_ligne(), "RPG · Square · 1998");
}

#[test]
fn la_langue_n_est_ecrite_qu_une_fois_choisie() {
    let francais = serde_json::to_string(&Config::default()).unwrap();
    assert!(!francais.contains("langue"), "{francais}");
    let anglais = Config {
        langue: Langue::Anglais,
        ..Config::default()
    };
    let json = serde_json::to_string(&anglais).unwrap();
    assert_eq!(Config::depuis_json(&json).unwrap().langue, Langue::Anglais);
}
