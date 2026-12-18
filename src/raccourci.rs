//! Raccourcis Windows (`.lnk`) : on lit leur cible sans passer par l'API du
//! système, en suivant la structure documentée (MS-SHLLINK).

use std::path::{Path, PathBuf};

/// Taille de l'en-tête d'un `.lnk`.
const TAILLE_ENTETE: usize = 0x4C;
/// Position des drapeaux dans l'en-tête.
const POS_DRAPEAUX: usize = 0x14;
const A_UNE_LISTE_D_ID: u32 = 1;
const A_UN_LINK_INFO: u32 = 1 << 1;
/// `LinkInfoFlags` : le chemin local est présent.
const CHEMIN_LOCAL: u32 = 1;
/// Taille d'en-tête de LinkInfo à partir de laquelle les chemins existent aussi en Unicode.
const ENTETE_UNICODE: u32 = 0x24;

fn u32_a(octets: &[u8], pos: usize) -> Option<u32> {
    let quatre = octets.get(pos..pos.checked_add(4)?)?;
    Some(u32::from_le_bytes(quatre.try_into().ok()?))
}

fn u16_a(octets: &[u8], pos: usize) -> Option<u16> {
    let deux = octets.get(pos..pos.checked_add(2)?)?;
    Some(u16::from_le_bytes(deux.try_into().ok()?))
}

/// Texte ANSI terminé par un zéro. Les octets non ASCII sont lus tels quels
/// (page de code du système) : sans accent, c'est exact.
fn texte_ansi(octets: &[u8], pos: usize) -> Option<String> {
    let reste = octets.get(pos..)?;
    let fin = reste.iter().position(|&o| o == 0)?;
    Some(reste[..fin].iter().map(|&o| char::from(o)).collect())
}

fn texte_utf16(octets: &[u8], pos: usize) -> Option<String> {
    let reste = octets.get(pos..)?;
    let unites: Vec<u16> = reste
        .as_chunks::<2>()
        .0
        .iter()
        .map(|d| u16::from_le_bytes(*d))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&unites))
}

/// Cible d'un raccourci, d'après ses octets. `None` si le fichier n'est pas un
/// raccourci lisible ou si sa cible n'est pas sur un disque local.
pub fn cible_depuis_octets(octets: &[u8]) -> Option<PathBuf> {
    if u32_a(octets, 0)? as usize != TAILLE_ENTETE {
        return None;
    }
    let drapeaux = u32_a(octets, POS_DRAPEAUX)?;
    if drapeaux & A_UN_LINK_INFO == 0 {
        return None;
    }
    let mut debut = TAILLE_ENTETE;
    if drapeaux & A_UNE_LISTE_D_ID != 0 {
        debut += 2 + usize::from(u16_a(octets, debut)?);
    }
    let taille_entete = u32_a(octets, debut + 4)?;
    if u32_a(octets, debut + 8)? & CHEMIN_LOCAL == 0 {
        return None;
    }
    let en = |decalage: usize| Some(debut + u32_a(octets, debut + decalage)? as usize);
    let (base, suffixe) = if taille_entete >= ENTETE_UNICODE {
        (
            texte_utf16(octets, en(0x1C)?)?,
            texte_utf16(octets, en(0x20)?)?,
        )
    } else {
        (
            texte_ansi(octets, en(0x10)?)?,
            texte_ansi(octets, en(0x18)?)?,
        )
    };
    let chemin = format!("{base}{suffixe}");
    (!chemin.is_empty()).then(|| PathBuf::from(chemin))
}

/// Cible d'un fichier `.lnk`, si on sait la lire.
pub fn cible(raccourci: &Path) -> Option<PathBuf> {
    // Un raccourci tient en quelques ko : au-delà, ce n'en est pas un.
    const TAILLE_MAX: u64 = 1 << 20;
    if std::fs::metadata(raccourci).ok()?.len() > TAILLE_MAX {
        return None;
    }
    cible_depuis_octets(&std::fs::read(raccourci).ok()?)
}

/// Un `.exe` reste tel quel ; un `.lnk` donne son exécutable s'il existe.
/// `None` : ni l'un ni l'autre.
pub fn executable_de(chemin: &Path) -> Option<PathBuf> {
    let extension = chemin.extension()?.to_string_lossy().to_lowercase();
    match extension.as_str() {
        "exe" => Some(chemin.to_path_buf()),
        "lnk" => cible(chemin).filter(|c| {
            c.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && c.is_file()
        }),
        _ => None,
    }
}

