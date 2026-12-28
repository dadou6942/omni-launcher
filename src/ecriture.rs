//! Écriture de `config.json` dans un fil à part : l'enregistrement (copie,
//! sérialisation, écriture et synchronisation disque) ne fige plus l'interface.
//!
//! Le format et l'emplacement du fichier sont ceux de [`Config::sauvegarder`].
//! Si plusieurs enregistrements arrivent pendant qu'un autre s'écrit, seul le
//! plus récent est écrit ensuite : chacun contient toute la bibliothèque.

use crate::config::Config;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

#[derive(Default)]
struct Etat {
    /// Le plus récent des enregistrements qui n'ont pas encore commencé.
    a_ecrire: Option<(Config, PathBuf)>,
    en_cours: bool,
    erreur: Option<String>,
    arret: bool,
}

struct Partage {
    etat: Mutex<Etat>,
    change: Condvar,
}

impl Partage {
    /// Un fil qui a paniqué n'empêche pas de continuer à enregistrer.
    fn verrouiller(&self) -> MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct Ecrivain {
    partage: Arc<Partage>,
    fil: Option<JoinHandle<()>>,
    /// Écrit tout de suite, dans l'appel (essais de l'interface).
    synchrone: bool,
}

impl Ecrivain {
    pub fn nouveau() -> Self {
        let partage = Arc::new(Partage {
            etat: Mutex::new(Etat::default()),
            change: Condvar::new(),
        });
        let du_fil = Arc::clone(&partage);
        let fil = std::thread::Builder::new()
            .name("ecriture".into())
            .spawn(move || boucle(&du_fil))
            .ok();
        if fil.is_none() {
            crate::journal::info(format_args!(
                "Fil d'écriture indisponible : écriture directe"
            ));
        }
        Self {
            synchrone: fil.is_none(),
            partage,
            fil,
        }
    }

    /// Écrit dans l'appel, sans fil : pour les essais, qui relisent le fichier.
    #[cfg(test)]
    pub fn synchrone() -> Self {
        Self {
            partage: Arc::new(Partage {
                etat: Mutex::new(Etat::default()),
                change: Condvar::new(),
            }),
            fil: None,
            synchrone: true,
        }
    }

    /// Demande l'écriture de cette configuration. Rend la main tout de suite.
    pub fn proposer(&self, config: Config, chemin: PathBuf) {
        if self.synchrone {
            if let Err(e) = config.sauvegarder(&chemin) {
                self.partage.verrouiller().erreur = Some(e.to_string());
            }
            return;
        }
        let mut etat = self.partage.verrouiller();
        etat.a_ecrire = Some((config, chemin));
        self.partage.change.notify_all();
    }

    /// Attend que tout ce qui a été proposé soit écrit sur le disque. À appeler
    /// avant de lire le fichier, ou de quitter.
    pub fn vider(&self) {
        let mut etat = self.partage.verrouiller();
        while etat.a_ecrire.is_some() || etat.en_cours {
            etat = self
                .partage
                .change
                .wait(etat)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Le dernier échec d'écriture, une seule fois.
    pub fn prendre_erreur(&self) -> Option<String> {
        self.partage.verrouiller().erreur.take()
    }
}

impl Drop for Ecrivain {
    fn drop(&mut self) {
        self.vider();
        self.partage.verrouiller().arret = true;
        self.partage.change.notify_all();
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

fn boucle(partage: &Partage) {
    loop {
        let (config, chemin) = {
            let mut etat = partage.verrouiller();
            loop {
                if let Some(travail) = etat.a_ecrire.take() {
                    etat.en_cours = true;
                    break travail;
                }
                if etat.arret {
                    return;
                }
                etat = partage.change.wait(etat).unwrap_or_else(|e| e.into_inner());
            }
        };
        let resultat = config.sauvegarder(&chemin);
        let mut etat = partage.verrouiller();
        etat.en_cours = false;
        match resultat {
            Ok(()) => etat.erreur = None,
            Err(e) => etat.erreur = Some(e.to_string()),
        }
        partage.change.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("omni_ecriture_{nom}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn config_avec(taille_tuile: f32) -> Config {
        Config {
            taille_tuile,
            ..Config::default()
        }
    }

    #[test]
    fn proposer_ne_bloque_pas_et_vider_attend_l_ecriture() {
        let d = dossier("vider");
        let chemin = d.join("config.json");
        let ecrivain = Ecrivain::nouveau();

        ecrivain.proposer(config_avec(150.0), chemin.clone());
        ecrivain.vider();

        assert_eq!(Config::charger(&chemin).taille_tuile, 150.0);
        assert_eq!(ecrivain.prendre_erreur(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_derniere_proposition_gagne_quand_elles_se_suivent() {
        let d = dossier("derniere");
        let chemin = d.join("config.json");
        let ecrivain = Ecrivain::nouveau();

        for taille in [90.0, 120.0, 140.0, 180.0, 220.0] {
            ecrivain.proposer(config_avec(taille), chemin.clone());
        }
        ecrivain.vider();

        assert_eq!(Config::charger(&chemin).taille_tuile, 220.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_echec_est_rapporte_une_seule_fois() {
        let d = dossier("echec");
        // Un fichier à la place du dossier parent : l'écriture ne peut pas aboutir.
        let bloquant = d.join("bloquant");
        std::fs::write(&bloquant, "x").unwrap();
        let ecrivain = Ecrivain::nouveau();

        ecrivain.proposer(config_avec(120.0), bloquant.join("config.json"));
        ecrivain.vider();

        assert!(ecrivain.prendre_erreur().is_some());
        assert_eq!(ecrivain.prendre_erreur(), None, "déjà rapporté");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_succes_efface_l_echec_precedent() {
        let d = dossier("remise");
        let bloquant = d.join("bloquant");
        std::fs::write(&bloquant, "x").unwrap();
        let ecrivain = Ecrivain::nouveau();
        ecrivain.proposer(config_avec(120.0), bloquant.join("config.json"));
        ecrivain.vider();
        ecrivain.proposer(config_avec(140.0), d.join("config.json"));
        ecrivain.vider();

        assert_eq!(ecrivain.prendre_erreur(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn fermer_l_ecrivain_termine_ce_qui_est_en_attente() {
        let d = dossier("fermeture");
        let chemin = d.join("config.json");
        {
            let ecrivain = Ecrivain::nouveau();
            ecrivain.proposer(config_avec(180.0), chemin.clone());
        }
        assert_eq!(Config::charger(&chemin).taille_tuile, 180.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn l_ecriture_synchrone_est_visible_aussitot() {
        let d = dossier("synchrone");
        let chemin = d.join("config.json");
        let ecrivain = Ecrivain::synchrone();
        ecrivain.proposer(config_avec(220.0), chemin.clone());
        assert_eq!(Config::charger(&chemin).taille_tuile, 220.0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
