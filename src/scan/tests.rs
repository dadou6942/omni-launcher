use super::*;
use std::fs;

fn creer(base: &Path, rel: &str, octets: usize) {
    let p = base.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![0u8; octets]).unwrap();
}

#[test]
fn des_jeux_dont_le_nom_contient_crash_ou_report_ne_sont_plus_ecartes() {
    for jeu in [
        "Crash Bandicoot.exe",
        "CrashBandicoot.exe",
        "Crashlands.exe",
        "Crashday.exe",
        "Crash Team Racing.exe",
        "ReportSimulator.exe",
        // « unins » à cheval sur deux mots, « elevate » ou « reporter » dans un titre.
        "RunInShadows.exe",
        "RUNINSHADOWS.exe",
        "Elevated Dread.exe",
        "The Reporters.exe",
        "Cleanup Crew.exe",
        "Physxology.exe",
    ] {
        assert!(!est_exe_parasite(Path::new(jeu)), "{jeu} écarté à tort");
    }
}

#[test]
fn les_vrais_utilitaires_restent_ecartes() {
    for outil in [
        "CrashHandler64.exe",
        "crashpad_handler.exe",
        "CrashReporter.exe",
        "crash_report_client.exe",
        "Setup.exe",
        "game_setup.exe",
        "GameSetup.exe",
        "Installer.exe",
        "install.exe",
        "Helper.exe",
        "bugreport.exe",
        "dxsetup.exe",
        "Uninstall.exe",
        "uninst.exe",
        "unins001.exe",
        "MonJeu_Uninstaller.exe",
        "elevate.exe",
        "Cleanup.exe",
        "Touchup.exe",
        "PhysX_9.19_SystemSoftware.exe",
        "dotNetFx40_Full_x86_x64.exe",
        "NDP472-KB4054530-x86-x64.exe",
        "notification_helper.exe",
        "GameUpdater.exe",
        "7za.exe",
    ] {
        assert!(est_exe_parasite(Path::new(outil)), "{outil} non écarté");
    }
}

#[test]
fn filtres() {
    assert!(est_exe_parasite(Path::new("unins000.exe")));
    assert!(est_exe_parasite(Path::new("UnityCrashHandler64.exe")));
    assert!(est_exe_parasite(Path::new("VC_redist.x64.exe")));
    assert!(!est_exe_parasite(Path::new("HollowKnight.exe")));
    assert!(est_dossier_parasite("_CommonRedist"));
    assert!(!est_dossier_parasite("Binaries"));
}

#[test]
fn noms() {
    assert_eq!(embellir_nom("Hollow_Knight"), "Hollow Knight");
    assert_eq!(embellir_nom("HollowKnight"), "Hollow Knight");
    assert_eq!(embellir_nom("Stray-Win64-Shipping"), "Stray");
    assert_eq!(embellir_nom("Celeste"), "Celeste");
}

