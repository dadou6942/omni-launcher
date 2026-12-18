#[test]
fn le_bilan_du_lot_nomme_les_images_a_verifier() {
    assert_eq!(super::bilan_du_lot(2, &[]), "Images trouvées pour 2 jeux.");
    let douteux: Vec<String> = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
    let texte = super::bilan_du_lot(5, &douteux);
    assert!(texte.contains("À vérifier"), "{texte}");
    assert!(texte.ends_with("A, B, C, D…"), "{texte}");
    let un = super::bilan_du_lot(1, &["Seul".to_string()]);
    assert!(un.ends_with("Seul."), "{un}");
}

use super::super::essais::{app_de_test, config_de_reference};
use super::*;

fn lot_avec(messages: Vec<MsgLot>) -> LotVisuels {
    let (tx, reception) = channel();
    for m in messages {
        tx.send(m).unwrap();
    }
    // Émetteur gardé ouvert : un canal fermé vaudrait « lot terminé ».
    std::mem::forget(tx);
    LotVisuels {
        reception,
        annule: Arc::new(AtomicBool::new(false)),
        fait: 0,
        total: 20,
        nom: String::new(),
        trouves: 0,
        douteux: Vec::new(),
    }
}

fn images(nom: &str) -> MsgLot {
    MsgLot::Images {
        id: 1,
        images: Telecharges {
            jaquette: Some(nom.into()),
            banniere: None,
        },
        douteux: false,
    }
}

#[test]
fn un_resultat_douteux_est_signale_dans_le_bilan() {
    let mut app = app_de_test("lot_douteux", config_de_reference());
    let nom = app.bib.jeu(1).unwrap().nom.clone();
    app.lot_visuels = Some(lot_avec(vec![
        MsgLot::Images {
            id: 1,
            images: Telecharges {
                jaquette: Some("j.png".into()),
                banniere: None,
            },
            douteux: true,
        },
        MsgLot::Fini { erreur: None },
    ]));
    app.suivre_lot();
    let texte = app.notification.as_ref().unwrap().texte.clone();
    assert!(
        texte.contains("À vérifier") && texte.contains(&nom),
        "{texte}"
    );
}

#[test]
fn une_seule_erreur_n_interrompt_pas_le_lot() {
    assert_eq!(erreur_d_arret(1, Some("réseau".into())), None);
    assert_eq!(erreur_d_arret(0, None), None);
    assert_eq!(
        erreur_d_arret(ERREURS_MAX, Some("réseau".into())),
        Some("réseau".into())
    );
}

#[test]
fn importer_une_image_ne_decode_pas_sur_le_fil_d_interface() {
    let mut app = app_de_test("import_image", config_de_reference());
    let fichier = app.bib.dossiers.jaquettes.join("source.png");
    let mut octets = Vec::new();
    image::RgbaImage::new(2, 2)
        .write_to(
            &mut std::io::Cursor::new(&mut octets),
            image::ImageFormat::Png,
        )
        .unwrap();
    std::fs::write(&fichier, octets).unwrap();

    app.importer_visuel(1, Genre::Jaquette, &fichier);
    assert_eq!(app.imports_visuels.len(), 1, "le décodage part dans un fil");
    // Le résultat arrive plus tard et s'applique au jeu.
    for _ in 0..200 {
        app.suivre_imports_visuels();
        if app.imports_visuels.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.imports_visuels.is_empty());
    assert!(app.bib.jeu(1).unwrap().jaquette.is_some());
}

#[test]
fn une_image_illisible_est_signalee_sans_bloquer() {
    let mut app = app_de_test("import_image_mauvaise", config_de_reference());
    let fichier = app.bib.dossiers.jaquettes.join("faux.png");
    std::fs::write(&fichier, b"pas une image").unwrap();
    app.importer_visuel(1, Genre::Jaquette, &fichier);
    for _ in 0..200 {
        app.suivre_imports_visuels();
        if app.imports_visuels.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let message = app.notification.as_ref().expect("message").texte.clone();
    assert!(message.contains("Format d'image non supporté"), "{message}");
}

#[test]
fn la_recuperation_des_images_ne_bloque_pas_l_interface_et_s_annule() {
    let mut app = app_de_test("lot_discret", config_de_reference());
    app.lot_visuels = Some(lot_avec(Vec::new()));
    assert!(app.interface_libre(), "le lot tourne en tâche de fond");

    let ctx = egui::Context::default();
    app.executer(Action::AnnulerRecuperation, &ctx);
    let lot = app.lot_visuels.as_ref().unwrap();
    assert!(lot.annule.load(Ordering::Relaxed));
}

#[test]
fn le_lot_enregistre_tous_les_dix_jeux() {
    let mut app = app_de_test("lot_enregistre", config_de_reference());
    let messages = (0..ENREGISTRER_TOUS_LES)
        .map(|i| images(&format!("1_jaq_{i}.png")))
        .collect();
    app.lot_visuels = Some(lot_avec(messages));
    app.suivre_lot();
    let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
    assert!(
        ecrit.contains("1_jaq_9.png"),
        "le lot n'a pas été enregistré"
    );
}

#[test]
fn fermer_l_application_pendant_un_lot_enregistre() {
    let mut app = app_de_test("lot_sortie", config_de_reference());
    app.lot_visuels = Some(lot_avec(vec![images("1_jaq_a.png")]));
    app.suivre_lot();
    assert!(
        !std::fs::read_to_string(&app.bib.dossiers.config)
            .unwrap_or_default()
            .contains("1_jaq_a.png")
    );
    eframe::App::on_exit(&mut app, None);
    let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
    assert!(ecrit.contains("1_jaq_a.png"));
}

/// La question posée quand on choisit un résultat de recherche.
fn question(app: &App) -> Option<(Vec<Genre>, Vec<Genre>)> {
    match &app.dialogue {
        Some(Dialogue::RemplacerImages {
            definies,
            manquantes,
            ..
        }) => Some((definies.clone(), manquantes.clone())),
        _ => None,
    }
}

#[test]
fn telecharger_demande_avant_de_remplacer_une_image() {
    let ctx = egui::Context::default();
    let mut app = app_de_test("images_remplacer", config_de_reference());
    let jeu = app.bib.config.jeu_mut(1).unwrap();
    (jeu.jaquette, jeu.banniere) = (Some("a.png".into()), None);
    app.ouvrir_visuels(1);
    app.demander_telechargement(42, &ctx);
    assert_eq!(
        question(&app),
        Some((vec![Genre::Jaquette], vec![Genre::Banniere]))
    );
    let edition = app.edition_visuels.as_ref().expect("fenêtre gardée");
    assert!(!edition.occupe(), "rien n'est téléchargé avant la réponse");
}

#[test]
fn telecharger_sans_image_existante_ne_demande_rien() {
    let mut app = app_de_test("images_vides", config_de_reference());
    let jeu = app.bib.config.jeu_mut(1).unwrap();
    (jeu.jaquette, jeu.banniere) = (None, None);
    app.ouvrir_visuels(1);
    assert_eq!(app.images_definies(1), []);
}
