//! Emplacements des données de l'application, et repli quand le dossier
//! voulu n'est pas inscriptible.

use super::*;

/// Emplacements des données de l'application.
#[derive(Debug, Clone)]
pub struct Dossiers {
    pub racine: PathBuf,
    pub config: PathBuf,
    pub icones: PathBuf,
    pub cache: PathBuf,
    pub sauvegardes: PathBuf,
    pub jaquettes: PathBuf,
    /// Clé SteamGridDB, hors de `config.json` pour ne se retrouver ni dans
    /// les sauvegardes ni dans les exports.
    pub cle_api: PathBuf,
    /// Taille et position de la fenêtre (eframe), à côté des autres données :
    /// par défaut eframe les range dans %APPDATA%, hors du mode portable.
    pub fenetre: PathBuf,
    /// Renseigné quand `donnees\` à côté de l'exe n'a pas pu servir.
    pub repli: Option<Repli>,
}

/// Endroit de secours choisi quand `donnees\` n'est pas inscriptible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repli {
    AppData,
    /// Dernier recours : le nettoyage de Windows peut supprimer ces données.
    Temp,
}

impl Repli {
    /// Message pour l'utilisateur, avec l'endroit réellement utilisé.
    pub fn message(self, racine: &Path) -> String {
        match self {
            Repli::AppData => format!(
                "Le dossier « donnees » à côté du programme n'est pas accessible en écriture :                  vos données sont dans {}.",
                racine.display()
            ),
            Repli::Temp => format!(
                "Aucun dossier de données n'est accessible en écriture : vos données sont dans                  le dossier temporaire {} et peuvent disparaître au nettoyage de Windows.",
                racine.display()
            ),
        }
    }
}

/// Choisit où ranger les données : `donnees\` près de l'exe, sinon `%APPDATA%`,
/// sinon le dossier temporaire. Le test d'écriture est passé en paramètre.
pub(super) fn choisir_racine(
    pres_exe: Option<PathBuf>,
    appdata: Option<PathBuf>,
    temp: PathBuf,
    inscriptible: impl Fn(&Path) -> bool,
) -> (PathBuf, Option<Repli>) {
    if let Some(d) = pres_exe.filter(|d| inscriptible(d)) {
        return (d, None);
    }
    if let Some(d) = appdata
        .map(|a| a.join("OmniLauncher"))
        .filter(|d| inscriptible(d))
    {
        return (d, Some(Repli::AppData));
    }
    (temp.join("OmniLauncher"), Some(Repli::Temp))
}

impl Dossiers {
    /// Mode portable : `donnees/` à côté de l'exécutable. Si ce dossier n'est
    /// pas accessible en écriture (ex. Program Files), repli sur %APPDATA%.
    pub fn detecter() -> Self {
        let pres_exe = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("donnees")));

        let (racine, repli) = choisir_racine(
            pres_exe,
            std::env::var_os("APPDATA").map(PathBuf::from),
            std::env::temp_dir(),
            dossier_inscriptible,
        );
        Self {
            repli,
            ..Self::depuis_racine(racine)
        }
    }

    pub fn depuis_racine(racine: PathBuf) -> Self {
        let d = Self {
            config: racine.join("config.json"),
            icones: racine.join("icones"),
            cache: racine.join("cache_icones"),
            sauvegardes: racine.join("sauvegardes"),
            jaquettes: racine.join("jaquettes"),
            cle_api: racine.join("cle_steamgriddb.txt"),
            fenetre: racine.join("fenetre.ron"),
            repli: None,
            racine,
        };
        for dossier in [&d.icones, &d.cache, &d.sauvegardes, &d.jaquettes] {
            let _ = journal::noter(
                "Création d'un dossier de données",
                fs::create_dir_all(dossier),
            );
        }
        d
    }
}

fn dossier_inscriptible(d: &Path) -> bool {
    if fs::create_dir_all(d).is_err() {
        return false;
    }
    let test = d.join(".test_ecriture");
    let ok = fs::write(&test, b"ok").is_ok();
    let _ = fs::remove_file(&test);
    ok
}
