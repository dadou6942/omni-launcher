//! Suivi d'une partie pour mesurer le temps de jeu.
//!
//! On ne garde pas la main sur le processus lancé : beaucoup de jeux passent
//! par un petit lanceur qui démarre le vrai jeu puis se ferme. On surveille
//! donc tous les processus dont l'exécutable se trouve dans le dossier du jeu.

use crate::config::{cle_chemin, maintenant};
use crate::platform::Processus;
use eframe::egui;
use std::collections::HashSet;
use std::path::{Component, Path};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Temps laissé au jeu pour apparaître (lanceurs, mises à jour, UAC…).
const DELAI_DETECTION: Duration = Duration::from_secs(90);
const INTERVALLE: Duration = Duration::from_secs(3);
/// Durée pendant laquelle un relevé des processus sert à toutes les parties :
/// plusieurs parties simultanées ne rouvrent pas chacune tous les processus.
const VALIDITE_RELEVE: Duration = Duration::from_millis(1500);
/// Relevés consécutifs sans processus avant de considérer la partie finie :
/// tolère un lanceur qui passe la main au jeu.
const ABSENCES_AVANT_FIN: u32 = 4;
/// Un jeu vu moins longtemps que cela qui disparaît passe sans doute la main
/// (Steam, OnlineFix… ferment le jeu et le relancent, parfois après le
/// démarrage de Steam) : on l'attend alors jusqu'à [`DELAI_DETECTION`].
const DUREE_RELAIS_MAX: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MsgPartie {
    /// Le jeu tourne (horodatage Unix de la détection).
    Debut(u64),
    Fin {
        debut: u64,
        fin: u64,
    },
    /// Aucun processus du jeu n'est apparu : temps non mesurable.
    NonDetectee,
}

/// Ce qui identifie les processus d'un jeu.
#[derive(Debug, Clone)]
pub struct Cible {
    exe: String,
    dossier: Option<String>,
    /// Processus qui tournaient déjà avant le lancement (un client comme Steam
    /// dans le même dossier, par exemple) : ils ne comptent pas. Le PID est
    /// accompagné de l'instant de création : un PID réutilisé par le jeu pour un
    /// nouveau processus ne doit pas le rendre invisible.
    ignores: HashSet<(u32, u64)>,
}

impl Cible {
    pub fn nouvelle(exe: &Path, dossier: Option<&Path>) -> Self {
        let windir = std::env::var_os("WINDIR").map(|w| dossier_cle(Path::new(&w)));
        Self {
            exe: cle_chemin(exe),
            // Un dossier trop proche de la racine, ou celui de Windows, attraperait
            // n'importe quel processus : on se contente alors de l'exe exact.
            dossier: dossier
                .filter(|d| {
                    d.components()
                        .filter(|c| matches!(c, Component::Normal(_)))
                        .count()
                        >= 2
                })
                .map(dossier_cle)
                .filter(|d| windir.as_ref().is_none_or(|w| !d.starts_with(w.as_str()))),
            ignores: HashSet::new(),
        }
    }

    /// À appeler juste avant le lancement, avec les processus actifs.
    pub fn ignorer_existants(&mut self, actifs: &[Processus]) {
        self.ignores = actifs
            .iter()
            .filter(|p| self.correspond(p))
            .map(|p| (p.pid, p.creation))
            .collect();
    }

    pub fn correspond(&self, processus: &Processus) -> bool {
        if self.ignores.contains(&(processus.pid, processus.creation)) {
            return false;
        }
        let cle = cle_chemin(&processus.chemin);
        cle == self.exe || self.dossier.as_ref().is_some_and(|d| cle.starts_with(d))
    }
}

/// Clé d'un dossier terminée par un séparateur, pour tester l'inclusion.
fn dossier_cle(d: &Path) -> String {
    format!("{}\\", cle_chemin(d).trim_end_matches('\\'))
}

