//! Journal de diagnostic : `omni_launcher.log` dans le dossier des données.
//!
//! Sert à comprendre après coup une erreur que l'interface ne montre pas
//! (image illisible, sauvegarde du jour impossible, manette indisponible).
//! Sans appel à [`initialiser`], par exemple dans les tests, rien n'est écrit.

use chrono::Local;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const NOM_FICHIER: &str = "omni_launcher.log";
/// Journal de la session précédente, gardé quand le fichier devient trop gros.
const NOM_ANCIEN: &str = "omni_launcher.log.1";
/// Au-delà, le journal est archivé au démarrage : il ne grossit pas sans fin.
const TAILLE_MAX: u64 = 256 * 1024;

static FICHIER: OnceLock<Mutex<Sortie>> = OnceLock::new();

/// Fichier du journal avec de quoi le faire tourner en cours de session : sans
/// cela, une session très longue (le launcher reste ouvert des jours) le
/// ferait grossir sans limite, la rotation n'ayant lieu qu'au démarrage.
struct Sortie {
    fichier: File,
    chemin: PathBuf,
    ancien: PathBuf,
    ecrits: u64,
    taille_max: u64,
}

impl Sortie {
    fn ouvrir(chemin: PathBuf, ancien: PathBuf, taille_max: u64) -> std::io::Result<Self> {
        let fichier = OpenOptions::new().create(true).append(true).open(&chemin)?;
        let ecrits = fichier.metadata().map_or(0, |m| m.len());
        Ok(Self {
            fichier,
            chemin,
            ancien,
            ecrits,
            taille_max,
        })
    }

    fn ecrire(&mut self, ligne: &str) {
        if self.ecrits > self.taille_max {
            self.tourner();
        }
        if self.fichier.write_all(ligne.as_bytes()).is_ok() {
            self.ecrits += ligne.len() as u64;
        }
    }

    /// Le journal courant devient l'ancien, et un journal neuf prend sa place.
    fn tourner(&mut self) {
        // Rust ouvre les fichiers en partageant la suppression : renommer un
        // fichier ouvert fonctionne sous Windows.
        let _ = fs::remove_file(&self.ancien);
        let _ = fs::rename(&self.chemin, &self.ancien);
        if let Ok(neuf) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.chemin)
        {
            self.fichier = neuf;
        }
        self.ecrits = 0;
    }
}

/// Ouvre le journal dans `dossier`. Un échec est ignoré : le journal ne doit
/// jamais empêcher l'application de démarrer.
pub fn initialiser(dossier: &Path) {
    let chemin = chemin(dossier);
    archiver_si_trop_gros(&chemin, &dossier.join(NOM_ANCIEN), TAILLE_MAX);
    if let Ok(sortie) = Sortie::ouvrir(chemin, dossier.join(NOM_ANCIEN), TAILLE_MAX) {
        let _ = FICHIER.set(Mutex::new(sortie));
    }
}

/// Emplacement du journal pour un dossier de données.
fn chemin(dossier: &Path) -> PathBuf {
    dossier.join(NOM_FICHIER)
}

/// Emplacement du journal, pour l'ouvrir depuis l'application.
pub fn chemin_du_journal(dossier: &Path) -> PathBuf {
    chemin(dossier)
}

/// Texte de la boîte affichée quand la fenêtre ne peut pas s'ouvrir
/// (OpenGL indisponible, pilote graphique absent…).
pub fn message_echec_demarrage(cause: impl Display, journal: &Path) -> String {
    format!(
        "Omni Launcher n'a pas pu ouvrir sa fenêtre.

{cause}

         Vérifiez le pilote de votre carte graphique. Le détail est dans :
{}",
        journal.display()
    )
}

/// Lignes du journal que contient un rapport.
const LIGNES_DU_RAPPORT: usize = 200;

/// Les `n` dernières lignes d'un texte.
fn dernieres_lignes(texte: &str, n: usize) -> String {
    let lignes: Vec<&str> = texte.lines().collect();
    lignes[lignes.len().saturating_sub(n)..].join("\n")
}

