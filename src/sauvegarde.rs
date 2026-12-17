//! Sauvegardes de la configuration : une copie automatique par jour (les
//! dernières sont conservées), copies de sécurité avant une restauration ou
//! un import, et export/import manuels.

use crate::config::{Config, Dossiers};
use crate::journal;
use chrono::{Local, NaiveDate, NaiveDateTime, TimeZone};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Copies automatiques du jour conservées.
pub const SAUVEGARDES_MAX: usize = 10;
/// Copies de sécurité (avant un import ou une restauration) conservées : un
/// plafond à part, pour que dix imports n'effacent pas les copies du jour.
pub const MANUELLES_MAX: usize = 10;

/// Origine d'une copie, lue dans son nom : seules celles que l'application a
/// produites sont élaguées, un fichier déposé à la main n'est jamais supprimé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Genre {
    /// `config_AAAA-MM-JJ.json`
    Quotidienne,
    /// `config_AAAA-MM-JJ_HHMMSS_etiquette.json`
    Manuelle,
}

/// Fichier `config_*.json` du dossier des sauvegardes.
struct Fichier {
    chemin: PathBuf,
    /// Date de la copie (voir `date_de_copie`), horodatage Unix.
    date: u64,
    /// `None` pour un nom que l'application n'a pas produit.
    genre: Option<Genre>,
}

#[derive(Debug, Clone)]
pub struct InfoSauvegarde {
    pub chemin: PathBuf,
    /// Date de création, horodatage Unix.
    pub date: u64,
    /// Nombre de jeux, ou `None` si le fichier est illisible.
    pub nb_jeux: Option<usize>,
}

/// Copie la configuration du jour si elle n'existe pas encore.
/// Renvoie `true` si une copie a été créée.
pub fn sauvegarde_du_jour(d: &Dossiers) -> std::io::Result<bool> {
    if !d.config.is_file() {
        return Ok(false);
    }
    let cible = d
        .sauvegardes
        .join(format!("config_{}.json", Local::now().format("%Y-%m-%d")));
    if cible.exists() {
        return Ok(false);
    }
    copier_a_la_date_du_jour(&d.config, &cible)?;
    elaguer(&d.sauvegardes, Genre::Quotidienne, SAUVEGARDES_MAX);
    Ok(true)
}

/// Copie de sécurité immédiate, par exemple avant une restauration.
pub fn sauvegarde_immediate(d: &Dossiers, etiquette: &str) -> std::io::Result<()> {
    if !d.config.is_file() {
        return Ok(());
    }
    let nom = format!(
        "config_{}_{etiquette}.json",
        Local::now().format("%Y-%m-%d_%H%M%S")
    );
    copier_a_la_date_du_jour(&d.config, &d.sauvegardes.join(nom))?;
    elaguer(&d.sauvegardes, Genre::Manuelle, MANUELLES_MAX);
    Ok(())
}

/// Copie un fichier et date la copie de maintenant : sous Windows, `fs::copy`
/// garde la date de modification de la source, et la copie semblerait alors
/// aussi ancienne que le dernier enregistrement de `config.json`.
fn copier_a_la_date_du_jour(source: &Path, cible: &Path) -> std::io::Result<()> {
    // Copie dans un fichier temporaire puis renommage : une coupure en cours de
    // copie ne laisse pas un fichier tronqué, que « une copie par jour » prendrait
    // ensuite pour la copie du jour.
    let tmp = crate::config::chemin_temporaire(cible);
    fs::copy(source, &tmp)?;
    fs::File::options()
        .write(true)
        .open(&tmp)?
        .set_modified(std::time::SystemTime::now())?;
    fs::rename(&tmp, cible)
}