/// Lance la surveillance dans un thread. Les messages arrivent dans l'ordre
/// `Debut` puis `Fin`, ou bien `NonDetectee` seul. Le second résultat donne le
/// dernier instant où le jeu a été vu actif : si le launcher se ferme avant la
/// conclusion, la durée s'arrête là et n'inclut pas l'attente de détection.
pub fn surveiller(cible: Cible, ctx: egui::Context) -> (Receiver<MsgPartie>, Arc<AtomicU64>) {
    let (tx, rx) = channel();
    let dernier_vu = Arc::new(AtomicU64::new(0));
    let partage = Arc::clone(&dernier_vu);
    std::thread::spawn(move || {
        let mut suivi = Suivi::nouveau(Instant::now());
        loop {
            let actif = releve_partage().iter().any(|p| cible.correspond(p));
            let horloge = maintenant();
            if actif {
                partage.store(horloge, Ordering::Relaxed);
            }
            let msg = suivi.releve(actif, horloge, Instant::now());
            let fini = matches!(msg, Some(MsgPartie::Fin { .. } | MsgPartie::NonDetectee));
            if let Some(m) = msg {
                if tx.send(m).is_err() {
                    return; // Le launcher a été fermé.
                }
                ctx.request_repaint();
            }
            if fini {
                return;
            }
            std::thread::sleep(INTERVALLE);
        }
    });
    (rx, dernier_vu)
}

type ReleveEnCache = Option<(Instant, Arc<Vec<Processus>>)>;

/// Relevé des processus, partagé entre les parties en cours.
fn releve_partage() -> Arc<Vec<Processus>> {
    static CACHE: Mutex<ReleveEnCache> = Mutex::new(None);
    releve_avec_cache(&CACHE, Instant::now(), crate::platform::processus_actifs)
}

/// Renvoie le relevé en cache s'il a moins de [`VALIDITE_RELEVE`], sinon en
/// prend un nouveau. Le verrou reste tenu pendant la prise : un second fil qui
/// arrive en même temps attend et réutilise le résultat au lieu d'en refaire un.
fn releve_avec_cache(
    cache: &Mutex<ReleveEnCache>,
    maintenant: Instant,
    prendre: impl FnOnce() -> Vec<Processus>,
) -> Arc<Vec<Processus>> {
    let mut garde = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((pris_a, releve)) = garde.as_ref()
        && maintenant.saturating_duration_since(*pris_a) < VALIDITE_RELEVE
    {
        return Arc::clone(releve);
    }
    let releve = Arc::new(prendre());
    *garde = Some((maintenant, Arc::clone(&releve)));
    releve
}

/// Machine à états de la surveillance, séparée du thread pour être testable.
struct Suivi {
    lancement: Instant,
    debut: Option<u64>,
    dernier_vu: u64,
    absences: u32,
}

impl Suivi {
    fn nouveau(lancement: Instant) -> Self {
        Self {
            lancement,
            debut: None,
            dernier_vu: 0,
            absences: 0,
        }
    }

