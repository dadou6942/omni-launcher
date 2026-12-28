//! Une seule instance par dossier de données : deux launchers ouverts sur le
//! même `config.json` écraseraient chacun les changements de l'autre (jeux
//! ajoutés, temps de jeu). Une seconde ouverture ramène la fenêtre existante
//! au premier plan puis se ferme.

use crate::config::cle_chemin;
use std::path::Path;

/// Nom du verrou système propre à un dossier de données : deux copies
/// portables du launcher, chacune avec son dossier, restent indépendantes.
pub fn nom_verrou(racine: &Path) -> String {
    // FNV-1a : stable d'une version du launcher à l'autre, contrairement au
    // hachage par défaut de la bibliothèque standard.
    const BASE: u64 = 0xcbf2_9ce4_8422_2325;
    const PREMIER: u64 = 0x0100_0000_01b3;
    let cle = cle_chemin(racine);
    let empreinte = cle
        .trim_end_matches('\\')
        .bytes()
        .fold(BASE, |h, o| (h ^ u64::from(o)).wrapping_mul(PREMIER));
    format!("Local\\OmniLauncher-{empreinte:016x}")
}

/// Nom du fichier par lequel une seconde ouverture confie un jeu à lancer à
/// l'instance déjà ouverte, dans le dossier des données.
const NOM_DEMANDE: &str = "demande_lancement.txt";

/// Au-delà, une demande restée là (instance fermée entre-temps) est périmée :
/// la suivre lancerait un jeu que personne n'attend plus.
const AGE_MAX_DEMANDE: std::time::Duration = std::time::Duration::from_secs(30);

/// Pause entre deux regards sur le fichier de demande.
const PAUSE_SURVEILLANCE: std::time::Duration = std::time::Duration::from_millis(500);

/// Confie à l'instance ouverte le jeu à lancer.
pub fn deposer_demande(racine: &Path, id: u64) -> std::io::Result<()> {
    crate::config::ecrire_atomiquement(&racine.join(NOM_DEMANDE), id.to_string().as_bytes())
}

/// Reprend la demande déposée, s'il y en a une valable. Le fichier est
/// supprimé dans tous les cas : une demande ne sert qu'une fois.
pub fn prendre_demande(racine: &Path) -> Option<u64> {
    let fichier = racine.join(NOM_DEMANDE);
    let age = std::fs::metadata(&fichier)
        .ok()?
        .modified()
        .ok()
        .and_then(|m| m.elapsed().ok());
    let texte = std::fs::read_to_string(&fichier);
    // Un échec de suppression laisserait la demande se rejouer en boucle.
    if let Err(e) = std::fs::remove_file(&fichier) {
        crate::journal::erreur("Demande de lancement", e);
        return None;
    }
    if age.is_none_or(|a| a > AGE_MAX_DEMANDE) {
        return None;
    }
    texte.ok()?.trim().parse().ok()
}

/// Surveille les demandes déposées par les autres ouvertures du launcher :
/// chacune arrive par le canal, et l'interface est réveillée pour la lire.
pub fn surveiller_demandes(
    racine: std::path::PathBuf,
    ctx: eframe::egui::Context,
) -> std::sync::mpsc::Receiver<u64> {
    let (envoi, reception) = std::sync::mpsc::channel();
    // Une demande périmée, laissée par une session précédente, ne doit pas
    // lancer un jeu à l'ouverture.
    let _ = std::fs::remove_file(racine.join(NOM_DEMANDE));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(PAUSE_SURVEILLANCE);
            if let Some(id) = prendre_demande(&racine) {
                if envoi.send(id).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
    });
    reception
}