/// Sauvegardes existantes, les plus récentes d'abord.
pub fn lister(dossier: &Path) -> Vec<InfoSauvegarde> {
    let mut liste: Vec<InfoSauvegarde> = fichiers(dossier)
        .into_iter()
        .map(|f| {
            let nb_jeux = fs::read_to_string(&f.chemin)
                .ok()
                .and_then(|t| Config::depuis_json(&t).ok())
                .map(|c| c.jeux.len());
            InfoSauvegarde {
                chemin: f.chemin,
                date: f.date,
                nb_jeux,
            }
        })
        .collect();
    liste.sort_by_key(|s| std::cmp::Reverse(s.date));
    liste
}

/// Taille maximale d'un fichier de configuration importé : une vraie
/// bibliothèque en fait quelques centaines de Ko.
pub const IMPORT_MAX_OCTETS: u64 = 64 * 1024 * 1024;

pub fn lire(chemin: &Path) -> Result<Config, String> {
    lire_avec_plafond(chemin, IMPORT_MAX_OCTETS)
}

fn lire_avec_plafond(chemin: &Path, plafond: u64) -> Result<Config, String> {
    use std::io::Read;
    let erreur = |e: std::io::Error| format!("Lecture impossible : {e}");
    let mut texte = String::new();
    // Lecture bornée : un fichier qui grossit pendant la lecture est coupé aussi.
    fs::File::open(chemin)
        .map_err(erreur)?
        .take(plafond.saturating_add(1))
        .read_to_string(&mut texte)
        .map_err(erreur)?;
    if texte.len() as u64 > plafond {
        return Err(format!(
            "Ce fichier est trop volumineux ({} Mo au plus).",
            plafond / (1024 * 1024)
        ));
    }
    Config::depuis_json(&texte)
        .map_err(|e| format!("Ce fichier n'est pas une bibliothèque Omni Launcher valide : {e}"))
}

pub fn exporter(config: &Config, chemin: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    crate::config::ecrire_atomiquement(chemin, json.as_bytes()).map_err(|e| e.to_string())
}

/// Texte lisible pour une date de sauvegarde, en heure locale.
pub fn libelle_date(ts: u64) -> String {
    match Local.timestamp_opt(ts as i64, 0).single() {
        Some(d) => d.format("%d/%m/%Y à %H:%M").to_string(),
        None => "date inconnue".into(),
    }
}

fn fichiers(dossier: &Path) -> Vec<Fichier> {
    let Ok(entrees) = fs::read_dir(dossier) else {
        return Vec::new();
    };
    entrees
        .flatten()
        .filter(|e| {
            let nom = e.file_name().to_string_lossy().to_lowercase();
            nom.starts_with("config_") && nom.ends_with(".json")
        })
        .map(|e| {
            let modifie = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let nom = e.file_name().to_string_lossy().into_owned();
            let analyse = analyser_nom(&nom);
            Fichier {
                chemin: e.path(),
                date: analyse.map_or(modifie, |(_, nominale)| date_de_copie(nominale, modifie)),
                genre: analyse.map(|(genre, _)| genre),
            }
        })
        .collect()
}

/// Genre d'une copie et date que son nom lui donne (minuit pour une copie du
/// jour), ou `None` si l'application n'a pas produit ce nom.
fn analyser_nom(nom: &str) -> Option<(Genre, u64)> {
    let corps = nom.strip_prefix("config_")?.strip_suffix(".json")?;
    let local = |d: NaiveDateTime| {
        Local
            .from_local_datetime(&d)
            .earliest()
            .map(|t| t.timestamp().max(0) as u64)
    };
    if let Ok(jour) = NaiveDate::parse_from_str(corps, "%Y-%m-%d") {
        return Some((Genre::Quotidienne, local(jour.and_hms_opt(0, 0, 0)?)?));
    }
    let (horodatage, etiquette) = corps.split_at_checked(17)?;
    if !etiquette.starts_with('_') || etiquette.len() < 2 {
        return None;
    }
    let date = NaiveDateTime::parse_from_str(horodatage, "%Y-%m-%d_%H%M%S").ok()?;
    Some((Genre::Manuelle, local(date)?))
}