    fn releve(&mut self, actif: bool, horloge: u64, instant: Instant) -> Option<MsgPartie> {
        match (actif, self.debut) {
            (true, None) => {
                self.debut = Some(horloge);
                self.dernier_vu = horloge;
                Some(MsgPartie::Debut(horloge))
            }
            (true, Some(_)) => {
                self.dernier_vu = horloge;
                self.absences = 0;
                None
            }
            (false, None) => (instant.duration_since(self.lancement) > DELAI_DETECTION)
                .then_some(MsgPartie::NonDetectee),
            (false, Some(debut)) => {
                self.absences += 1;
                let vu_brievement = self.dernier_vu.saturating_sub(debut) < DUREE_RELAIS_MAX;
                let relais_expire =
                    horloge.saturating_sub(self.dernier_vu) >= DELAI_DETECTION.as_secs();
                (self.absences >= ABSENCES_AVANT_FIN && (!vu_brievement || relais_expire))
                    .then_some(MsgPartie::Fin {
                        debut,
                        fin: self.dernier_vu.max(debut),
                    })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn proc_cree_a(pid: u32, chemin: &Path, creation: u64) -> Processus {
        Processus {
            pid,
            chemin: chemin.to_path_buf(),
            creation,
        }
    }

    fn proc(pid: u32, chemin: &Path) -> Processus {
        proc_cree_a(pid, chemin, 0)
    }

    #[test]
    fn le_releve_des_processus_est_partage_entre_les_parties() {
        let cache = Mutex::new(None);
        let appels = std::cell::Cell::new(0);
        let prendre = || {
            appels.set(appels.get() + 1);
            vec![proc(1, Path::new("C:/a.exe"))]
        };
        let t0 = Instant::now();
        let premier = releve_avec_cache(&cache, t0, prendre);
        // Une seconde partie, 1 s plus tard : même relevé, sans nouvel appel.
        let second = releve_avec_cache(&cache, t0 + Duration::from_secs(1), prendre);
        assert_eq!(appels.get(), 1);
        assert!(Arc::ptr_eq(&premier, &second));
        // Passé la validité, un relevé neuf est pris.
        releve_avec_cache(&cache, t0 + VALIDITE_RELEVE, prendre);
        assert_eq!(appels.get(), 2);
    }

    #[test]
    fn correspondance_par_dossier_et_par_exe() {
        let c = Cible::nouvelle(
            Path::new("D:/Jeux/Hades/Launcher.exe"),
            Some(Path::new("D:/Jeux/Hades")),
        );
        assert!(c.correspond(&proc(1, Path::new("d:\\jeux\\hades\\x64\\Hades.exe"))));
        assert!(c.correspond(&proc(1, Path::new("D:\\Jeux\\Hades\\Launcher.exe"))));
        assert!(!c.correspond(&proc(1, Path::new("D:\\Jeux\\Hades II\\Hades2.exe"))));
        assert!(!c.correspond(&proc(1, Path::new("C:\\Windows\\explorer.exe"))));
    }

    #[test]
    fn processus_deja_lances_ignores_par_pid() {
        let mut c = Cible::nouvelle(
            Path::new("C:/Steam/outils/jeu.exe"),
            Some(Path::new("C:/Steam/outils")),
        );
        c.ignorer_existants(&[
            proc(10, Path::new("C:/Steam/outils/client.exe")),
            proc(11, Path::new("C:/Steam/outils/jeu.exe")),
            proc(12, Path::new("C:/Windows/explorer.exe")),
        ]);
        assert!(!c.correspond(&proc(10, Path::new("c:\\steam\\outils\\CLIENT.exe"))));
        assert!(!c.correspond(&proc(11, Path::new("C:/Steam/outils/jeu.exe"))));
        // Une nouvelle instance du même exe compte, elle.
        assert!(c.correspond(&proc(20, Path::new("C:/Steam/outils/jeu.exe"))));
    }

    #[test]
    fn un_pid_reutilise_par_le_jeu_n_est_pas_ignore() {
        let mut c = Cible::nouvelle(
            Path::new("C:/Steam/outils/jeu.exe"),
            Some(Path::new("C:/Steam/outils")),
        );
        let client = Path::new("C:/Steam/outils/client.exe");
        c.ignorer_existants(&[proc_cree_a(10, client, 1000)]);
        // Même PID, même instant de création : c'est bien le processus d'avant.
        assert!(!c.correspond(&proc_cree_a(10, client, 1000)));
        // Le client s'est fermé et Windows a donné son PID au jeu : il compte.
        assert!(c.correspond(&proc_cree_a(10, Path::new("C:/Steam/outils/jeu.exe"), 5000)));
    }

    #[test]
    fn dossier_trop_court_ignore() {
        let c = Cible::nouvelle(Path::new("D:/Jeux/jeu.exe"), Some(Path::new("D:/Jeux")));
        assert!(c.correspond(&proc(1, Path::new("D:/Jeux/jeu.exe"))));
        assert!(!c.correspond(&proc(1, Path::new("D:/Jeux/autre.exe"))));
    }

    #[cfg(windows)]
    #[test]
    fn dossier_de_windows_ignore() {
        let windir = PathBuf::from(std::env::var_os("WINDIR").unwrap());
        let sys = windir.join("System32");
        let c = Cible::nouvelle(&sys.join("cmd.exe"), Some(&sys));
        assert!(c.correspond(&proc(1, &sys.join("cmd.exe"))));
        assert!(!c.correspond(&proc(1, &sys.join("svchost.exe"))));
    }

    #[test]
    fn partie_complete_avec_passage_de_relais() {
        let t0 = Instant::now();
        let mut s = Suivi::nouveau(t0);
        assert_eq!(s.releve(false, 100, t0), None);
        assert_eq!(s.releve(true, 103, t0), Some(MsgPartie::Debut(103)));
        assert_eq!(s.releve(true, 200, t0), None);
        // Le lanceur se ferme, le jeu reprend juste après : pas de fin.
        assert_eq!(s.releve(false, 203, t0), None);
        assert_eq!(s.releve(true, 206, t0), None);
        for h in [300, 303, 306] {
            assert_eq!(s.releve(false, h, t0), None);
        }
        assert_eq!(
            s.releve(false, 309, t0),
            Some(MsgPartie::Fin {
                debut: 103,
                fin: 206
            })
        );
    }

    #[test]
    fn une_horloge_qui_recule_ne_donne_ni_debordement_ni_duree_negative() {
        let t0 = Instant::now();
        let mut s = Suivi::nouveau(t0);
        assert_eq!(s.releve(true, 5000, t0), Some(MsgPartie::Debut(5000)));
        // Changement d'heure : l'horloge revient 1 h en arrière.
        assert_eq!(s.releve(true, 1400, t0), None);
        // Le jeu paraît n'avoir été vu qu'un instant : la fin n'est confirmée
        // qu'après le délai de relais, comme pour une partie très courte.
        let fin_annoncee = (1403..1600).step_by(3).find_map(|h| s.releve(false, h, t0));
        let Some(MsgPartie::Fin { debut, fin }) = fin_annoncee else {
            panic!("la partie devait se terminer");
        };
        assert_eq!(debut, 5000);
        // Ni débordement ni durée négative : au pire une partie de 0 seconde.
        assert!(fin >= debut, "fin {fin} avant le début {debut}");
        assert_eq!(fin.saturating_sub(debut), 0);
    }

    #[test]
    fn relance_lente_par_steam_meme_partie() {
        // Le jeu se ferme au bout de 7 s, Steam le relance 40 s plus tard.
        let t0 = Instant::now();
        let mut s = Suivi::nouveau(t0);
        assert_eq!(s.releve(true, 1000, t0), Some(MsgPartie::Debut(1000)));
        assert_eq!(s.releve(true, 1007, t0), None);
        for h in (1010..1047).step_by(3) {
            assert_eq!(s.releve(false, h, t0), None, "fin prématurée à {h}");
        }
        assert_eq!(s.releve(true, 1050, t0), None);
        assert_eq!(s.releve(true, 3000, t0), None);
        for h in [3003, 3006, 3009] {
            assert_eq!(s.releve(false, h, t0), None);
        }
        assert_eq!(
            s.releve(false, 3012, t0),
            Some(MsgPartie::Fin {
                debut: 1000,
                fin: 3000
            })
        );
    }

    #[test]
    fn partie_courte_finit_apres_le_delai_de_relais() {
        let t0 = Instant::now();
        let mut s = Suivi::nouveau(t0);
        assert_eq!(s.releve(true, 1000, t0), Some(MsgPartie::Debut(1000)));
        assert_eq!(s.releve(true, 1020, t0), None);
        let limite = 1020 + DELAI_DETECTION.as_secs();
        let mut h = 1023;
        while h < limite {
            assert_eq!(s.releve(false, h, t0), None);
            h += 3;
        }
        assert_eq!(
            s.releve(false, h, t0),
            Some(MsgPartie::Fin {
                debut: 1000,
                fin: 1020
            })
        );
    }

    #[test]
    fn jeu_jamais_vu() {
        let t0 = Instant::now();
        let mut s = Suivi::nouveau(t0);
        assert_eq!(s.releve(false, 0, t0 + Duration::from_secs(10)), None);
        assert_eq!(
            s.releve(false, 0, t0 + DELAI_DETECTION + Duration::from_secs(1)),
            Some(MsgPartie::NonDetectee)
        );
    }
}