#[test]
fn scan_complet() {
    let base = std::env::temp_dir().join(format!("omni_test_scan_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    // Jeu Unity
    creer(&base, "Hollow Knight/hollow_knight.exe", 1000);
    creer(&base, "Hollow Knight/UnityCrashHandler64.exe", 1000);
    creer(&base, "Hollow Knight/unins000.exe", 1000);
    // Jeu Unreal : lanceur racine + exe Shipping profond
    creer(&base, "Stray/Stray.exe", 500);
    creer(
        &base,
        "Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe",
        5000,
    );
    creer(
        &base,
        "Stray/Engine/Binaries/Win64/CrashReportClient.exe",
        100,
    );
    // Redistribuables à ignorer
    creer(&base, "Celeste/Celeste.exe", 1000);
    creer(&base, "Celeste/_CommonRedist/DirectX/DXSETUP.exe", 100);
    // Exe isolé et dossier sans exe
    creer(&base, "Tetris.exe", 100);
    creer(&base, "Vide/lisezmoi.txt", 10);
    // Déjà présent dans la bibliothèque
    creer(&base, "Deja/Deja.exe", 100);

    let deja = base.join("Deja/Deja.exe");
    let annule = AtomicBool::new(false);
    let r = scanner(&base, |p| p == deja, |_, _, _| {}, &annule);

    let coches: Vec<_> = r
        .iter()
        .filter(|c| c.coche)
        .map(|c| c.nom.as_str())
        .collect();
    assert!(coches.contains(&"Hollow Knight"), "{coches:?}");
    assert!(coches.contains(&"Stray"));
    assert!(coches.contains(&"Celeste"));
    assert!(coches.contains(&"Tetris"));
    assert_eq!(coches.len(), 4, "{coches:?}");
    let doublons: Vec<_> = r.iter().filter(|c| c.doublon).collect();
    assert_eq!(doublons.len(), 1, "le doublon reste signalé");
    assert!(!doublons[0].coche, "un doublon n'est jamais pré-coché");

    // L'exe principal de Stray est celui à la racine.
    let stray = r.iter().find(|c| c.nom == "Stray").unwrap();
    assert!(stray.exe.ends_with("Stray/Stray.exe"));
    assert_eq!(stray.cible_suppression, base.join("Stray"));
    // L'exe Shipping est proposé mais non coché.
    assert!(
        r.iter()
            .any(|c| !c.coche && c.exe.ends_with("Stray-Win64-Shipping.exe"))
    );
    // Aucun utilitaire parmi les jeux : ils sont signalés à part, en fin de liste.
    let (ignores, jeux): (Vec<_>, Vec<_>) = r.iter().partition(|c| c.ignore);
    assert!(jeux.iter().all(|c| !est_exe_parasite(&c.exe)));
    let noms: Vec<_> = ignores.iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(noms, ["unins000", "Unity Crash Handler64"]);
    assert!(ignores.iter().all(|c| !c.coche && !c.doublon));
    // Importé malgré tout, un fichier ignoré n'emporte que lui-même à la corbeille.
    assert_eq!(ignores[0].cible_suppression, ignores[0].exe);
    assert!(r[jeux.len()..].iter().all(|c| c.ignore));
    // L'exe isolé ne doit jamais cibler le dossier scanné pour la suppression.
    let tetris = r.iter().find(|c| c.nom == "Tetris").unwrap();
    assert_eq!(tetris.cible_suppression, base.join("Tetris.exe"));

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn dossier_collection_separe_chaque_jeu() {
    let base = std::env::temp_dir().join(format!("omni_test_coll_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    creer(
        &base,
        "cFindergames/5288/Moon Sweepers/Moon Sweepers/MoonSweepers.exe",
        1000,
    );
    creer(&base, "cFindergames/5288/Moon Sweepers/cfinder_log.log", 10);
    creer(
        &base,
        "cFindergames/5132/Well Dweller/Well Dweller/WellDweller.exe",
        1000,
    );
    creer(
        &base,
        "cFindergames/5329/Underkeep/Underkeep/underkeep.exe",
        1000,
    );
    creer(
        &base,
        "cFindergames/5329/Underkeep/Underkeep/BsSndRpt64.exe",
        100,
    );
    // Jeu sans exe à la racine, réparti entre dossiers techniques : un seul jeu.
    creer(&base, "Crusader Kings III/binaries/ck3.exe", 1000);
    creer(&base, "Crusader Kings III/launcher/dowser.exe", 100);

    let annule = AtomicBool::new(false);
    let r = scanner(&base, |_| false, |_, _, _| {}, &annule);

    let jeu = |nom: &str| {
        r.iter()
            .find(|c| c.nom == nom)
            .unwrap_or_else(|| panic!("{nom} absent : {r:?}"))
    };
    let coll = base.join("cFindergames");
    assert_eq!(jeu("Moon Sweepers").cible_suppression, coll.join("5288"));
    assert_eq!(jeu("Well Dweller").cible_suppression, coll.join("5132"));
    let underkeep = jeu("Underkeep");
    assert_eq!(underkeep.cible_suppression, coll.join("5329"));
    assert!(underkeep.exe.ends_with("underkeep.exe"));
    assert!(underkeep.coche);
    let ck3 = jeu("Crusader Kings III");
    assert_eq!(ck3.cible_suppression, base.join("Crusader Kings III"));
    assert!(r.iter().all(|c| c.cible_suppression != coll), "{r:?}");

    assert_eq!(
        dossier_du_jeu(
            &coll,
            &coll.join("5132/Well Dweller/Well Dweller/WellDweller.exe")
        ),
        Some(coll.join("5132"))
    );
    assert_eq!(
        dossier_du_jeu(
            &base.join("Crusader Kings III"),
            &base.join("Crusader Kings III/binaries/ck3.exe")
        ),
        Some(base.join("Crusader Kings III"))
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn l_annulation_interrompt_le_parcours_d_un_dossier() {
    let base = std::env::temp_dir().join(format!("omni_test_annule_dans_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    for i in 0..20 {
        creer(&base, &format!("Gros/dossier{i}/jeu{i}.exe"), 100);
    }
    let libre = AtomicBool::new(false);
    assert_eq!(lister_exes(&base.join("Gros"), &libre).utiles.len(), 20);
    // Déjà annulé : rien n'est parcouru.
    let annule = AtomicBool::new(true);
    assert!(lister_exes(&base.join("Gros"), &annule).utiles.is_empty());
    // Levé pendant l'exploration du dossier : le scan rend la main sans
    // proposer un jeu à moitié exploré.
    let annule = AtomicBool::new(false);
    let r = scanner(
        &base,
        |_| false,
        |_, _, nom| {
            if nom == "Gros" {
                annule.store(true, Ordering::Relaxed);
            }
        },
        &annule,
    );
    assert!(r.is_empty(), "{r:?}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn scan_annule_ou_dossier_absent_ne_renvoie_rien() {
    let base = std::env::temp_dir().join(format!("omni_test_annule_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    assert!(scanner(&base, |_| false, |_, _, _| {}, &AtomicBool::new(false)).is_empty());
    creer(&base, "Jeu/Jeu.exe", 100);
    let r = scanner(&base, |_| false, |_, _, _| {}, &AtomicBool::new(true));
    assert!(r.is_empty(), "{r:?}");
    let _ = fs::remove_dir_all(&base);
}

/// Résultat complet d'un scan, dans l'ordre présenté à l'utilisateur.
#[test]
fn resultat_du_scan_fige() {
    let base = std::env::temp_dir().join(format!("omni_test_fige_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    creer(&base, "zeta_jeu/Zeta.exe", 300);
    creer(&base, "Hollow Knight/hollow_knight.exe", 1000);
    creer(&base, "Hollow Knight/unins000.exe", 1000);
    creer(&base, "Stray/Stray.exe", 500);
    creer(
        &base,
        "Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe",
        5000,
    );
    creer(&base, "Multi/Launcher.exe", 100);
    creer(&base, "Multi/Game.exe", 9000);
    creer(&base, "Multi/Editor.exe", 200);
    creer(&base, "Tetris.exe", 100);
    creer(&base, "Deja/Deja.exe", 100);
    let deja = base.join("Deja/Deja.exe");
    let relatif = |p: &Path| {
        p.strip_prefix(&base)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    };
    let mut etapes = Vec::new();
    let r = scanner(
        &base,
        |p| p == deja,
        |fait, total, nom| etapes.push(format!("{fait}/{total} {nom}")),
        &AtomicBool::new(false),
    );
    let lignes: Vec<String> = r
        .iter()
        .map(|c| {
            format!(
                "{} | {} | {} | {} | coche={} doublon={}{}",
                c.nom,
                relatif(&c.exe),
                relatif(&c.cible_suppression),
                c.groupe,
                c.coche,
                c.doublon,
                if c.ignore { " ignore" } else { "" }
            )
        })
        .collect();
    assert_eq!(lignes, ATTENDU_SCAN);
    assert_eq!(etapes, ATTENDU_ETAPES);
    let _ = fs::remove_dir_all(&base);
}

const ATTENDU_SCAN: [&str; 10] = [
    "Deja | Deja/Deja.exe | Deja | Deja | coche=false doublon=true",
    "Hollow Knight | Hollow Knight/hollow_knight.exe | Hollow Knight | Hollow Knight | coche=true doublon=false",
    "Multi | Multi/Game.exe | Multi | Multi | coche=true doublon=false",
    "Multi – Launcher | Multi/Launcher.exe | Multi | Multi | coche=false doublon=false",
    "Multi – Editor | Multi/Editor.exe | Multi | Multi | coche=false doublon=false",
    "Stray | Stray/Stray.exe | Stray | Stray | coche=true doublon=false",
    "Stray – Stray | Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe | Stray | Stray | coche=false doublon=false",
    "Tetris | Tetris.exe | Tetris.exe | (fichiers isolés) | coche=true doublon=false",
    "zeta jeu | zeta_jeu/Zeta.exe | zeta_jeu | zeta jeu | coche=true doublon=false",
    "unins000 | Hollow Knight/unins000.exe | Hollow Knight/unins000.exe | Fichiers ignorés | coche=false doublon=false ignore",
];
const ATTENDU_ETAPES: [&str; 7] = [
    "0/6 Deja",
    "1/6 Hollow Knight",
    "2/6 Multi",
    "3/6 Stray",
    "4/6 Tetris.exe",
    "5/6 zeta_jeu",
    "6/6 ",
];

#[test]
fn noms_embellis() {
    assert_eq!(embellir_nom("DOOMEternal"), "DOOMEternal");
    assert_eq!(embellir_nom("game-win64-shipping"), "game");
    assert_eq!(embellir_nom("My.Game.v1.2"), "My Game v1 2");
    assert_eq!(embellir_nom("  espace  "), "espace");
    assert_eq!(embellir_nom("Jeu2Final"), "Jeu2Final");
    assert_eq!(embellir_nom("x"), "x");
}

#[test]
fn bibliotheque_steam() {
    let base = std::env::temp_dir().join(format!("omni_test_steam_{}", std::process::id()));
    fs::create_dir_all(base.join("steamapps/common")).unwrap();
    assert_eq!(resoudre_racine(&base), base.join("steamapps/common"));
    assert_eq!(
        resoudre_racine(&base.join("steamapps")),
        base.join("steamapps/common")
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn un_jeu_deja_la_par_un_autre_executable_n_est_pas_recoche() {
    let d = std::env::temp_dir().join(format!("omni_scan_autre_exe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Hades")).unwrap();
    for exe in ["Hades.exe", "HadesVK.exe"] {
        std::fs::write(d.join("Hades").join(exe), "x").unwrap();
    }
    let choisi = d.join("Hades").join("HadesVK.exe");
    let trouves = scanner(&d, |p| p == choisi, |_, _, _| {}, &AtomicBool::new(false));
    assert_eq!(trouves.len(), 2);
    assert!(trouves.iter().all(|c| !c.coche), "{trouves:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn plusieurs_dossiers_se_scannent_ensemble() {
    let d = std::env::temp_dir().join(format!("omni_scan_plusieurs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for (disque, jeu) in [("ssd", "Hades"), ("hdd", "Portal")] {
        std::fs::create_dir_all(d.join(disque).join(jeu)).unwrap();
        let exe = d.join(disque).join(jeu).join(format!("{jeu}.exe"));
        std::fs::write(exe, "x").unwrap();
    }
    // Le premier dossier est donné deux fois, le troisième est débranché.
    let racines = [
        d.join("ssd"),
        d.join("absent"),
        d.join("hdd"),
        d.join("ssd"),
    ];
    let mut avancees = Vec::new();
    let bilan = scanner_tous(
        &racines,
        |_| false,
        |fait, total, _| avancees.push(fait as f32 / total as f32),
        &AtomicBool::new(false),
    );
    let noms: Vec<&str> = bilan.candidats.iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(noms, ["Hades", "Portal"]);
    assert_eq!(bilan.absents, [d.join("absent")]);
    assert!(
        avancees.is_sorted(),
        "la barre ne recule jamais : {avancees:?}"
    );
    assert_eq!(avancees.last(), Some(&1.0));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn un_exe_a_cote_de_sous_jeux_ne_donne_pas_le_dossier_entier() {
    let base = std::env::temp_dir().join(format!("omni_isole_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    creer(&base, "Collection/Lancer.exe", 2000);
    creer(&base, "Collection/Jeu A/a.exe", 2000);
    creer(&base, "Collection/Jeu B/b.exe", 2000);
    let annule = AtomicBool::new(false);
    let r = scanner(&base, |_| false, |_, _, _| {}, &annule);
    let coll = base.join("Collection");
    let cible = |fichier: &str| {
        r.iter()
            .find(|c| c.exe.ends_with(fichier))
            .unwrap_or_else(|| panic!("{fichier} absent : {r:?}"))
            .cible_suppression
            .clone()
    };
    assert_eq!(cible("Lancer.exe"), coll.join("Lancer.exe"));
    assert_eq!(cible("a.exe"), coll.join("Jeu A"));
    assert_eq!(cible("b.exe"), coll.join("Jeu B"));
    assert!(r.iter().all(|c| c.cible_suppression != coll), "{r:?}");
    assert!(
        r.iter().all(|c| c.coche),
        "chacun est un jeu à part : {r:?}"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn un_dossier_de_plusieurs_jeux_est_reconnu_a_la_suppression() {
    let base = std::env::temp_dir().join(format!("omni_plusieurs_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    creer(&base, "Collection/Lancer.exe", 2000);
    creer(&base, "Collection/Jeu A/a.exe", 2000);
    creer(&base, "Collection/Jeu B/b.exe", 2000);
    creer(&base, "Seul/seul.exe", 2000);
    creer(&base, "Seul/bin/x64/seul.exe", 2000);
    creer(&base, "Seul/launcher/l.exe", 2000);
    creer(&base, "Pack/Jeu C/c.exe", 2000);
    creer(&base, "Pack/Jeu D/d.exe", 2000);
    assert!(contient_plusieurs_jeux(&base.join("Collection")));
    assert!(contient_plusieurs_jeux(&base.join("Pack")));
    assert!(!contient_plusieurs_jeux(&base.join("Seul")));
    assert!(!contient_plusieurs_jeux(&base.join("absent")));
    let _ = fs::remove_dir_all(&base);
}