/// Texte à joindre à un signalement : la version et la fin du journal.
pub fn rapport(dossier: &Path, version: &str) -> String {
    let contenu = fs::read(chemin(dossier)).unwrap_or_default();
    let journal = String::from_utf8_lossy(&contenu);
    let fin = dernieres_lignes(&journal, LIGNES_DU_RAPPORT);
    let fin = if fin.is_empty() {
        "(journal vide)"
    } else {
        &fin
    };
    format!("Omni Launcher {version}\n\n{fin}\n")
}

pub fn info(message: impl Display) {
    ecrire("INFO", &message);
}

/// Erreur sans conséquence visible : `contexte` dit ce qui était tenté.
pub fn erreur(contexte: &str, cause: impl Display) {
    ecrire("ERREUR", &format_args!("{contexte} : {cause}"));
}

/// Journalise l'erreur d'un résultat et le rend tel quel, pour les endroits
/// où l'échec est toléré.
pub fn noter<T, E: Display>(contexte: &str, resultat: Result<T, E>) -> Result<T, E> {
    if let Err(e) = &resultat {
        erreur(contexte, e);
    }
    resultat
}

/// Supprime un fichier dont l'absence ne gêne personne : un fichier déjà parti
/// est normal, toute autre erreur (verrou, droits) est notée au journal.
/// Renvoie `false` quand le fichier est resté, pour que l'appelant puisse le dire.
pub fn supprimer_fichier(chemin: &Path) -> bool {
    noter_suppression(chemin).is_ok()
}

fn noter_suppression(chemin: &Path) -> std::io::Result<()> {
    match fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => noter(
            "Suppression d'un fichier",
            Err(std::io::Error::new(
                e.kind(),
                format!("{} : {e}", chemin.display()),
            )),
        ),
        _ => Ok(()),
    }
}

fn ecrire(niveau: &str, message: &dyn Display) {
    let Some(verrou) = FICHIER.get() else { return };
    let Ok(mut sortie) = verrou.lock() else {
        return;
    };
    let ligne = formater(&Local::now().format("%Y-%m-%d %H:%M:%S"), niveau, message);
    sortie.ecrire(&ligne);
}

/// Note toute panique dans le journal, y compris celles que le décodage d'images
/// retient (voir `icons::sans_panique`) : sans ce crochet, rien ne resterait.
pub fn installer_crochet_panique() {
    let precedent = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let lieu = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()));
        let texte = decrire_panique(info.payload(), lieu.as_deref());
        // `try_lock` : la panique a pu survenir pendant une écriture du journal.
        if let Some(Ok(mut sortie)) = FICHIER.get().map(|v| v.try_lock()) {
            let date = Local::now().format("%Y-%m-%d %H:%M:%S");
            sortie.ecrire(&formater(&date, "PANIQUE", &texte));
            let _ = sortie.fichier.sync_all();
        }
        precedent(info);
    }));
}

fn decrire_panique(message: &(dyn std::any::Any + Send), lieu: Option<&str>) -> String {
    let texte = message
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| message.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("cause inconnue");
    match lieu {
        Some(lieu) => format!("{texte} ({lieu})"),
        None => texte.to_string(),
    }
}

fn formater(date: &dyn Display, niveau: &str, message: &dyn Display) -> String {
    // Une entrée par ligne, même si le message en contient plusieurs.
    let message = message.to_string().replace(['\r', '\n'], " ");
    format!("{date} [{niveau}] {message}\n")
}