/// Date retenue pour classer et afficher une copie. Le nom fait foi ; pour une
/// copie du jour, qui n'a pas d'heure, on garde l'heure du fichier si elle tombe
/// le même jour (copies faites par l'application), sinon minuit.
fn date_de_copie(nominale: u64, modifie: u64) -> u64 {
    const JOUR: u64 = 86_400;
    if modifie >= nominale && modifie < nominale + JOUR {
        modifie
    } else {
        nominale
    }
}

/// Ne garde que les `max` copies les plus récentes d'un genre : les autres
/// fichiers du dossier ne sont jamais supprimés.
fn elaguer(dossier: &Path, genre: Genre, max: usize) {
    let mut liste: Vec<Fichier> = fichiers(dossier)
        .into_iter()
        .filter(|f| f.genre == Some(genre))
        .collect();
    liste.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.chemin.cmp(&a.chemin)));
    for f in liste.into_iter().skip(max) {
        let _ = journal::noter(
            "Suppression d'une ancienne sauvegarde",
            fs::remove_file(f.chemin),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Jeu;

    /// Mesure à lancer à la main : `cargo test --release mesure_ -- --ignored --nocapture`.
    #[test]
    #[ignore = "mesure de performance, pas une vérification"]
    fn mesure_lister_10_sauvegardes_de_1000_jeux() {
        let dir = std::env::temp_dir().join(format!("omni_mesure_sauv_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        fs::create_dir_all(&d.sauvegardes).unwrap();
        let mut c = Config::default();
        for i in 0..1000u64 {
            let mut j = Jeu::nouveau(i + 1, format!("Jeu {i}"), PathBuf::from("C:/a.exe"), None);
            for k in 0..200 {
                j.ajouter_session(k * 1000, 600);
            }
            c.jeux.push(j);
        }
        for i in 0..MANUELLES_MAX {
            let nom = format!("config_2026-01-{:02}_{:02}0000_essai.json", i + 1, i);
            fs::write(
                d.sauvegardes.join(nom),
                serde_json::to_string_pretty(&c).unwrap(),
            )
            .unwrap();
        }
        let chrono = std::time::Instant::now();
        let liste = lister(&d.sauvegardes);
        println!(
            "lister {} sauvegardes de 1000 jeux : {:?}",
            liste.len(),
            chrono.elapsed()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_import_demesure_est_refuse_sans_etre_lu_en_entier() {
        let dir = std::env::temp_dir().join(format!("omni_test_plafond_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fichier = dir.join("grand.json");
        let json = serde_json::to_string(&Config::default()).unwrap();
        fs::write(&fichier, &json).unwrap();
        assert!(
            lire_avec_plafond(&fichier, json.len() as u64).is_ok(),
            "pile au plafond"
        );
        let erreur = lire_avec_plafond(&fichier, json.len() as u64 - 1).unwrap_err();
        assert!(erreur.contains("trop volumineux"), "{erreur}");
        assert_eq!(IMPORT_MAX_OCTETS, 64 * 1024 * 1024);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn une_copie_interrompue_ne_laisse_pas_de_fichier_tronque() {
        let dir =
            std::env::temp_dir().join(format!("omni_test_copie_atomique_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        let mut c = Config::default();
        c.jeux
            .push(Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None));
        c.sauvegarder(&d.config).unwrap();
        let cible = d
            .sauvegardes
            .join(format!("config_{}.json", Local::now().format("%Y-%m-%d")));
        // La copie temporaire ne peut pas s'écrire : la copie du jour n'existe pas.
        fs::create_dir(crate::config::chemin_temporaire(&cible)).unwrap();
        assert!(sauvegarde_du_jour(&d).is_err());
        assert!(
            !cible.exists(),
            "aucun fichier tronqué pris pour la copie du jour"
        );
        // Le problème disparu, la copie du jour se refait.
        fs::remove_dir(crate::config::chemin_temporaire(&cible)).unwrap();
        assert!(sauvegarde_du_jour(&d).unwrap());
        assert_eq!(lister(&d.sauvegardes)[0].nb_jeux, Some(1));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn une_copie_par_jour_et_elagage() {
        let dir = std::env::temp_dir().join(format!("omni_test_sauv_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        assert!(
            !sauvegarde_du_jour(&d).unwrap(),
            "pas de config, pas de copie"
        );

        let mut c = Config::default();
        c.jeux
            .push(Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None));
        c.sauvegarder(&d.config).unwrap();
        assert!(sauvegarde_du_jour(&d).unwrap());
        assert!(!sauvegarde_du_jour(&d).unwrap(), "une seule copie par jour");

        let liste = lister(&d.sauvegardes);
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].nb_jeux, Some(1));

        for i in 0..(SAUVEGARDES_MAX + 3) {
            fs::write(
                d.sauvegardes
                    .join(format!("config_2020-01-{:02}.json", i + 1)),
                "{}",
            )
            .unwrap();
        }
        elaguer(&d.sauvegardes, Genre::Quotidienne, SAUVEGARDES_MAX);
        assert_eq!(fichiers(&d.sauvegardes).len(), SAUVEGARDES_MAX);
        let _ = fs::remove_dir_all(dir);
    }

    fn dossier_neuf(nom: &str) -> Dossiers {
        let dir = std::env::temp_dir().join(format!("omni_test_{nom}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Dossiers::depuis_racine(dir)
    }

    fn date_ancienne(chemin: &Path, jours: u64) {
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(jours * 86_400);
        fs::File::options()
            .write(true)
            .open(chemin)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    #[test]
    fn la_copie_du_jour_porte_la_date_de_la_copie_pas_celle_du_fichier_source() {
        let d = dossier_neuf("date_copie");
        Config::default().sauvegarder(&d.config).unwrap();
        date_ancienne(&d.config, 30);
        assert!(sauvegarde_du_jour(&d).unwrap());
        let copie = &lister(&d.sauvegardes)[0];
        let age = crate::config::maintenant().saturating_sub(copie.date);
        assert!(age < 120, "la copie date de {age} s");
        let _ = fs::remove_dir_all(&d.racine);
    }

    #[test]
    fn les_copies_se_classent_sur_la_date_de_leur_nom() {
        let d = dossier_neuf("ordre_noms");
        fs::create_dir_all(&d.sauvegardes).unwrap();
        // Dates de fichier inversées par rapport aux noms.
        for (nom, jours) in [
            ("config_2026-03-01.json", 90),
            ("config_2026-01-05.json", 1),
            ("config_2026-02-10_101500_avant-import.json", 60),
        ] {
            let f = d.sauvegardes.join(nom);
            fs::write(&f, "{}").unwrap();
            date_ancienne(&f, jours);
        }
        let noms: Vec<String> = lister(&d.sauvegardes)
            .iter()
            .map(|s| s.chemin.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            noms,
            [
                "config_2026-03-01.json",
                "config_2026-02-10_101500_avant-import.json",
                "config_2026-01-05.json"
            ]
        );
        let _ = fs::remove_dir_all(&d.racine);
    }

    #[test]
    fn des_copies_manuelles_ne_chassent_pas_les_copies_quotidiennes() {
        let d = dossier_neuf("plafonds");
        fs::create_dir_all(&d.sauvegardes).unwrap();
        Config::default().sauvegarder(&d.config).unwrap();
        for i in 1..=SAUVEGARDES_MAX {
            fs::write(
                d.sauvegardes.join(format!("config_2026-01-{i:02}.json")),
                "{}",
            )
            .unwrap();
        }
        for i in 0..(MANUELLES_MAX + 4) {
            fs::write(
                d.sauvegardes
                    .join(format!("config_2026-02-01_1200{i:02}_avant-import.json")),
                "{}",
            )
            .unwrap();
        }
        sauvegarde_immediate(&d, "avant-import").unwrap();
        let noms: Vec<String> = lister(&d.sauvegardes)
            .iter()
            .map(|s| s.chemin.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let quotidiennes = noms
            .iter()
            .filter(|n| n.len() == "config_2026-01-01.json".len());
        assert_eq!(quotidiennes.count(), SAUVEGARDES_MAX);
        let manuelles = noms.iter().filter(|n| n.contains("_avant-import")).count();
        assert_eq!(manuelles, MANUELLES_MAX);
        let _ = fs::remove_dir_all(&d.racine);
    }

    #[test]
    fn l_elagage_ne_touche_pas_aux_fichiers_deposes_a_la_main() {
        let d = dossier_neuf("elagage_main");
        fs::create_dir_all(&d.sauvegardes).unwrap();
        for i in 1..=(SAUVEGARDES_MAX + 3) {
            fs::write(
                d.sauvegardes.join(format!("config_2026-01-{i:02}.json")),
                "{}",
            )
            .unwrap();
        }
        let a_la_main = d.sauvegardes.join("config_ma_bibliotheque_perso.json");
        fs::write(&a_la_main, "{}").unwrap();
        elaguer(&d.sauvegardes, Genre::Quotidienne, SAUVEGARDES_MAX);
        assert!(
            a_la_main.exists(),
            "un fichier déposé à la main est conservé"
        );
        let datees = fichiers(&d.sauvegardes)
            .iter()
            .filter(|f| f.genre.is_some())
            .count();
        assert_eq!(datees, SAUVEGARDES_MAX);
        let _ = fs::remove_dir_all(&d.racine);
    }

    #[test]
    fn copie_immediate_nommee_et_filtree() {
        let dir = std::env::temp_dir().join(format!("omni_test_immediate_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        sauvegarde_immediate(&d, "avant_import").unwrap();
        assert!(
            fichiers(&d.sauvegardes).is_empty(),
            "pas de config, pas de copie"
        );

        Config::default().sauvegarder(&d.config).unwrap();
        fs::write(d.sauvegardes.join("autre.json"), "{}").unwrap();
        fs::write(d.sauvegardes.join("config_illisible.json"), "pas du json").unwrap();
        sauvegarde_immediate(&d, "avant_import").unwrap();

        let liste = lister(&d.sauvegardes);
        assert_eq!(liste.len(), 2, "seuls les fichiers config_*.json comptent");
        let nom = |s: &InfoSauvegarde| s.chemin.file_name().unwrap().to_string_lossy().into_owned();
        let copie = liste
            .iter()
            .map(nom)
            .find(|n| n.ends_with("_avant_import.json"))
            .unwrap();
        assert_eq!(
            copie.len(),
            "config_2024-01-01_120000_avant_import.json".len()
        );
        let illisible = liste
            .iter()
            .find(|s| nom(s) == "config_illisible.json")
            .unwrap();
        assert_eq!(illisible.nb_jeux, None);
        assert!(d.sauvegardes.join("autre.json").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn date_de_sauvegarde_lisible() {
        let ts = Local
            .with_ymd_and_hms(2024, 3, 9, 7, 5, 0)
            .unwrap()
            .timestamp() as u64;
        assert_eq!(libelle_date(ts), "09/03/2024 à 07:05");
    }

    #[test]
    fn export_puis_lecture() {
        let dir = std::env::temp_dir().join(format!("omni_test_export_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut c = Config::default();
        c.jeux
            .push(Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None));
        c.jeux[0].ajouter_tag("Coop");
        let f = dir.join("export.json");
        exporter(&c, &f).unwrap();
        let relu = lire(&f).unwrap();
        assert_eq!(relu.jeux, c.jeux);
        assert!(lire(&dir.join("absent.json")).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
