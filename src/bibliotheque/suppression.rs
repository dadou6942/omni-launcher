//! Garde-fous avant d'envoyer le dossier d'un jeu à la corbeille.

use super::*;

impl Bibliotheque {
    /// Garde-fous avant d'envoyer un dossier à la corbeille.
    pub fn verifier_suppression(&self, jeu: &Jeu) -> Result<PathBuf, String> {
        if jeu.fichier.is_some() {
            return Err(
                "Ce jeu est un fichier ouvert par un programme : le supprimer du disque \
                 enverrait le programme à la corbeille. Retirez-le du launcher, ou supprimez \
                 son fichier à la main."
                    .into(),
            );
        }
        let cible = jeu.cible_corbeille();

        if !cible.exists() {
            return Err("Le dossier du jeu n'existe plus sur le disque.".into());
        }
        if !cible.is_absolute() {
            return Err("Chemin relatif refusé par sécurité.".into());
        }
        // Un « .. » pourrait contourner la comparaison avec les dossiers protégés.
        if cible
            .components()
            .any(|c| matches!(c, Component::ParentDir))
        {
            return Err("Chemin avec « .. » refusé par sécurité.".into());
        }
        // Une jonction, un lien ou un nom court (8.3) peut désigner un tout autre
        // dossier que celui écrit : les garde-fous jugent aussi l'emplacement réel.
        let reel = chemin_reel(&cible);
        let profondeur = |c: &Path| {
            c.components()
                .filter(|c| matches!(c, Component::Normal(_)))
                .count()
        };
        if profondeur(&cible).min(profondeur(&reel)) < 2 {
            return Err(format!(
                "« {} » est trop proche de la racine du disque.",
                cible.display()
            ));
        }
        if !est_dans(&jeu.exe, &cible) {
            return Err("L'exécutable n'est pas dans le dossier ciblé.".into());
        }

        if self.est_protege(&cible) || self.est_protege(&reel) {
            return Err(format!("« {} » est un dossier protégé.", cible.display()));
        }

        // Un autre jeu de la bibliothèque partage-t-il ce dossier ?
        let partage = self
            .config
            .jeux
            .iter()
            .any(|j| j.id != jeu.id && est_dans(&j.exe, &cible) && cible.is_dir());
        if partage {
            return Err("D'autres jeux de la bibliothèque se trouvent dans ce dossier.".into());
        }
        // Des jeux que la bibliothèque ne connaît pas partent aussi avec lui.
        if cible.is_dir() && scan::contient_plusieurs_jeux(&cible) {
            return Err(
                "Ce dossier réunit plusieurs jeux : les envoyer tous à la corbeille serait une erreur. Supprimez-le à la main si c'est bien ce que vous voulez."
                    .into(),
            );
        }
        Ok(cible)
    }

    /// `true` si `cible` est un dossier protégé, en contient un, ou se trouve
    /// dans le dossier de Windows.
    pub(super) fn est_protege(&self, cible: &Path) -> bool {
        let cle = cle_normalisee(cible);
        let contient = |p: &Path| {
            let cp = cle_normalisee(p);
            cle == cp || cp.starts_with(&format!("{cle}\\"))
        };
        let dans = |p: &Path| cle.starts_with(&format!("{}\\", cle_normalisee(p)));

        let windir = std::env::var_os("WINDIR").map(PathBuf::from);
        if windir.as_deref().is_some_and(dans) {
            return true;
        }
        self.dossiers_proteges().iter().any(|p| contient(p))
    }

    /// Dossiers qui ne doivent jamais partir à la corbeille, ni eux ni un de
    /// leurs parents.
    pub(super) fn dossiers_proteges(&self) -> Vec<PathBuf> {
        let mut proteges: Vec<PathBuf> = vec![self.dossiers.racine.clone()];
        if let Some(d) = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf))
        {
            proteges.push(d);
        }
        for var in [
            "USERPROFILE",
            "HOME",
            "PROGRAMFILES",
            "PROGRAMFILES(X86)",
            "PROGRAMDATA",
            "APPDATA",
            "LOCALAPPDATA",
            "WINDIR",
            "PUBLIC",
            "ONEDRIVE",
        ] {
            if let Some(v) = std::env::var_os(var) {
                proteges.push(PathBuf::from(v));
            }
        }
        if let Some(profil) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            proteges.extend(DOSSIERS_DU_PROFIL.iter().map(|d| profil.join(d)));
        }
        proteges.extend(platform::dossiers_connus());
        for d in self.dossiers_de_jeux() {
            proteges.push(scan::resoudre_racine(&d));
            proteges.push(d);
        }
        // Un dossier protégé peut lui-même être une jonction : on protège aussi
        // l'endroit où il mène.
        let reels: Vec<PathBuf> = proteges
            .iter()
            .map(|p| chemin_reel(p))
            .filter(|r| !proteges.contains(r))
            .collect();
        proteges.extend(reels);
        proteges
    }
}

/// Dossiers usuels du profil Windows, protégés de la suppression.
const DOSSIERS_DU_PROFIL: [&str; 9] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures",
    "Music",
    "Videos",
    "Saved Games",
    "AppData",
    "OneDrive",
];