fn archiver_si_trop_gros(chemin: &Path, ancien: &Path, taille_max: u64) {
    let trop_gros = fs::metadata(chemin).is_ok_and(|m| m.len() > taille_max);
    if trop_gros {
        let _ = fs::rename(chemin, ancien);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supprimer_un_fichier_absent_n_est_pas_une_erreur_mais_un_refus_l_est() {
        let dir = std::env::temp_dir().join(format!("omni_test_suppr_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dossier")).unwrap();
        fs::write(dir.join("a.txt"), b"x").unwrap();
        assert!(noter_suppression(&dir.join("a.txt")).is_ok());
        assert!(!dir.join("a.txt").exists());
        assert!(
            noter_suppression(&dir.join("absent.txt")).is_ok(),
            "déjà parti"
        );
        // Un dossier n'est pas un fichier : l'erreur est remontée au journal.
        let erreur = noter_suppression(&dir.join("dossier")).unwrap_err();
        assert!(erreur.to_string().contains("dossier"), "{erreur}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn le_journal_tourne_en_cours_de_session() {
        let dir = std::env::temp_dir().join(format!("omni_test_rotation_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (courant, ancien) = (dir.join("j.log"), dir.join("j.log.1"));
        let mut sortie = Sortie::ouvrir(courant.clone(), ancien.clone(), 100).unwrap();
        for i in 0..30 {
            sortie.ecrire(&format!(
                "ligne numéro {i:02}
"
            ));
        }
        let taille = |p: &Path| fs::metadata(p).map_or(0, |m| m.len());
        assert!(ancien.exists(), "un journal archivé existe");
        assert!(taille(&courant) <= 100 + 30, "le courant reste borné");
        assert!(taille(&ancien) <= 100 + 30, "l'ancien reste borné");
        // La dernière ligne est dans le journal courant.
        assert!(
            fs::read_to_string(&courant)
                .unwrap()
                .contains("ligne numéro 29")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn le_message_d_echec_de_demarrage_donne_la_cause_et_le_journal() {
        let m = message_echec_demarrage("OpenGL indisponible", Path::new("C:/x/omni_launcher.log"));
        assert!(m.contains("OpenGL indisponible"), "{m}");
        assert!(m.contains("omni_launcher.log"), "{m}");
        assert!(m.contains("pas pu ouvrir sa fenêtre"), "{m}");
    }

    #[test]
    fn le_rapport_garde_la_version_et_la_fin_du_journal() {
        let dir = std::env::temp_dir().join(format!("omni_test_rapport_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(rapport(&dir, "1.2.3").contains("(journal vide)"));
        let lignes: Vec<String> = (0..LIGNES_DU_RAPPORT + 50)
            .map(|i| format!("ligne {i}"))
            .collect();
        fs::write(chemin_du_journal(&dir), lignes.join("\n")).unwrap();
        let r = rapport(&dir, "1.2.3");
        assert!(r.starts_with("Omni Launcher 1.2.3"));
        assert!(r.contains(&format!("ligne {}", LIGNES_DU_RAPPORT + 49)));
        assert!(
            !r.contains("ligne 49\n"),
            "les premières lignes sont coupées"
        );
        assert_eq!(
            r.lines().filter(|l| l.starts_with("ligne ")).count(),
            LIGNES_DU_RAPPORT
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn une_panique_dit_quoi_et_ou() {
        let message: Box<dyn std::any::Any + Send> = Box::new("index hors limites");
        assert_eq!(
            decrire_panique(message.as_ref(), Some("src/icons.rs:124")),
            "index hors limites (src/icons.rs:124)"
        );
        let formate: Box<dyn std::any::Any + Send> = Box::new(String::from("valeur 3"));
        assert_eq!(decrire_panique(formate.as_ref(), None), "valeur 3");
        let autre: Box<dyn std::any::Any + Send> = Box::new(42_u8);
        assert_eq!(decrire_panique(autre.as_ref(), None), "cause inconnue");
    }

    #[test]
    fn une_entree_par_ligne() {
        assert_eq!(
            formater(&"2024-01-02 03:04:05", "ERREUR", &"a\r\nb"),
            "2024-01-02 03:04:05 [ERREUR] a  b\n"
        );
    }

    #[test]
    fn journal_trop_gros_archive() {
        let dir = std::env::temp_dir().join(format!("omni_test_journal_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (courant, ancien) = (chemin(&dir), dir.join(NOM_ANCIEN));
        fs::write(&courant, "0123456789").unwrap();

        archiver_si_trop_gros(&courant, &ancien, 10);
        assert!(
            courant.exists() && !ancien.exists(),
            "taille limite tolérée"
        );

        archiver_si_trop_gros(&courant, &ancien, 9);
        assert!(!courant.exists());
        assert_eq!(fs::read_to_string(&ancien).unwrap(), "0123456789");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sans_initialisation_rien_n_est_ecrit() {
        // Ne doit ni paniquer ni créer de fichier.
        info("démarrage");
        erreur("essai", "cause");
        assert_eq!(noter::<u8, &str>("essai", Err("cause")), Err("cause"));
        assert_eq!(noter::<u8, &str>("essai", Ok(1)), Ok(1));
    }
}
