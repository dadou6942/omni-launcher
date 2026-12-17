//! Bibliothèque exportée avec ses images : un dossier qui contient la
//! configuration (`bibliotheque.json`) et les images des jeux, rangées comme
//! dans les données du launcher (`icones`, `jaquettes`).

use crate::config::{Config, Dossiers, Jeu};
use crate::{journal, sauvegarde};
use std::fs;
use std::path::{Path, PathBuf};

pub const FICHIER: &str = "bibliotheque.json";
const ICONES: &str = "icones";
const JAQUETTES: &str = "jaquettes";
/// Au-delà, ce n'est pas une image de jeu : elle n'est pas importée.
const IMAGE_MAX_OCTETS: u64 = 30 * 1024 * 1024;
const FORMATS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "ico", "bmp"];

/// Ce qui a été écrit par un export.
#[derive(Debug, PartialEq, Eq)]
pub struct Bilan {
    pub dossier: PathBuf,
    pub jeux: usize,
    pub images: usize,
}

/// Un nom d'image d'un jeu, et le sous-dossier où elle est rangée.
fn images(jeu: &mut Jeu) -> [(&'static str, &mut Option<String>); 3] {
    [
        (ICONES, &mut jeu.icone_perso),
        (JAQUETTES, &mut jeu.jaquette),
        (JAQUETTES, &mut jeu.banniere),
    ]
}

fn dossier_des_donnees<'a>(d: &'a Dossiers, sous_dossier: &str) -> &'a Path {
    if sous_dossier == ICONES {
        &d.icones
    } else {
        &d.jaquettes
    }
}

/// Écrit la bibliothèque et ses images dans un nouveau dossier de `parent`.
/// Un export interrompu par une erreur ne laisse rien derrière lui.
pub fn exporter(
    config: &Config,
    donnees: &Dossiers,
    parent: &Path,
    date: &str,
) -> Result<Bilan, String> {
    let dossier = creer_dossier(parent, date)?;
    remplir(config, donnees, &dossier)
        .map(|images| Bilan {
            dossier: dossier.clone(),
            jeux: config.jeux.len(),
            images,
        })
        .inspect_err(|_| {
            let _ = journal::noter(
                "Nettoyage d'un export interrompu",
                fs::remove_dir_all(&dossier),
            );
        })
}