/// Raccourci minimal pour les tests de ce module et des dépôts de fichiers.
#[cfg(test)]
pub(crate) fn fabriquer(
    base: &str,
    suffixe: &str,
    unicode: bool,
    avec_liste_d_id: bool,
) -> Vec<u8> {
    let mut octets = vec![0u8; TAILLE_ENTETE];
    octets[..4].copy_from_slice(&(TAILLE_ENTETE as u32).to_le_bytes());
    let mut drapeaux = A_UN_LINK_INFO;
    if avec_liste_d_id {
        drapeaux |= A_UNE_LISTE_D_ID;
        octets.extend_from_slice(&4u16.to_le_bytes());
        octets.extend_from_slice(&[9, 9, 9, 9]);
    }
    octets[POS_DRAPEAUX..POS_DRAPEAUX + 4].copy_from_slice(&drapeaux.to_le_bytes());

    let entete: u32 = if unicode { 0x24 } else { 0x1C };
    let volume = [0x10u32, 3, 0, 0x10]; // VolumeID minimal
    let mut donnees: Vec<u8> = volume.iter().flat_map(|v| v.to_le_bytes()).collect();
    let pos_base = entete as usize + donnees.len();
    donnees.extend_from_slice(base.as_bytes());
    donnees.push(0);
    let pos_suffixe = entete as usize + donnees.len();
    donnees.extend_from_slice(suffixe.as_bytes());
    donnees.push(0);
    let (mut pos_base_u, mut pos_suffixe_u) = (0, 0);
    if unicode {
        pos_base_u = entete as usize + donnees.len();
        for u in base.encode_utf16().chain([0]) {
            donnees.extend_from_slice(&u.to_le_bytes());
        }
        pos_suffixe_u = entete as usize + donnees.len();
        for u in suffixe.encode_utf16().chain([0]) {
            donnees.extend_from_slice(&u.to_le_bytes());
        }
    }
    let taille = entete as usize + donnees.len();
    let mut info = Vec::new();
    for v in [
        taille as u32,
        entete,
        CHEMIN_LOCAL,
        entete,
        pos_base as u32,
        0,
        pos_suffixe as u32,
    ] {
        info.extend_from_slice(&v.to_le_bytes());
    }
    if unicode {
        info.extend_from_slice(&(pos_base_u as u32).to_le_bytes());
        info.extend_from_slice(&(pos_suffixe_u as u32).to_le_bytes());
    }
    info.extend_from_slice(&donnees);
    octets.extend_from_slice(&info);
    octets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_cible_ansi_d_un_raccourci_est_lue() {
        let lnk = fabriquer("C:\\Jeux\\Hades", "\\Hades.exe", false, false);
        assert_eq!(
            cible_depuis_octets(&lnk),
            Some(PathBuf::from("C:\\Jeux\\Hades\\Hades.exe"))
        );
    }

    #[test]
    fn la_cible_unicode_garde_ses_accents_et_passe_la_liste_d_id() {
        let lnk = fabriquer("D:\\Jeux\\Pokémon", "\\Rouge.exe", true, true);
        assert_eq!(
            cible_depuis_octets(&lnk),
            Some(PathBuf::from("D:\\Jeux\\Pokémon\\Rouge.exe"))
        );
    }

    #[test]
    fn un_fichier_qui_n_est_pas_un_raccourci_est_refuse_sans_panique() {
        assert_eq!(cible_depuis_octets(&[]), None);
        assert_eq!(cible_depuis_octets(b"MZ pas un raccourci"), None);
        let mut tronque = fabriquer("C:\\a", "\\b.exe", true, false);
        tronque.truncate(100);
        assert_eq!(cible_depuis_octets(&tronque), None);
    }

    #[test]
    fn un_raccourci_ne_donne_que_des_executables_existants() {
        let dossier = std::env::temp_dir().join(format!("omni_lnk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let exe = dossier.join("vrai.exe");
        std::fs::write(&exe, b"").unwrap();
        let base = dossier.to_string_lossy().into_owned();
        let ecrire = |nom: &str, cible: &str| {
            let chemin = dossier.join(nom);
            std::fs::write(&chemin, fabriquer(&base, cible, true, false)).unwrap();
            chemin
        };
        assert_eq!(
            executable_de(&ecrire("bon.lnk", "\\vrai.exe")),
            Some(exe.clone())
        );
        assert_eq!(executable_de(&ecrire("absent.lnk", "\\fantome.exe")), None);
        assert_eq!(executable_de(&ecrire("autre.lnk", "\\vrai.txt")), None);
        assert_eq!(executable_de(&exe), Some(exe));
        assert_eq!(executable_de(&dossier.join("note.txt")), None);
        let _ = std::fs::remove_dir_all(&dossier);
    }
}