pub use imp::{Verrou, montrer_fenetre_existante, verrouiller};

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::{HSTRING, PCWSTR};

    /// Verrou tenu tant que la valeur vit, c'est-à-dire toute la session.
    pub struct Verrou(HANDLE);

    impl Drop for Verrou {
        fn drop(&mut self) {
            // SAFETY: le handle vient de CreateMutexW, il est fermé une seule
            // fois, ici.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// `Ok(Some)` : verrou obtenu. `Ok(None)` : une autre instance le tient.
    pub fn verrouiller(nom: &str) -> Result<Option<Verrou>, String> {
        let nom = HSTRING::from(nom);
        // SAFETY: `nom` vit pendant tout l'appel ; aucun attribut de sécurité.
        let handle = unsafe { CreateMutexW(None, false, &nom) }.map_err(|e| e.to_string())?;
        let verrou = Verrou(handle);
        // SAFETY: lit l'erreur laissée par CreateMutexW sur ce fil.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Ok(None);
        }
        Ok(Some(verrou))
    }

    /// Ramène au premier plan la fenêtre de l'instance déjà ouverte.
    pub fn montrer_fenetre_existante(titre: &str) {
        let titre = HSTRING::from(titre);
        // SAFETY: `titre` vit pendant l'appel ; aucune classe de fenêtre imposée.
        let Ok(fenetre) = (unsafe { FindWindowW(PCWSTR::null(), &titre) }) else {
            return;
        };
        // SAFETY: `fenetre` est un handle renvoyé par FindWindowW ; si elle
        // s'est fermée entre-temps, les appels échouent sans effet.
        unsafe {
            if IsIconic(fenetre).as_bool() {
                let _ = ShowWindow(fenetre, SW_RESTORE);
            }
            let _ = SetForegroundWindow(fenetre);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    /// Hors Windows (tests de l'interface), aucun verrou.
    pub struct Verrou;

    pub fn verrouiller(_nom: &str) -> Result<Option<Verrou>, String> {
        Ok(Some(Verrou))
    }

    pub fn montrer_fenetre_existante(_titre: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn le_nom_du_verrou_ignore_casse_et_separateurs() {
        let a = nom_verrou(&PathBuf::from("C:/Jeux/Omni/donnees"));
        assert_eq!(a, nom_verrou(&PathBuf::from("c:\\jeux\\omni\\DONNEES\\")));
        assert_ne!(a, nom_verrou(&PathBuf::from("D:/Jeux/Omni/donnees")));
        assert!(a.starts_with("Local\\OmniLauncher-"), "{a}");
    }

    #[cfg(windows)]
    #[test]
    fn une_seconde_instance_ne_prend_pas_le_verrou() {
        let nom =
            nom_verrou(&std::env::temp_dir().join(format!("omni_verrou_{}", std::process::id())));
        let premier = verrouiller(&nom).unwrap();
        assert!(premier.is_some());
        assert!(verrouiller(&nom).unwrap().is_none());
        drop(premier);
        assert!(
            verrouiller(&nom).unwrap().is_some(),
            "libéré à la fermeture"
        );
    }
    #[test]
    fn une_demande_de_lancement_se_depose_puis_se_prend_une_fois() {
        let dossier = std::env::temp_dir().join(format!("omni_demande_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        assert_eq!(prendre_demande(&dossier), None, "rien déposé");
        deposer_demande(&dossier, 12).unwrap();
        assert_eq!(prendre_demande(&dossier), Some(12));
        assert_eq!(prendre_demande(&dossier), None, "prise une seule fois");
        let _ = std::fs::remove_dir_all(&dossier);
    }

    #[test]
    fn une_demande_illisible_ou_ancienne_est_jetee() {
        let dossier =
            std::env::temp_dir().join(format!("omni_demande_vieille_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let fichier = dossier.join(NOM_DEMANDE);
        std::fs::write(&fichier, "pas un numéro").unwrap();
        assert_eq!(prendre_demande(&dossier), None);
        assert!(!fichier.exists(), "le fichier illisible est supprimé");

        deposer_demande(&dossier, 5).unwrap();
        let vieux = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        std::fs::File::options()
            .write(true)
            .open(&fichier)
            .unwrap()
            .set_modified(vieux)
            .unwrap();
        assert_eq!(
            prendre_demande(&dossier),
            None,
            "trop ancienne pour être vraie"
        );
        assert!(!fichier.exists());
        let _ = std::fs::remove_dir_all(&dossier);
    }
}