/// Crée `omni_launcher_<date>`, ou `omni_launcher_<date>_2`… : un export
/// n'écrase jamais rien.
fn creer_dossier(parent: &Path, date: &str) -> Result<PathBuf, String> {
    const ESSAIS: u32 = 1000;
    for i in 1..=ESSAIS {
        let nom = match i {
            1 => format!("omni_launcher_{date}"),
            _ => format!("omni_launcher_{date}_{i}"),
        };
        let dossier = parent.join(nom);
        match fs::create_dir(&dossier) {
            Ok(()) => return Ok(dossier),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("trop d'exports du même jour dans ce dossier.".into())
}

/// Copie les images puis écrit la configuration. Renvoie le nombre d'images.
fn remplir(config: &Config, donnees: &Dossiers, dossier: &Path) -> Result<usize, String> {
    let mut copie = config.clone();
    let mut copiees = 0;
    for (sous_dossier, nom) in copie.jeux.iter_mut().flat_map(images) {
        let Some(n) = nom.as_deref() else { continue };
        let source = dossier_des_donnees(donnees, sous_dossier).join(n);
        // Une image disparue du disque n'empêche pas d'exporter le reste.
        if !source.is_file() {
            *nom = None;
            continue;
        }
        let cible = dossier.join(sous_dossier);
        fs::create_dir_all(&cible).map_err(|e| e.to_string())?;
        fs::copy(&source, cible.join(n)).map_err(|e| e.to_string())?;
        copiees += 1;
    }
    sauvegarde::exporter(&copie, &dossier.join(FICHIER))?;
    Ok(copiees)
}

/// Dossier des images livrées avec ce fichier, s'il y en a.
pub fn dossier_d_images(fichier: &Path) -> Option<PathBuf> {
    let dossier = fichier.parent()?;
    [ICONES, JAQUETTES]
        .iter()
        .any(|d| dossier.join(d).is_dir())
        .then(|| dossier.to_path_buf())
}

/// Copie dans les données du launcher les images livrées avec une
/// bibliothèque importée, et renvoie celle-ci avec leurs nouveaux noms.
pub fn recuperer_images(config: Config, source: &Path, donnees: &Dossiers) -> Config {
    let mut config = config;
    for (sous_dossier, nom) in config.jeux.iter_mut().flat_map(images) {
        let Some(n) = nom.as_deref() else { continue };
        let fichier = source.join(sous_dossier).join(n);
        if !importable(&fichier) {
            continue; // Absente de l'export : gardée seulement si elle est déjà ici.
        }
        let cible = dossier_des_donnees(donnees, sous_dossier);
        if meme_contenu(&fichier, &cible.join(n)) {
            continue; // Déjà ici, à l'identique : un import sur le même PC.
        }
        let libre = nom_libre(cible, n);
        let copie = fs::copy(&fichier, cible.join(&libre));
        *nom = journal::noter("Copie d'une image importée", copie)
            .ok()
            .map(|_| libre);
    }
    config
}

fn importable(fichier: &Path) -> bool {
    let format = fichier.extension().unwrap_or_default().to_string_lossy();
    let connu = FORMATS.iter().any(|f| format.eq_ignore_ascii_case(f));
    connu && fs::metadata(fichier).is_ok_and(|m| m.is_file() && m.len() <= IMAGE_MAX_OCTETS)
}

/// Deux fichiers de même taille et de mêmes octets.
fn meme_contenu(a: &Path, b: &Path) -> bool {
    let taille = |f: &Path| fs::metadata(f).map(|m| m.len()).ok();
    match (taille(a), taille(b)) {
        (Some(x), Some(y)) if x == y => {
            matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y)
        }
        _ => false,
    }
}

/// Nom proche de `nom` qu'aucun fichier du dossier ne porte : celui d'un autre
/// PC peut déjà désigner ici l'image d'un autre jeu.
fn nom_libre(dossier: &Path, nom: &str) -> String {
    if !dossier.join(nom).exists() {
        return nom.to_string();
    }
    let (tige, format) = nom.rsplit_once('.').unwrap_or((nom, ""));
    (2u64..)
        .map(|i| format!("{tige}_{i}.{format}"))
        .find(|n| !dossier.join(n).exists())
        .unwrap_or_else(|| nom.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn donnees(nom: &str) -> Dossiers {
        let racine =
            std::env::temp_dir().join(format!("omni_transfert_{nom}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        Dossiers::depuis_racine(racine)
    }

    /// Une bibliothèque d'un jeu, avec une icône et une jaquette présentes et
    /// une bannière dont le fichier a disparu.
    fn bibliotheque(d: &Dossiers) -> Config {
        let mut jeu = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
        jeu.icone_perso = Some("1_icone.png".into());
        jeu.jaquette = Some("1_jaquette_5.png".into());
        jeu.banniere = Some("1_banniere_5.png".into());
        fs::write(d.icones.join("1_icone.png"), b"icone").unwrap();
        fs::write(d.jaquettes.join("1_jaquette_5.png"), b"jaquette").unwrap();
        Config {
            jeux: vec![jeu],
            ..Config::default()
        }
    }

    #[test]
    fn un_export_emporte_les_images_jusqu_a_un_autre_pc() {
        let ici = donnees("ici");
        let config = bibliotheque(&ici);
        let bilan = exporter(&config, &ici, &ici.racine, "2026-12-16").unwrap();
        assert_eq!((bilan.jeux, bilan.images), (1, 2));
        assert!(bilan.dossier.ends_with("omni_launcher_2026-12-16"));

        let ailleurs = donnees("ailleurs");
        // Le nom est déjà pris là-bas, par l'image d'un autre jeu.
        fs::write(ailleurs.jaquettes.join("1_jaquette_5.png"), b"autre").unwrap();
        let fichier = bilan.dossier.join(FICHIER);
        let source = dossier_d_images(&fichier).expect("images livrées");
        let lu = sauvegarde::lire(&fichier).unwrap();
        let recue = recuperer_images(lu, &source, &ailleurs);

        let jeu = &recue.jeux[0];
        let lire = |dossier: &Path, nom: &Option<String>| {
            fs::read(dossier.join(nom.as_ref().unwrap())).unwrap()
        };
        assert_eq!(lire(&ailleurs.icones, &jeu.icone_perso), b"icone");
        assert_eq!(lire(&ailleurs.jaquettes, &jeu.jaquette), b"jaquette");
        assert_eq!(jeu.banniere, None, "image déjà disparue à l'export");
        assert_eq!(
            fs::read(ailleurs.jaquettes.join("1_jaquette_5.png")).unwrap(),
            b"autre",
            "l'image de l'autre jeu n'est pas écrasée"
        );
    }

    #[test]
    fn reimporter_sur_le_meme_pc_ne_duplique_pas_les_images() {
        let ici = donnees("reimport");
        let config = bibliotheque(&ici);
        let bilan = exporter(&config, &ici, &ici.racine, "2026-12-16").unwrap();
        let fichier = bilan.dossier.join(FICHIER);
        let source = dossier_d_images(&fichier).expect("images livrées");
        let recue = recuperer_images(sauvegarde::lire(&fichier).unwrap(), &source, &ici);
        let jeu = &recue.jeux[0];
        assert_eq!(jeu.icone_perso.as_deref(), Some("1_icone.png"));
        assert_eq!(jeu.jaquette.as_deref(), Some("1_jaquette_5.png"));
        assert!(
            !ici.jaquettes.join("1_jaquette_5_2.png").exists(),
            "pas de copie"
        );
    }

    #[test]
    fn deux_exports_du_meme_jour_ne_s_ecrasent_pas() {
        let d = donnees("deux_exports");
        let config = bibliotheque(&d);
        let premier = exporter(&config, &d, &d.racine, "2026-12-16").unwrap();
        let second = exporter(&config, &d, &d.racine, "2026-12-16").unwrap();
        assert!(second.dossier.ends_with("omni_launcher_2026-12-16_2"));
        assert!(premier.dossier.join(FICHIER).is_file());
    }

    #[test]
    fn un_export_impossible_ne_laisse_rien() {
        let d = donnees("export_rate");
        let absent = d.racine.join("absent");
        assert!(exporter(&Config::default(), &d, &absent, "2026-12-16").is_err());
        assert!(!absent.exists());
    }

    #[test]
    fn seules_de_vraies_images_sont_copiees() {
        let d = donnees("import_filtre");
        let source = d.racine.join("recu");
        fs::create_dir_all(source.join(JAQUETTES)).unwrap();
        fs::write(source.join(JAQUETTES).join("outil.exe"), b"x").unwrap();
        let mut config = bibliotheque(&d);
        config.jeux[0].banniere = Some("outil.exe".into());
        recuperer_images(config, &source, &d);
        assert!(!d.jaquettes.join("outil.exe").exists());
        assert_eq!(
            dossier_d_images(&d.racine.join("cache_icones/x.json")),
            None
        );
    }
}
