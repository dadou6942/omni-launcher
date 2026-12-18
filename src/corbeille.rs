//! La corbeille de Windows tient-elle le dossier d'un jeu ? Trop gros pour
//! elle, ou sur un disque qui n'en a pas (clé USB, réseau), Windows l'efface
//! pour de bon : le dire avant de demander la confirmation.

use std::path::Path;
use std::time::{Duration, Instant};
use walkdir::WalkDir;

const OCTETS_PAR_MO: u64 = 1024 * 1024;
const OCTETS_PAR_GO: f64 = 1024.0 * 1024.0 * 1024.0;
/// On cesse de mesurer au-delà : la fenêtre ne doit pas attendre le disque.
const DELAI_MESURE: Duration = Duration::from_millis(250);

/// Taille d'un dossier, en octets, mesurée pendant un temps borné. Une mesure
/// interrompue est trop petite, ce qui ne déclenche l'alerte que plus rarement.
pub fn taille_du_dossier(chemin: &Path) -> u64 {
    let debut = Instant::now();
    let mut total = 0;
    for entree in WalkDir::new(chemin)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if let Ok(meta) = entree.metadata()
            && meta.is_file()
        {
            total += meta.len();
        }
        if debut.elapsed() > DELAI_MESURE {
            break;
        }
    }
    total
}

/// Place de la corbeille du disque : `Some(0)` s'il n'y en a pas, `Some(octets)`
/// sinon, `None` si Windows ne le dit pas.
pub fn capacite_de_la_corbeille(chemin: &Path) -> Option<u64> {
    imp::capacite(chemin)
}

/// Ce qu'il faut dire avant d'envoyer `taille` octets à la corbeille d'un disque
/// de capacité `capacite`, si elle ne les gardera pas.
pub fn avertissement(taille: u64, capacite: Option<u64>) -> Option<String> {
    let capacite = capacite?;
    if capacite == 0 {
        return Some(
            "Ce disque n'a pas de corbeille : le contenu sera effacé définitivement.".into(),
        );
    }
    (taille > capacite).then(|| {
        format!(
            "Ce dossier ({}) dépasse la taille de la corbeille de ce disque ({}) : \
             Windows l'effacera définitivement.",
            en_go(taille),
            en_go(capacite)
        )
    })
}

/// L'avertissement pour un dossier réel, ou `None` si la corbeille le garde.
pub fn avertissement_pour(chemin: &Path) -> Option<String> {
    let capacite = capacite_de_la_corbeille(chemin)?;
    avertissement(taille_du_dossier(chemin), Some(capacite))
}

fn en_go(octets: u64) -> String {
    format!("{:.1}\u{a0}Go", octets as f64 / OCTETS_PAR_GO).replace('.', ",")
}

#[cfg(windows)]
mod imp {
    use super::OCTETS_PAR_MO;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
    };
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::PCWSTR;

    const DISQUE_FIXE: u32 = 3;
    const CLES_VOLUMES: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume";

    fn large(texte: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        texte.as_ref().encode_wide().chain(Some(0)).collect()
    }

    fn jusqu_au_nul(tampon: &[u16]) -> String {
        let fin = tampon.iter().position(|&c| c == 0).unwrap_or(tampon.len());
        String::from_utf16_lossy(&tampon[..fin])
    }

    fn dword(sous_cle: &str, valeur: &str) -> Option<u32> {
        let (cle, nom) = (large(sous_cle), large(valeur));
        let mut donnee = 0u32;
        let mut taille = size_of::<u32>() as u32;
        // SAFETY: les deux chaînes se terminent par un nul, `donnee` et `taille`
        // vivent pendant l'appel et `taille` annonce la taille de `donnee`.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(cle.as_ptr()),
                PCWSTR(nom.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut donnee as *mut u32).cast()),
                Some(&mut taille),
            )
        };
        code.is_ok().then_some(donnee)
    }

    pub(super) fn capacite(chemin: &Path) -> Option<u64> {
        let chemin = large(chemin);
        let mut racine = [0u16; 260];
        // SAFETY: `chemin` se termine par un nul et `racine` est un tampon écrit
        // par l'appel, qui n'en dépasse pas la taille.
        unsafe { GetVolumePathNameW(PCWSTR(chemin.as_ptr()), &mut racine) }.ok()?;
        // SAFETY: `racine` contient un nul final, posé par l'appel précédent.
        if unsafe { GetDriveTypeW(PCWSTR(racine.as_ptr())) } != DISQUE_FIXE {
            return Some(0);
        }
        let mut volume = [0u16; 64];
        // SAFETY: mêmes garanties que ci-dessus, `volume` est le tampon de sortie.
        unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(racine.as_ptr()), &mut volume) }.ok()?;
        let nom = jusqu_au_nul(&volume);
        // « \\?\Volume{guid}\ » : la clé du registre est le « {guid} » seul.
        let guid = nom.split_once("Volume")?.1.trim_end_matches('\\');
        let cle = format!(r"{CLES_VOLUMES}\{guid}");
        if dword(&cle, "NukeOnDelete").is_some_and(|n| n != 0) {
            return Some(0);
        }
        dword(&cle, "MaxCapacity").map(|mo| u64::from(mo) * OCTETS_PAR_MO)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub(super) fn capacite(_chemin: &Path) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_disque_sans_corbeille_previent_toujours() {
        let texte = avertissement(1, Some(0)).expect("avertissement");
        assert!(texte.contains("pas de corbeille"), "{texte}");
    }

    #[test]
    fn un_dossier_plus_gros_que_la_corbeille_previent_avec_les_deux_tailles() {
        let go = 1024 * 1024 * 1024;
        let texte = avertissement(120 * go, Some(48 * go)).expect("avertissement");
        assert!(texte.contains("120,0\u{a0}Go"), "{texte}");
        assert!(texte.contains("48,0\u{a0}Go"), "{texte}");
        assert!(texte.contains("définitivement"), "{texte}");
    }

    #[test]
    fn un_dossier_qui_tient_ou_une_capacite_inconnue_ne_previent_pas() {
        let go = 1024 * 1024 * 1024;
        assert_eq!(avertissement(10 * go, Some(48 * go)), None);
        assert_eq!(avertissement(10 * go, None), None);
    }

    #[test]
    fn la_taille_d_un_dossier_additionne_ses_fichiers() {
        let dossier = std::env::temp_dir().join("omni_taille_dossier");
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(dossier.join("sous")).unwrap();
        std::fs::write(dossier.join("a.bin"), [0u8; 1000]).unwrap();
        std::fs::write(dossier.join("sous").join("b.bin"), [0u8; 234]).unwrap();
        assert_eq!(taille_du_dossier(&dossier), 1234);
        let _ = std::fs::remove_dir_all(&dossier);
    }

    #[cfg(windows)]
    #[test]
    fn le_disque_du_dossier_temporaire_a_une_corbeille_connue_ou_inconnue() {
        // Pas d'exigence sur la valeur : l'appel ne doit ni planter ni inventer
        // « pas de corbeille » pour un disque fixe.
        let capacite = capacite_de_la_corbeille(&std::env::temp_dir());
        assert_ne!(capacite, Some(0), "le disque système est un disque fixe");
    }
}
