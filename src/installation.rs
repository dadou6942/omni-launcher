//! Installation d'une mise à jour : contrôle du fichier téléchargé, puis
//! remplacement de l'exécutable en gardant l'ancien exemplaire à côté.
//!
//! Windows refuse d'écraser un exécutable qui tourne, mais accepte de le
//! renommer : l'ancien devient `omni_launcher.ancien.exe`, le nouveau prend sa
//! place, et le launcher redémarre quand l'utilisateur le décide.

use std::path::{Path, PathBuf};

/// Les seuls fichiers qu'on accepte de télécharger : ceux des releases du dépôt.
pub const PREFIXE_TELECHARGEMENT: &str =
    "https://github.com/dadou6942/omni-launcher/releases/download/";

/// Au-delà, ce n'est pas notre exécutable (le vrai fait environ 13 Mo).
pub const TAILLE_MAX: u64 = 100 * 1024 * 1024;

/// En dessous, le fichier est tronqué ou n'est pas un programme.
const TAILLE_MIN: usize = 1024 * 1024;

const NOM_NOUVEAU: &str = "omni_launcher.nouveau.exe";
const NOM_ANCIEN: &str = "omni_launcher.ancien.exe";

/// Option donnée au launcher relancé : il attend que le précédent se ferme.
pub const OPTION_APRES_MAJ: &str = "--apres-maj";

/// `Ok` si l'adresse est un fichier de release de notre dépôt, en https.
pub fn verifier_adresse(url: &str) -> Result<(), String> {
    match url.strip_prefix(PREFIXE_TELECHARGEMENT) {
        Some(reste) if !reste.is_empty() && !reste.contains("..") => Ok(()),
        _ => Err(
            "Adresse de téléchargement refusée : elle ne vient pas des releases du dépôt."
                .to_string(),
        ),
    }
}

/// `Ok` si les octets ressemblent à un exécutable Windows complet.
pub fn verifier_octets(octets: &[u8]) -> Result<(), String> {
    if octets.len() < TAILLE_MIN {
        return Err("Le fichier téléchargé est trop petit pour être le launcher.".to_string());
    }
    if !octets.starts_with(b"MZ") {
        return Err("Le fichier téléchargé n'est pas un programme Windows.".to_string());
    }
    Ok(())
}

/// Où le nouvel exécutable est déposé avant le remplacement.
pub fn chemin_nouveau(courant: &Path) -> PathBuf {
    courant.with_file_name(NOM_NOUVEAU)
}

/// Où l'ancien exécutable est gardé après le remplacement.
pub fn chemin_ancien(courant: &Path) -> PathBuf {
    courant.with_file_name(NOM_ANCIEN)
}

/// Télécharge, contrôle et dépose le nouvel exécutable à côté de `courant`.
pub fn telecharger_nouveau(url: &str, courant: &Path) -> Result<PathBuf, String> {
    verifier_adresse(url)?;
    let octets = crate::reseau::telecharger(url, TAILLE_MAX)?;
    if octets.len() as u64 > TAILLE_MAX {
        return Err("Le fichier téléchargé est trop gros pour être le launcher.".to_string());
    }
    verifier_octets(&octets)?;
    let nouveau = chemin_nouveau(courant);
    std::fs::write(&nouveau, &octets)
        .map_err(|e| format!("Impossible d'écrire {} : {e}", nouveau.display()))?;
    Ok(nouveau)
}

