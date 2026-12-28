//! Raccourci Windows d'un jeu : un double-clic sur le Bureau lance le jeu,
//! sans passer par la fenêtre du launcher.

use super::*;
use std::path::{Path, PathBuf};

/// Noms que Windows réserve à ses périphériques, avec ou sans extension.
const NOMS_RESERVES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Nombre de raccourcis de même nom essayés avant d'abandonner.
const ESSAIS_DE_NOM: u32 = 99;

/// Le nom d'un jeu, débarrassé de ce que Windows refuse dans un nom de fichier.
fn nom_de_fichier(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
        .collect();
    let propre = propre.trim().trim_end_matches('.').trim().to_string();
    let reserve = NOMS_RESERVES
        .iter()
        .any(|r| r.eq_ignore_ascii_case(&propre));
    if propre.is_empty() || reserve {
        return format!("Jeu {propre}").trim().to_string();
    }
    propre
}

/// Premier chemin libre : « Jeu.lnk », puis « Jeu (2).lnk »…
fn chemin_libre(dossier: &Path, nom: &str) -> Option<PathBuf> {
    let premier = dossier.join(format!("{nom}.lnk"));
    if !premier.exists() {
        return Some(premier);
    }
    (2..=ESSAIS_DE_NOM)
        .map(|n| dossier.join(format!("{nom} ({n}).lnk")))
        .find(|chemin| !chemin.exists())
}

impl App {
    /// Crée sur le Bureau le raccourci qui lance ce jeu.
    pub(super) fn creer_raccourci(&mut self, id: u64) {
        let Some(bureau) = platform::dossier_bureau() else {
            self.notifier_erreur("Le dossier Bureau est introuvable.");
            return;
        };
        match self.creer_raccourci_dans(id, &bureau) {
            Ok(fichier) => {
                let nom = fichier.file_name().unwrap_or_default().to_string_lossy();
                self.notifier(format!("Raccourci créé sur le Bureau\u{a0}: {nom}"));
            }
            Err(raison) => {
                journal::erreur("Raccourci de jeu", &raison);
                self.notifier_erreur(format!("Le raccourci n'a pas pu être créé\u{a0}: {raison}"));
            }
        }
    }

    /// Écrit le raccourci du jeu dans `dossier` sans écraser un fichier qui y
    /// serait déjà, et renvoie son chemin.
    pub(super) fn creer_raccourci_dans(&self, id: u64, dossier: &Path) -> Result<PathBuf, String> {
        let jeu = self.bib.jeu(id).ok_or("Jeu introuvable.")?;
        let launcher = std::env::current_exe().map_err(|e| e.to_string())?;
        let travail = launcher.parent().unwrap_or(&launcher);
        let arguments = crate::ligne_de_commande::argument_du_raccourci(id);
        let fichier = chemin_libre(dossier, &nom_de_fichier(&jeu.nom))
            .ok_or("Trop de raccourcis portent déjà ce nom.")?;
        let modele = platform::ModeleRaccourci {
            cible: &launcher,
            arguments: &arguments,
            dossier: travail,
            icone: &jeu.exe,
        };
        platform::ecrire_raccourci(&modele, &fichier)?;
        Ok(fichier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nom_de_jeu_devient_un_nom_de_fichier_valide() {
        assert_eq!(nom_de_fichier("Cité: Néon?"), "Cité Néon");
        assert_eq!(nom_de_fichier("  Hades II... "), "Hades II");
        assert_eq!(nom_de_fichier("a/b\\c|d"), "abcd");
        assert_eq!(nom_de_fichier(""), "Jeu");
        assert_eq!(nom_de_fichier("???"), "Jeu");
        assert_eq!(nom_de_fichier("con"), "Jeu con");
    }
}
