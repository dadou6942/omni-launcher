use super::*;

#[test]
fn une_icone_demesuree_est_refusee_avant_tout_decodage() {
    let dir = std::env::temp_dir().join(format!("omni_test_icone_max_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dossiers = Dossiers::depuis_racine(dir.clone());
    let source = dir.join("grande.png");
    image_de_test(40, 40).save(&source).unwrap();
    let taille = std::fs::metadata(&source).unwrap().len();
    assert!(importer_icone_avec_plafond(&source, 1, &dossiers, taille).is_ok());
    let erreur = importer_icone_avec_plafond(&source, 1, &dossiers, taille - 1).unwrap_err();
    assert!(erreur.contains("trop volumineuse"), "{erreur}");
    assert_eq!(ICONE_MAX_OCTETS, 30 * 1024 * 1024);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn un_decodeur_qui_panique_ne_tue_pas_le_fil() {
    let chemin = Path::new("image_piegee.png");
    let r: Option<u32> = sans_panique(chemin, || panic!("décodeur en échec"));
    assert_eq!(r, None);
    assert_eq!(sans_panique(chemin, || Some(7)), Some(7));
}

/// Octets d'un PNG 1x1 dont l'en-tête annonce `largeur` x `hauteur`.
fn png_qui_annonce(largeur: u32, hauteur: u32) -> Vec<u8> {
    let mut octets = Vec::new();
    image::DynamicImage::ImageRgba8(image::RgbaImage::new(1, 1))
        .write_to(
            &mut std::io::Cursor::new(&mut octets),
            image::ImageFormat::Png,
        )
        .unwrap();
    // Signature (8) + longueur (4) + « IHDR » (4) : les données débutent à 16.
    octets[16..20].copy_from_slice(&largeur.to_be_bytes());
    octets[20..24].copy_from_slice(&hauteur.to_be_bytes());
    let crc = crc32(&octets[12..29]);
    octets[29..33].copy_from_slice(&crc.to_be_bytes());
    octets
}

fn crc32(donnees: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &o in donnees {
        crc ^= o as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn une_image_demesuree_est_refusee_avant_toute_reservation() {
    let dir = std::env::temp_dir().join(format!("omni_test_limites_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let enorme = dir.join("enorme.png");
    std::fs::write(&enorme, png_qui_annonce(60_000, 60_000)).unwrap();
    assert!(lire_image(&enorme).is_none());
    // Le même fichier, à une taille raisonnable, est reconnu comme un PNG valide
    // (l'en-tête seul ne suffit pas : les données manquent, mais la limite ne joue pas).
    let (l, h) = image::ImageReader::open(&enorme)
        .unwrap()
        .with_guessed_format()
        .unwrap()
        .into_dimensions()
        .unwrap();
    assert_eq!(
        (l, h),
        (60_000, 60_000),
        "la fabrication de l'en-tête est juste"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn image_de_test(largeur: u32, hauteur: u32) -> image::RgbaImage {
    image::RgbaImage::from_fn(largeur, hauteur, |x, y| {
        image::Rgba([
            (x * 7 % 256) as u8,
            (y * 5 % 256) as u8,
            ((x + y) % 256) as u8,
            255,
        ])
    })
}

/// Charge une jaquette et attend sa texture, en appelant `recevoir` comme
/// le ferait chaque image de l'interface.
fn attendre_visuel(c: &mut ChargeurIcones, ctx: &egui::Context, id: u64, fichier: &str) {
    let debut = std::time::Instant::now();
    loop {
        c.recevoir(ctx);
        if c.visuel(id, Genre::Jaquette, fichier).is_some() {
            return;
        }
        assert!(
            debut.elapsed() < std::time::Duration::from_secs(10),
            "chargement trop long"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn la_purge_du_cache_retire_les_entrees_anciennes_seulement() {
    let dir = std::env::temp_dir().join(format!("omni_test_purge_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ecrire = |nom: &str, age: Duration| {
        let chemin = dir.join(nom);
        std::fs::write(&chemin, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&chemin)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    };
    ecrire("vieille.png", Duration::from_secs(100 * 24 * 3600));
    ecrire("recente.png", Duration::from_secs(24 * 3600));
    assert_eq!(purger_cache(&dir, AGE_MAX_CACHE), 1);
    assert!(!dir.join("vieille.png").exists());
    assert!(dir.join("recente.png").exists());
    assert_eq!(purger_cache(&dir.join("absent"), AGE_MAX_CACHE), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_texture_prete_ne_construit_pas_sa_source() {
    let dir = std::env::temp_dir().join(format!("omni_test_p05_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dossiers = Dossiers::depuis_racine(dir.clone());
    let ctx = egui::Context::default();
    let mut c = ChargeurIcones::nouveau(&ctx, &dossiers);
    image_de_test(60, 90)
        .save(dossiers.jaquettes.join("prete.png"))
        .unwrap();
    attendre_visuel(&mut c, &ctx, 1, "prete.png");
    let cle = (1, Genre::Jaquette, Taille::Normale);
    let mut appels = 0;
    for _ in 0..3 {
        let t = c.obtenir(cle, |_| {
            appels += 1;
            Source::Perso(PathBuf::from("jamais.png"))
        });
        assert!(t.is_some());
    }
    assert_eq!(appels, 0, "la source n'est construite que pour une demande");
    // Une clé inconnue, elle, construit la source une fois.
    let inconnue = (2, Genre::Jaquette, Taille::Normale);
    assert!(
        c.obtenir(inconnue, |_| {
            appels += 1;
            Source::Perso(PathBuf::from("absente.png"))
        })
        .is_none()
    );
    assert_eq!(appels, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_image_en_echec_est_retentee_apres_le_delai() {
    let dir = std::env::temp_dir().join(format!("omni_test_retente_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dossiers = Dossiers::depuis_racine(dir.clone());
    let ctx = egui::Context::default();
    let mut c = ChargeurIcones::nouveau(&ctx, &dossiers);
    c.delai_nouvel_essai = std::time::Duration::from_millis(50);
    let fichier = dossiers.jaquettes.join("retardee.png");
    // Le fichier n'est pas encore là (lecteur absent) : le chargement échoue.
    assert!(c.visuel(1, Genre::Jaquette, "retardee.png").is_none());
    let debut = std::time::Instant::now();
    while !matches!(
        c.etats.get(&(1, Genre::Jaquette, Taille::Normale)),
        Some(Etat::Echec(_))
    ) {
        c.recevoir(&ctx);
        assert!(
            debut.elapsed() < std::time::Duration::from_secs(5),
            "pas d'échec constaté"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // Le fichier arrive ; avant le délai, on ne redemande rien.
    image_de_test(60, 90).save(&fichier).unwrap();
    assert!(c.visuel(1, Genre::Jaquette, "retardee.png").is_none());
    assert!(matches!(
        c.etats.get(&(1, Genre::Jaquette, Taille::Normale)),
        Some(Etat::Echec(_))
    ));
    // Après le délai, la demande repart et l'image apparaît.
    std::thread::sleep(std::time::Duration::from_millis(80));
    attendre_visuel(&mut c, &ctx, 1, "retardee.png");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn les_textures_normales_ne_depassent_pas_le_budget() {
    let dir = std::env::temp_dir().join(format!("omni_test_textures_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dossiers = Dossiers::depuis_racine(dir.clone());
    let ctx = egui::Context::default();
    let mut c = ChargeurIcones::nouveau(&ctx, &dossiers);
    // Une jaquette de 120 x 180 pèse 86 400 octets : le budget en tient 3.
    c.budget_octets = 3 * 120 * 180 * 4;
    for i in 0..12u64 {
        let nom = format!("j{i}.png");
        image_de_test(120, 180)
            .save(dossiers.jaquettes.join(&nom))
            .unwrap();
        attendre_visuel(&mut c, &ctx, i, &nom);
    }
    // Sans éviction, les 12 restaient en mémoire à vie.
    assert!(
        c.textures_normales() <= 4,
        "{} textures en mémoire",
        c.textures_normales()
    );
    assert!(c.octets_normales() <= 4 * 120 * 180 * 4);
    // La dernière demandée est bien là ; une ancienne revient depuis le disque.
    assert!(c.visuel(11, Genre::Jaquette, "j11.png").is_some());
    attendre_visuel(&mut c, &ctx, 0, "j0.png");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_texture_demandee_a_l_instant_n_est_jamais_evincee() {
    let dir = std::env::temp_dir().join(format!("omni_test_textures_vues_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dossiers = Dossiers::depuis_racine(dir.clone());
    let ctx = egui::Context::default();
    let mut c = ChargeurIcones::nouveau(&ctx, &dossiers);
    c.budget_octets = 0; // Tout est « en trop » : seule la protection compte.
    image_de_test(60, 90)
        .save(dossiers.jaquettes.join("a.png"))
        .unwrap();
    attendre_visuel(&mut c, &ctx, 1, "a.png");
    assert_eq!(
        c.textures_normales(),
        1,
        "une image affichée à l'écran reste"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn nb_fichiers(dossier: &Path) -> usize {
    std::fs::read_dir(dossier).unwrap().flatten().count()
}

#[test]
fn visuel_reduit_mis_en_cache_et_relu_a_l_identique() {
    let dir = std::env::temp_dir().join(format!("omni_test_visuel_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let source = dir.join("jaquette.png");
    image_de_test(320, 480).save(&source).unwrap();

    // Référence : le décodage direct, tel qu'il se faisait sans cache.
    let direct = decoder_image(&source, JAQUETTE_MAX).unwrap();
    let premier = charger_visuel(&source, JAQUETTE_MAX, &cache).unwrap();
    assert_eq!(premier.size, [300, 450]);
    assert!(
        premier == direct,
        "première lecture différente du décodage direct"
    );
    assert_eq!(nb_fichiers(&cache), 1);

    // Deuxième appel : même image, relue depuis le cache.
    let second = charger_visuel(&source, JAQUETTE_MAX, &cache).unwrap();
    assert!(second == direct, "relecture du cache différente");
    assert_eq!(nb_fichiers(&cache), 1);

    // Image déjà assez petite pour la taille demandée : lue directement.
    let grande = charger_visuel(&source, GRANDE_JAQUETTE_MAX, &cache).unwrap();
    assert_eq!(grande.size, [320, 480]);
    assert_eq!(nb_fichiers(&cache), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn visuel_absent_puis_remplace() {
    let dir = std::env::temp_dir().join(format!("omni_test_visuel2_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let source = dir.join("banniere.png");
    assert!(charger_visuel(&source, BANNIERE_MAX, &cache).is_none());

    image_de_test(1000, 320).save(&source).unwrap();
    let avant = cle_cache_variante(&source, "|960x310").unwrap();
    assert!(charger_visuel(&source, BANNIERE_MAX, &cache).is_some());
    // Fichier remplacé (taille différente) : la clé change, l'ancienne
    // entrée n'est plus relue.
    image_de_test(980, 330).save(&source).unwrap();
    assert_ne!(cle_cache_variante(&source, "|960x310").unwrap(), avant);
    let apres = charger_visuel(&source, BANNIERE_MAX, &cache).unwrap();
    assert!(apres == decoder_image(&source, BANNIERE_MAX).unwrap());
    // Les icônes gardent leurs noms de cache d'origine.
    assert_eq!(cle_cache(&source), cle_cache_variante(&source, ""));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `cargo test --release mesure_ -- --ignored --nocapture`
#[test]
#[ignore = "mesure de performance, pas une vérification"]
fn mesure_chargement_d_une_jaquette() {
    const TOURS: u32 = 20;
    let dir = std::env::temp_dir().join(format!("omni_test_visuel3_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let source = dir.join("jaquette.jpg");
    image::DynamicImage::ImageRgba8(image_de_test(600, 900))
        .to_rgb8()
        .save(&source)
        .unwrap();
    let chrono = std::time::Instant::now();
    for _ in 0..TOURS {
        std::hint::black_box(decoder_image(&source, JAQUETTE_MAX));
    }
    println!(
        "jaquette sans cache : {:?} par image",
        chrono.elapsed() / TOURS
    );
    charger_visuel(&source, JAQUETTE_MAX, &cache);
    let chrono = std::time::Instant::now();
    for _ in 0..TOURS {
        std::hint::black_box(charger_visuel(&source, JAQUETTE_MAX, &cache));
    }
    println!(
        "jaquette avec cache : {:?} par image",
        chrono.elapsed() / TOURS
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rognage_centre() {
    let mut img = image::RgbaImage::new(256, 256);
    for y in 100..156 {
        for x in 90..170 {
            img.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
        }
    }
    let r = rogner_transparence(img);
    assert_eq!(r.dimensions(), (80, 80));
}

#[test]
fn uv_coupe_les_cotes_d_une_image_trop_large() {
    let uv = uv_couvrir(egui::vec2(200.0, 100.0), egui::vec2(100.0, 100.0));
    assert_eq!((uv.left(), uv.right()), (0.25, 0.75));
    assert_eq!((uv.top(), uv.bottom()), (0.0, 1.0));
}

#[test]
fn uv_coupe_le_haut_d_une_image_trop_haute() {
    let uv = uv_couvrir(egui::vec2(100.0, 200.0), egui::vec2(100.0, 100.0));
    assert_eq!((uv.left(), uv.right()), (0.0, 1.0));
    assert_eq!((uv.top(), uv.bottom()), (0.25, 0.75));
}

#[test]
fn uv_entier_si_taille_nulle() {
    let uv = uv_couvrir(egui::vec2(0.0, 0.0), egui::vec2(100.0, 100.0));
    assert_eq!(uv.size(), egui::vec2(1.0, 1.0));
}

#[test]
fn fnv_stable() {
    assert_eq!(fnv1a(b"omni"), fnv1a(b"omni"));
    assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
}