/// Met `nouveau` à la place de `courant`, qui devient `omni_launcher.ancien.exe`.
/// Si la seconde étape échoue, l'ancien reprend sa place : le launcher reste
/// utilisable. Renvoie l'emplacement de l'ancien exemplaire.
pub fn remplacer(courant: &Path, nouveau: &Path) -> Result<PathBuf, String> {
    let ancien = chemin_ancien(courant);
    if ancien.exists() {
        std::fs::remove_file(&ancien)
            .map_err(|e| format!("Impossible de retirer l'exemplaire précédent : {e}"))?;
    }
    std::fs::rename(courant, &ancien)
        .map_err(|e| format!("Impossible de mettre l'exécutable de côté : {e}"))?;
    if let Err(e) = std::fs::rename(nouveau, courant) {
        // Retour en arrière : sans lui, le launcher n'aurait plus d'exécutable.
        let retour = std::fs::rename(&ancien, courant);
        return Err(match retour {
            Ok(()) => format!("Impossible d'installer le nouvel exécutable : {e}"),
            Err(r) => format!(
                "Installation interrompue ({e}) et l'ancien exécutable n'a pas pu être remis \
                 en place ({r}). Il se trouve dans {}.",
                ancien.display()
            ),
        });
    }
    Ok(ancien)
}

/// Démarre le nouvel exécutable ; il attend que celui-ci ait fini de se fermer.
pub fn relancer(courant: &Path) -> Result<(), String> {
    std::process::Command::new(courant)
        .arg(OPTION_APRES_MAJ)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Impossible de relancer le launcher : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omni_install_{nom}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn seules_les_releases_du_depot_sont_acceptees() {
        let bon = format!("{PREFIXE_TELECHARGEMENT}v3.1.2/omni_launcher.exe");
        assert!(verifier_adresse(&bon).is_ok());
        for refus in [
            "https://exemple.test/omni_launcher.exe",
            "http://github.com/dadou6942/omni-launcher/releases/download/v1/x.exe",
            "https://github.com/autre/omni-launcher/releases/download/v1/x.exe",
            "https://github.com/dadou6942/omni-launcher/releases/download/",
            "https://github.com/dadou6942/omni-launcher/releases/download/../../x.exe",
            "",
        ] {
            assert!(verifier_adresse(refus).is_err(), "{refus}");
        }
    }

    #[test]
    fn un_fichier_trop_petit_ou_sans_entete_de_programme_est_refuse() {
        let mut programme = vec![0u8; TAILLE_MIN + 10];
        programme[..2].copy_from_slice(b"MZ");
        assert!(verifier_octets(&programme).is_ok());
        assert!(verifier_octets(&programme[..100]).is_err());
        let page_web = vec![b'<'; TAILLE_MIN + 10];
        assert!(verifier_octets(&page_web).is_err());
    }

    #[test]
    fn le_remplacement_garde_l_ancien_exemplaire_et_met_le_nouveau_en_place() {
        let d = dossier("ok");
        let courant = d.join("omni_launcher.exe");
        let nouveau = chemin_nouveau(&courant);
        fs::write(&courant, "ancienne version").unwrap();
        fs::write(&nouveau, "nouvelle version").unwrap();

        let ancien = remplacer(&courant, &nouveau).unwrap();

        assert_eq!(fs::read_to_string(&courant).unwrap(), "nouvelle version");
        assert_eq!(fs::read_to_string(&ancien).unwrap(), "ancienne version");
        assert!(!nouveau.exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn un_second_remplacement_ecrase_l_exemplaire_precedent() {
        let d = dossier("deux_fois");
        let courant = d.join("omni_launcher.exe");
        fs::write(chemin_ancien(&courant), "très ancienne").unwrap();
        fs::write(&courant, "ancienne").unwrap();
        let nouveau = chemin_nouveau(&courant);
        fs::write(&nouveau, "nouvelle").unwrap();

        let ancien = remplacer(&courant, &nouveau).unwrap();

        assert_eq!(fs::read_to_string(ancien).unwrap(), "ancienne");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn un_nouvel_executable_absent_laisse_le_launcher_intact() {
        let d = dossier("absent");
        let courant = d.join("omni_launcher.exe");
        fs::write(&courant, "ancienne version").unwrap();

        let erreur = remplacer(&courant, &chemin_nouveau(&courant)).unwrap_err();

        assert!(erreur.contains("nouvel exécutable"), "{erreur}");
        assert_eq!(fs::read_to_string(&courant).unwrap(), "ancienne version");
        assert!(!chemin_ancien(&courant).exists(), "rien ne reste de côté");
        let _ = fs::remove_dir_all(&d);
    }
}
