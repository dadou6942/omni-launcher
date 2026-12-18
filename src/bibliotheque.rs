//! Couche métier : la bibliothèque de jeux et ses opérations. Elle ne dépend
//! pas de l'interface : le mode bureau et le mode plein écran appellent les
//! mêmes fonctions.

mod groupe;
mod retrait;
mod scans;

pub use groupe::plage;
pub use retrait::{Retrait, resume_pertes};

use crate::config::{Config, Dossiers, Jeu, Statut, Tri, cle_chemin, maintenant};
use crate::icons::Genre;
use crate::journal;
use crate::partie::Cible;
use crate::platform;
use crate::scan::{self, Candidat};
use crate::texte::{cle_de_tri, sans_accents};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

/// Partie de la bibliothèque affichée.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Tout,
    Recents,
    Favoris,
    /// Une collection est un tag.
    Collection(String),
    /// Une collection calculée à partir des données existantes.
    Intelligente(Intelligente),
}

/// Durée de « Joués cette semaine », en secondes.
const SEMAINE: u64 = 7 * 86_400;

/// Collections calculées, sans tag ni champ de plus dans `config.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intelligente {
    /// Aucun lancement enregistré.
    JamaisLances,
    /// Commencés, pas finis : le statut « En cours ».
    AFinir,
    JoueesCetteSemaine,
    Terminees,
}

impl Intelligente {
    pub const TOUTES: [Intelligente; 4] = [
        Intelligente::JamaisLances,
        Intelligente::AFinir,
        Intelligente::JoueesCetteSemaine,
        Intelligente::Terminees,
    ];

    pub fn libelle(self) -> &'static str {
        match self {
            Intelligente::JamaisLances => "Jamais lancés",
            Intelligente::AFinir => "À finir",
            Intelligente::JoueesCetteSemaine => "Joués cette semaine",
            Intelligente::Terminees => "Terminés",
        }
    }

    /// Statut que la collection reprend tel quel, s'il y en a un : la liste
    /// de ce statut montre déjà les mêmes jeux.
    pub fn statut(self) -> Option<Statut> {
        match self {
            Intelligente::AFinir => Some(Statut::EnCours),
            Intelligente::Terminees => Some(Statut::Termine),
            Intelligente::JamaisLances | Intelligente::JoueesCetteSemaine => None,
        }
    }

    pub fn contient(self, jeu: &Jeu, maintenant: u64) -> bool {
        match self {
            Intelligente::JamaisLances => jeu.nb_lancements == 0 && jeu.dernier_lancement.is_none(),
            Intelligente::AFinir | Intelligente::Terminees => Some(jeu.statut) == self.statut(),
            Intelligente::JoueesCetteSemaine => jeu
                .dernier_lancement
                .is_some_and(|t| maintenant.saturating_sub(t) <= SEMAINE),
        }
    }
}

/// Critères d'affichage d'une liste de jeux.
#[derive(Debug, Clone, Copy)]
pub struct Filtre<'a> {
    pub section: &'a Section,
    pub recherche: &'a str,
    pub statut: Option<Statut>,
}

/// Pourquoi un jeu n'a pas pu démarrer.
#[derive(Debug, PartialEq, Eq)]
pub enum ErreurLancement {
    JeuInconnu,
    Introuvable,
    Refus { nom: String, raison: String },
}

/// Un jeu dont le dossier de suppression est peut-être celui d'une collection.
#[derive(Debug, Clone)]
pub struct AReparer {
    id: u64,
    dossier: PathBuf,
    exe: PathBuf,
}

/// Nouveau dossier d'un jeu, calculé hors du fil d'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reparation {
    id: u64,
    ancien: PathBuf,
    nouveau: PathBuf,
}

#[cfg(test)]
impl Reparation {
    pub fn pour_test(id: u64, ancien: PathBuf, nouveau: PathBuf) -> Self {
        Self {
            id,
            ancien,
            nouveau,
        }
    }
}

/// Parcourt les dossiers pour retrouver celui de chaque jeu. Lent (jusqu'à
/// 200 000 entrées par jeu) : à lancer dans un fil.
pub fn calculer_reparations(jeux: Vec<AReparer>) -> Vec<Reparation> {
    jeux.into_iter()
        .filter(|j| j.dossier.is_dir())
        .filter_map(|j| {
            let nouveau = scan::dossier_du_jeu(&j.dossier, &j.exe)?;
            (nouveau != j.dossier).then_some(Reparation {
                id: j.id,
                ancien: j.dossier,
                nouveau,
            })
        })
        .collect()
}

/// Jeu lancé : de quoi suivre la partie.
pub struct Lancement {
    pub nom: String,
    pub cible: Cible,
}

/// Bilan d'un ajout de jeux.
#[derive(Debug, PartialEq, Eq)]
pub struct Ajout {
    /// Identifiants des nouveaux jeux.
    pub ids: Vec<u64>,
    pub dernier_nom: String,
}

pub struct Bibliotheque {
    pub dossiers: Dossiers,
    pub config: Config,
    /// Jeux dont l'exécutable n'existe plus.
    pub manquants: HashSet<u64>,
    /// Renseigné quand `config.json` existait sans pouvoir être lu : toute
    /// écriture est alors refusée, elle remplacerait la vraie bibliothèque
    /// par celle, vide, de cette session.
    pub ecriture_bloquee: Option<String>,
}

impl Bibliotheque {
    pub fn nouvelle(dossiers: Dossiers, config: Config) -> Self {
        let mut bib = Self {
            dossiers,
            config,
            manquants: HashSet::new(),
            ecriture_bloquee: None,
        };
        bib.verifier_manquants();
        bib
    }

    pub fn sauver(&self) -> std::io::Result<()> {
        if let Some(raison) = &self.ecriture_bloquee {
            return Err(std::io::Error::other(format!(
                "config.json n'a pas pu être lu au démarrage ({raison}), \
                 il n'est pas remplacé pour ne pas perdre la bibliothèque"
            )));
        }
        self.config.sauvegarder(&self.dossiers.config)
    }

    /// Réparation des jeux importés depuis un dossier qui regroupait plusieurs
    /// jeux (`collection/1234/Jeu/jeu.exe`) : ce dossier servait de cible de
    /// suppression et de suivi pour tous. Une seule fois, après la migration de
    /// la configuration. Cette première étape, rapide, relève les jeux à examiner ;
    /// le parcours des dossiers (`calculer_reparations`) se fait dans un fil.
    pub fn jeux_a_reparer(&mut self) -> Vec<AReparer> {
        if !std::mem::take(&mut self.config.dossiers_a_reparer) {
            return Vec::new();
        }
        self.config
            .jeux
            .iter()
            .filter_map(|j| {
                let dossier = j.cible_suppression.clone()?;
                let exe_profond = j
                    .exe
                    .strip_prefix(&dossier)
                    .is_ok_and(|r| r.components().count() > 1);
                exe_profond.then(|| AReparer {
                    id: j.id,
                    dossier,
                    exe: j.exe.clone(),
                })
            })
            .collect()
    }

    /// Applique les réparations calculées, sauf pour un jeu dont la cible a
    /// changé entre-temps (modifiée par l'utilisateur) : sa valeur prime.
    /// Renvoie le nombre de jeux corrigés.
    pub fn appliquer_reparations(&mut self, reparations: Vec<Reparation>) -> usize {
        let mut corriges = 0;
        for r in reparations {
            if let Some(j) = self.config.jeu_mut(r.id)
                && j.cible_suppression.as_ref() == Some(&r.ancien)
            {
                j.cible_suppression = Some(r.nouveau);
                corriges += 1;
            }
        }
        corriges
    }

    pub fn jeu(&self, id: u64) -> Option<&Jeu> {
        self.config.jeux.iter().find(|j| j.id == id)
    }

    pub fn verifier_manquants(&mut self) {
        self.manquants = self.jeux_introuvables().map(|j| j.id).collect();
    }

    // ------------------------------------------------------------------
    // Listes
    // ------------------------------------------------------------------

    /// Jeux filtrés (recherche sur le nom et les tags) et triés. La section
    /// Récents suit toujours l'ordre des derniers lancements.
    pub fn lister(&self, filtre: Filtre<'_>) -> Vec<u64> {
        self.lister_jeux(filtre).into_iter().map(|j| j.id).collect()
    }

    /// Comme [`Self::lister`], sans repasser par les identifiants.
    pub fn lister_jeux(&self, filtre: Filtre<'_>) -> Vec<&Jeu> {
        let termes: Vec<String> = filtre
            .recherche
            .split_whitespace()
            .map(sans_accents)
            .collect();

        let maintenant = maintenant();
        let mut jeux: Vec<&Jeu> = self
            .config
            .jeux
            .iter()
            .filter(|j| match filtre.section {
                Section::Tout => true,
                Section::Recents => j.dernier_lancement.is_some(),
                Section::Favoris => j.favori,
                Section::Collection(t) => j.a_tag(t),
                Section::Intelligente(i) => i.contient(j, maintenant),
            })
            .filter(|j| filtre.statut.is_none_or(|s| j.statut == s))
            .filter(|j| correspond_a_la_recherche(j, &termes))
            .collect();

        let tri = match filtre.section {
            Section::Recents => Tri::DernierLancement,
            _ => self.config.tri,
        };
        // Les clés sont calculées une fois par jeu, pas à chaque comparaison.
        match tri {
            Tri::Nom => jeux.sort_by_cached_key(|j| cle_de_tri(&j.nom)),
            Tri::DernierLancement => {
                jeux.sort_by_cached_key(|j| (Reverse(j.dernier_lancement), cle_de_tri(&j.nom)))
            }
            Tri::DateAjout => jeux.sort_by_key(|j| (Reverse(j.ajoute_le), Reverse(j.id))),
            Tri::TempsDeJeu => {
                jeux.sort_by_cached_key(|j| (Reverse(j.temps_jeu), cle_de_tri(&j.nom)))
            }
        }
        jeux
    }

    /// Sépare une liste en (favoris, autres), en gardant l'ordre.
    pub fn separer_favoris(&self, ids: &[u64]) -> (Vec<u64>, Vec<u64>) {
        let favoris: HashSet<u64> = self
            .config
            .jeux
            .iter()
            .filter(|j| j.favori)
            .map(|j| j.id)
            .collect();
        ids.iter().partition(|id| favoris.contains(id))
    }

    // ------------------------------------------------------------------
    // Ajouts
    // ------------------------------------------------------------------

    pub fn ajouter_exes(&mut self, exes: Vec<PathBuf>) -> Ajout {
        let mut ajout = Ajout {
            ids: Vec::new(),
            dernier_nom: String::new(),
        };
        for exe in exes {
            if self.config.contient_exe(&exe) {
                continue;
            }
            let stem = exe
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let nom = scan::embellir_nom(&stem);
            let id = self.config.nouvel_id();
            self.reprendre_ecarte(&exe);
            ajout.dernier_nom = nom.clone();
            self.config.jeux.push(Jeu::nouveau(id, nom, exe, None));
            ajout.ids.push(id);
        }
        self.verifier_manquants();
        ajout
    }

    /// Importe les candidats cochés d'un scan. Renvoie les ids des jeux ajoutés.
    pub fn importer_candidats(&mut self, candidats: Vec<Candidat>) -> Vec<u64> {
        let mut ajoutes = Vec::new();
        for c in candidats.into_iter().filter(|c| c.coche) {
            if self.config.contient_exe(&c.exe) {
                continue;
            }
            let id = self.config.nouvel_id();
            let nom = if c.nom.trim().is_empty() {
                c.groupe.clone()
            } else {
                c.nom.trim().to_string()
            };
            self.config
                .jeux
                .push(Jeu::nouveau(id, nom, c.exe, Some(c.cible_suppression)));
            ajoutes.push(id);
        }
        self.verifier_manquants();
        ajoutes
    }

    /// Exécutables de la bibliothèque, pour reconnaître les doublons d'un scan.
    pub fn cles_exes(&self) -> HashSet<String> {
        self.config
            .jeux
            .iter()
            .map(|j| cle_chemin(&j.exe))
            .collect()
    }

    // ------------------------------------------------------------------
    // Modifications d'un jeu
    // ------------------------------------------------------------------

    pub fn basculer_favori(&mut self, id: u64) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.favori = !j.favori;
        }
    }

    /// Renomme un jeu. Un nom vide est ignoré.
    pub fn renommer(&mut self, id: u64, nom: &str) -> bool {
        let nom = nom.trim();
        if nom.is_empty() {
            return false;
        }
        match self.config.jeu_mut(id) {
            Some(j) => {
                j.nom = nom.to_string();
                true
            }
            None => false,
        }
    }

    /// Corrige le temps de jeu total, quand une partie n'a pas été détectée. Les
    /// parties datées, dont viennent les statistiques par jour, restent.
    pub fn definir_temps(&mut self, id: u64, secondes: u64) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.temps_jeu = secondes;
        }
    }

    pub fn definir_arguments(&mut self, id: u64, arguments: &str) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.arguments = arguments.trim().to_string();
        }
    }

    pub fn definir_statut(&mut self, id: u64, statut: Statut) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.statut = statut;
        }
    }

    pub fn definir_notes(&mut self, id: u64, notes: &str) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.notes = notes.trim().to_string();
        }
    }

    /// Fait pointer un jeu vers un autre exécutable, en gardant tout le reste.
    /// Refusé, avec le nom du jeu concerné, si un autre jeu l'utilise déjà.
    pub fn changer_exe(&mut self, id: u64, exe: PathBuf) -> Result<(), String> {
        let cle = cle_chemin(&exe);
        let autre = |j: &&Jeu| j.id != id && cle_chemin(&j.exe) == cle;
        if let Some(j) = self.config.jeux.iter().find(autre) {
            return Err(j.nom.clone());
        }
        if let Some(j) = self.config.jeu_mut(id) {
            // Le dossier à supprimer ne vaut que si l'exécutable y est encore.
            let dossier = j.cible_suppression.take();
            j.cible_suppression = dossier.filter(|d| exe.starts_with(d));
            j.exe = exe;
        }
        self.verifier_manquants();
        Ok(())
    }

    /// Quand un dossier de jeux a changé de place, un jeu relocalisé en indique
    /// le nouvel emplacement : les autres jeux introuvables de l'ancien dossier
    /// dont l'exécutable existe au même endroit relatif du nouveau sont renvoyés.
    /// Rien n'est deviné si l'exécutable choisi n'a pas le même chemin relatif.
    pub fn voisins_deplaces(&self, ancien: &Path, nouveau: &Path) -> Vec<(u64, PathBuf)> {
        let composants = |p: &Path| -> Vec<String> {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
                .collect()
        };
        let (vieux, neuf) = (composants(ancien), composants(nouveau));
        let commune = vieux
            .iter()
            .rev()
            .zip(neuf.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        if commune == 0 || commune == vieux.len() || commune == neuf.len() {
            return Vec::new();
        }
        let racine = |p: &Path, n: usize| -> PathBuf { p.components().take(n - commune).collect() };
        let (racine_vieille, racine_neuve) =
            (racine(ancien, vieux.len()), racine(nouveau, neuf.len()));
        let profondeur = racine_vieille.components().count();
        self.config
            .jeux
            .iter()
            .filter(|j| est_dans(&j.exe, &racine_vieille) && !j.exe.is_file())
            .filter_map(|j| {
                let relatif: PathBuf = j.exe.components().skip(profondeur).collect();
                let candidat = racine_neuve.join(relatif);
                candidat.is_file().then_some((j.id, candidat))
            })
            .collect()
    }

    /// Pointe chaque jeu vers son nouvel exécutable. Renvoie le nombre de jeux
    /// déplacés ; un exécutable déjà pris par un autre jeu est laissé.
    pub fn deplacer_voisins(&mut self, voisins: &[(u64, PathBuf)]) -> usize {
        voisins
            .iter()
            .filter(|(id, exe)| self.changer_exe(*id, exe.clone()).is_ok())
            .count()
    }

    /// Adopte une nouvelle icône et supprime l'ancienne.
    pub fn changer_icone(&mut self, id: u64, nom: Option<String>) {
        let ancien = match self.config.jeu_mut(id) {
            Some(j) => std::mem::replace(&mut j.icone_perso, nom),
            None => None,
        };
        if let Some(a) = ancien {
            journal::supprimer_fichier(&self.dossiers.icones.join(a));
        }
    }

    /// Remplace (ou retire, avec `None`) une image d'un jeu et supprime
    /// l'ancien fichier. Le jeu a pu disparaître pendant un téléchargement.
    pub fn changer_visuel(&mut self, id: u64, genre: Genre, nom: Option<String>) {
        let Some(jeu) = self.config.jeu_mut(id) else {
            if let Some(n) = nom {
                journal::supprimer_fichier(&self.dossiers.jaquettes.join(n));
            }
            return;
        };
        let champ = match genre {
            Genre::Banniere => &mut jeu.banniere,
            Genre::Jaquette | Genre::Icone => &mut jeu.jaquette,
        };
        let ancien = std::mem::replace(champ, nom.clone());
        if let Some(a) = ancien
            && Some(&a) != nom.as_ref()
        {
            journal::supprimer_fichier(&self.dossiers.jaquettes.join(a));
        }
    }

    /// Ids des jeux dont l'exécutable a disparu.
    pub fn ids_introuvables(&self) -> Vec<u64> {
        self.jeux_introuvables().map(|j| j.id).collect()
    }

    /// Jeux dont l'exécutable a disparu. Interroge le disque pour chaque jeu :
    /// à ne pas appeler à chaque image.
    pub fn jeux_introuvables(&self) -> impl Iterator<Item = &Jeu> {
        self.config.jeux.iter().filter(|j| !j.exe.is_file())
    }

    /// Nombre de jeux de `autre` absents de cette bibliothèque (comparaison
    /// par exécutable, comme [`Config::fusionner`]).
    pub fn compter_nouveaux(&self, autre: &Config) -> usize {
        let connus = self.cles_exes();
        autre
            .jeux
            .iter()
            .filter(|j| !connus.contains(&cle_chemin(&j.exe)))
            .count()
    }

    /// Oublie les images d'une configuration absentes de ce PC, avant de
    /// l'adopter.
    pub fn oublier_images_absentes(&self, config: &mut Config) {
        for j in &mut config.jeux {
            if j.icone_perso
                .as_ref()
                .is_some_and(|n| !self.dossiers.icones.join(n).is_file())
            {
                j.icone_perso = None;
            }
            for image in [&mut j.jaquette, &mut j.banniere] {
                if image
                    .as_ref()
                    .is_some_and(|n| !self.dossiers.jaquettes.join(n).is_file())
                {
                    *image = None;
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Lancement
    // ------------------------------------------------------------------

    /// Le jeu à lancer, si son exécutable est bien là. Met à jour sa marque
    /// « introuvable » : un disque a pu être débranché ou rebranché.
    fn trouver_pour_lancer(&mut self, id: u64) -> Result<Jeu, ErreurLancement> {
        let jeu = self.jeu(id).cloned().ok_or(ErreurLancement::JeuInconnu)?;
        if !jeu.exe.is_file() {
            self.manquants.insert(id);
            return Err(ErreurLancement::Introuvable);
        }
        self.manquants.remove(&id);
        Ok(jeu)
    }

    /// Lance un jeu. `suivi_existant` indique qu'une partie de ce jeu est déjà
    /// suivie : les processus actifs comptent alors comme les siens.
    pub fn lancer(&mut self, id: u64, suivi_existant: bool) -> Result<Lancement, ErreurLancement> {
        let jeu = self.trouver_pour_lancer(id)?;
        let mut cible = self.cible_de_suivi(&jeu);
        if !suivi_existant {
            cible.ignorer_existants(&platform::processus_actifs());
        }
        platform::lancer(&jeu.exe, &jeu.arguments).map_err(|raison| ErreurLancement::Refus {
            nom: jeu.nom.clone(),
            raison,
        })?;
        if let Some(j) = self.config.jeu_mut(id) {
            j.dernier_lancement = Some(maintenant());
            j.nb_lancements += 1;
        }
        Ok(Lancement {
            nom: jeu.nom,
            cible,
        })
    }

    // ------------------------------------------------------------------
    // Suppression du disque
    // ------------------------------------------------------------------

    /// Dossier où chercher les processus d'une partie. Pour un exécutable
    /// isolé, le « dossier du jeu » est l'exécutable lui-même : un lanceur dont
    /// le vrai jeu est un autre exe du dossier ne serait jamais détecté. On
    /// regarde alors le dossier parent, sauf si un autre jeu de la
    /// bibliothèque s'y trouve : leurs parties se confondraient.
    fn dossier_de_suivi(&self, jeu: &Jeu) -> Option<PathBuf> {
        let dossier = jeu.dossier_jeu()?;
        if dossier != jeu.exe && !dossier.is_file() {
            return Some(dossier);
        }
        let parent = jeu.exe.parent()?.to_path_buf();
        let partage = self
            .config
            .jeux
            .iter()
            .any(|j| j.id != jeu.id && est_dans(&j.exe, &parent));
        Some(if partage { dossier } else { parent })
    }

    /// Ce qui désigne les processus du jeu pour mesurer sa partie : le programme
    /// ou le dossier choisi par l'utilisateur s'il y en a un, sinon la détection
    /// automatique.
    pub(crate) fn cible_de_suivi(&self, jeu: &Jeu) -> Cible {
        match &jeu.suivi {
            Some(choisi)
                if choisi
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe")) =>
            {
                Cible::nouvelle(choisi, None)
            }
            Some(dossier) => Cible::nouvelle(&jeu.exe, Some(dossier)),
            None => Cible::nouvelle(&jeu.exe, self.dossier_de_suivi(jeu).as_deref()),
        }
    }

    /// Choisit le programme ou le dossier à surveiller pour un jeu qui n'est
    /// jamais détecté ; `None` rétablit la détection automatique.
    pub fn definir_suivi(&mut self, id: u64, suivi: Option<PathBuf>) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.suivi = suivi;
        }
    }

    /// Garde-fous avant d'envoyer un dossier à la corbeille.
    pub fn verifier_suppression(&self, jeu: &Jeu) -> Result<PathBuf, String> {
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
    fn est_protege(&self, cible: &Path) -> bool {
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
    fn dossiers_proteges(&self) -> Vec<PathBuf> {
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

/// `true` si `chemin` est `dossier` ou s'y trouve, sans tenir compte de la casse
/// ni du sens des barres : sous Windows « D:\Jeux\A » et « d:/jeux/a » sont le
/// même dossier.
/// Graine différente à chaque appel, sans dépendance : `RandomState` est
/// initialisé au hasard par le système.
pub fn graine_aleatoire() -> u64 {
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new().hash_one(maintenant())
}

/// Un identifiant parmi `ids`, désigné par `graine`.
pub fn tirer_au_hasard(ids: &[u64], graine: u64) -> Option<u64> {
    if ids.is_empty() {
        return None;
    }
    ids.get((graine % ids.len() as u64) as usize).copied()
}

/// Emplacement réel d'un chemin : liens, jonctions et noms courts résolus, sans
/// le préfixe `\\?\` de Windows. Un chemin illisible reste tel quel.
fn chemin_reel(chemin: &Path) -> PathBuf {
    let Ok(reel) = std::fs::canonicalize(chemin) else {
        return chemin.to_path_buf();
    };
    let texte = reel.to_string_lossy();
    match texte.strip_prefix(r"\\?\UNC\") {
        Some(reste) => PathBuf::from(format!(r"\\{reste}")),
        None => PathBuf::from(texte.strip_prefix(r"\\?\").unwrap_or(&texte)),
    }
}

fn est_dans(chemin: &Path, dossier: &Path) -> bool {
    let (chemin, dossier) = (cle_normalisee(chemin), cle_normalisee(dossier));
    chemin == dossier || chemin.starts_with(&format!("{dossier}\\"))
}

/// Clé de comparaison d'un chemin sans `.` ni séparateur final : « C:\Jeux\ »
/// et « C:\Jeux\. » désignent le même dossier que « C:\Jeux ».
fn cle_normalisee(p: &Path) -> String {
    let propre: PathBuf = p
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect();
    cle_chemin(&propre).trim_end_matches('\\').to_string()
}

/// `true` si chaque terme (déjà sans accents) figure dans le nom ou un tag.
fn correspond_a_la_recherche(jeu: &Jeu, termes: &[String]) -> bool {
    if termes.is_empty() {
        return true;
    }
    let nom = sans_accents(&jeu.nom);
    termes.iter().all(|t| {
        nom.contains(t.as_str())
            || jeu
                .tags
                .iter()
                .any(|g| sans_accents(g).contains(t.as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn une_collection_calculee_sur_un_statut_le_dit() {
        let mut jeu = Jeu::nouveau(1, "J".into(), PathBuf::from("C:/j.exe"), None);
        for i in Intelligente::TOUTES {
            let Some(statut) = i.statut() else { continue };
            for s in Statut::TOUS {
                jeu.statut = s;
                assert_eq!(i.contient(&jeu, 0), s == statut, "{i:?} {s:?}");
            }
        }
        assert_eq!(Intelligente::AFinir.statut(), Some(Statut::EnCours));
        assert_eq!(Intelligente::Terminees.statut(), Some(Statut::Termine));
        assert_eq!(Intelligente::JamaisLances.statut(), None);
    }

    pub(super) fn bib_test(nom: &str, jeux: &[(&str, Statut, bool, Option<u64>)]) -> Bibliotheque {
        let dir = std::env::temp_dir().join(format!("omni_bib_{nom}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut config = Config::default();
        for (i, (n, statut, favori, lance)) in jeux.iter().enumerate() {
            let id = config.nouvel_id();
            let exe = PathBuf::from(format!("C:/absent/{i}.exe"));
            let mut j = Jeu::nouveau(id, (*n).into(), exe, None);
            j.statut = *statut;
            j.favori = *favori;
            j.dernier_lancement = *lance;
            config.jeux.push(j);
        }
        Bibliotheque::nouvelle(Dossiers::depuis_racine(dir), config)
    }

    #[test]
    fn changer_l_executable_garde_le_jeu_et_refuse_celui_d_un_autre() {
        let mut b = bib_test(
            "changer_exe",
            &[
                ("Premier", Statut::EnCours, true, Some(5)),
                ("Second", Statut::Aucun, false, None),
            ],
        );
        let dossier = PathBuf::from("C:/absent");
        b.config.jeux[0].cible_suppression = Some(dossier.clone());
        b.config.jeux[0].temps_jeu = 3600;
        let id = b.config.jeux[0].id;

        assert_eq!(
            b.changer_exe(id, PathBuf::from("C:\\ABSENT\\1.exe")),
            Err("Second".to_string()),
            "déjà l'exécutable d'un autre jeu"
        );
        assert_eq!(b.config.jeux[0].exe, PathBuf::from("C:/absent/0.exe"));

        // Dans le même dossier, la cible de suppression reste juste.
        let voisin = PathBuf::from("C:/absent/bin/jeu.exe");
        assert_eq!(b.changer_exe(id, voisin.clone()), Ok(()));
        let j = &b.config.jeux[0];
        assert_eq!(
            (&j.exe, j.temps_jeu, j.statut),
            (&voisin, 3600, Statut::EnCours)
        );
        assert_eq!(j.cible_suppression, Some(dossier));

        // Ailleurs, elle désignerait l'ancien dossier : on l'oublie.
        assert_eq!(b.changer_exe(id, PathBuf::from("D:/jeu.exe")), Ok(()));
        assert_eq!(b.config.jeux[0].cible_suppression, None);
    }

    #[test]
    fn les_collections_intelligentes_se_calculent_sur_les_donnees_existantes() {
        let maintenant = maintenant();
        let jour = 86_400;
        let mut b = bib_test(
            "intelligentes",
            &[
                ("Jamais", Statut::Aucun, false, None),
                ("Hier", Statut::EnCours, false, Some(maintenant - jour)),
                (
                    "Ancien",
                    Statut::Termine,
                    false,
                    Some(maintenant - 30 * jour),
                ),
                // Marges d'une minute : l'horloge avance pendant le test.
                (
                    "Limite",
                    Statut::Aucun,
                    false,
                    Some(maintenant - 7 * jour + 60),
                ),
                (
                    "Trop vieux",
                    Statut::Abandonne,
                    false,
                    Some(maintenant - 7 * jour - 60),
                ),
            ],
        );
        let ids = |b: &Bibliotheque, i: Intelligente| {
            let mut v = b.lister(Filtre {
                section: &Section::Intelligente(i),
                recherche: "",
                statut: None,
            });
            v.sort_unstable();
            v
        };
        assert_eq!(ids(&b, Intelligente::JamaisLances), [1]);
        assert_eq!(ids(&b, Intelligente::AFinir), [2]);
        assert_eq!(ids(&b, Intelligente::JoueesCetteSemaine), [2, 4]);
        assert_eq!(ids(&b, Intelligente::Terminees), [3]);
        // La frontière exacte se vérifie avec une date de référence fixe.
        let j = &b.config.jeux[3];
        let derniere = j.dernier_lancement.unwrap();
        assert!(Intelligente::JoueesCetteSemaine.contient(j, derniere + 7 * jour));
        assert!(!Intelligente::JoueesCetteSemaine.contient(j, derniere + 7 * jour + 1));
        // Un jeu lancé dont la date a disparu n'est pas « jamais lancé ».
        b.config.jeux[0].nb_lancements = 3;
        assert!(ids(&b, Intelligente::JamaisLances).is_empty());
    }

    #[test]
    fn dossier_de_collection_repare_une_seule_fois() {
        let base = std::env::temp_dir().join(format!("omni_bib_coll_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let coll = base.join("cFindergames");
        for rel in [
            "5132/Well Dweller/Well Dweller/WellDweller.exe",
            "5329/Underkeep/Underkeep/underkeep.exe",
        ] {
            let p = coll.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, b"x").unwrap();
        }
        let ancien = format!(
            r#"{{"version":5,"prochain_id":3,"jeux":[
            {{"id":1,"nom":"Well Dweller","exe":{exe1:?},"cible_suppression":{coll:?}}},
            {{"id":2,"nom":"Underkeep","exe":{exe2:?},"cible_suppression":{coll:?}}}]}}"#,
            exe1 = coll.join("5132/Well Dweller/Well Dweller/WellDweller.exe"),
            exe2 = coll.join("5329/Underkeep/Underkeep/underkeep.exe"),
        );
        let config = Config::depuis_json(&ancien).unwrap();
        let mut b = Bibliotheque::nouvelle(Dossiers::depuis_racine(base.join("donnees")), config);

        let a_reparer = b.jeux_a_reparer();
        assert_eq!(a_reparer.len(), 2);
        let reparations = calculer_reparations(a_reparer);
        assert_eq!(b.appliquer_reparations(reparations), 2);
        assert_eq!(b.config.jeux[0].cible_suppression, Some(coll.join("5132")));
        assert_eq!(b.config.jeux[1].cible_suppression, Some(coll.join("5329")));
        // Déjà fait : pas de deuxième passage, ni pour une config à jour.
        assert!(b.jeux_a_reparer().is_empty());
        let a_jour =
            Config::depuis_json(&ancien.replace(r#""version":5"#, r#""version":6"#)).unwrap();
        assert!(!a_jour.dossiers_a_reparer);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn une_reparation_n_ecrase_pas_une_cible_modifiee_entre_temps() {
        let mut b = bib_test(
            "reparation_concurrente",
            &[("A", Statut::Aucun, false, None)],
        );
        b.config.jeux[0].cible_suppression = Some(PathBuf::from("C:/absent/choisi_a_la_main"));
        let reparation = Reparation {
            id: 1,
            ancien: PathBuf::from("C:/absent/collection"),
            nouveau: PathBuf::from("C:/absent/collection/1"),
        };
        assert_eq!(b.appliquer_reparations(vec![reparation]), 0);
        assert_eq!(
            b.config.jeux[0].cible_suppression,
            Some(PathBuf::from("C:/absent/choisi_a_la_main"))
        );
    }

    fn filtre<'a>(section: &'a Section, recherche: &'a str) -> Filtre<'a> {
        Filtre {
            section,
            recherche,
            statut: None,
        }
    }

    /// Quatre jeux aux noms, dates et temps de jeu tous différents.
    fn bib_des_tris(nom: &str) -> Bibliotheque {
        let mut b = bib_test(
            nom,
            &[
                ("bravo", Statut::EnCours, true, Some(300)),
                ("Alpha", Statut::Aucun, false, None),
                ("delta", Statut::EnCours, false, Some(300)),
                ("Charlie", Statut::Termine, true, Some(900)),
            ],
        );
        for (j, (ajout, temps)) in
            b.config
                .jeux
                .iter_mut()
                .zip([(50, 10), (70, 0), (70, 10), (20, 99)])
        {
            j.ajoute_le = ajout;
            j.temps_jeu = temps;
        }
        b
    }

    #[test]
    fn chaque_tri_donne_son_ordre() {
        let mut b = bib_des_tris("ordres");
        let tout = Section::Tout;
        let mut ordre = |tri| {
            b.config.tri = tri;
            b.lister(filtre(&tout, ""))
        };
        // Nom : sans tenir compte de la casse.
        assert_eq!(ordre(Tri::Nom), vec![2, 1, 4, 3]);
        // Plus récent d'abord, jamais lancés à la fin, égalités par nom.
        assert_eq!(ordre(Tri::DernierLancement), vec![4, 1, 3, 2]);
        // Plus récent d'abord, égalités par identifiant décroissant.
        assert_eq!(ordre(Tri::DateAjout), vec![3, 2, 1, 4]);
        // Plus joué d'abord, égalités par nom.
        assert_eq!(ordre(Tri::TempsDeJeu), vec![4, 1, 3, 2]);
    }

    #[test]
    fn le_tri_par_nom_range_les_accents_avec_leur_lettre() {
        let aucun = |nom| (nom, Statut::Aucun, false, None);
        let noms = [aucun("Zorro"), aucun("Élan"), aucun("Fable"), aucun("Elfe")];
        let mut b = bib_test("tri_accents", &noms);
        b.config.tri = Tri::Nom;
        assert_eq!(b.lister(filtre(&Section::Tout, "")), vec![2, 4, 3, 1]);
    }

    #[test]
    fn recents_ignore_le_tri_choisi_et_les_jamais_lances() {
        let mut b = bib_des_tris("recents_tri");
        b.config.tri = Tri::Nom;
        assert_eq!(b.lister(filtre(&Section::Recents, "")), vec![4, 1, 3]);
    }

    #[test]
    fn recherche_sans_casse_tous_les_termes_et_statut() {
        let mut b = bib_des_tris("recherche");
        b.config.jeux[3].ajouter_tag("Rétro");
        let tout = Section::Tout;
        assert_eq!(b.lister(filtre(&tout, "ALPHA")), vec![2]);
        assert_eq!(b.lister(filtre(&tout, "  char   RÉTRO ")), vec![4]);
        assert_eq!(b.lister(filtre(&tout, "a")), vec![2, 1, 4, 3]);
        let en_cours = Filtre {
            section: &Section::Favoris,
            recherche: "",
            statut: Some(Statut::EnCours),
        };
        assert_eq!(b.lister(en_cours), vec![1]);
        let jeux: Vec<u64> = b
            .lister_jeux(filtre(&tout, "l"))
            .iter()
            .map(|j| j.id)
            .collect();
        assert_eq!(jeux, b.lister(filtre(&tout, "l")));
    }

    #[test]
    fn favoris_separes_en_gardant_l_ordre() {
        let b = bib_des_tris("separer");
        let (favoris, autres) = b.separer_favoris(&[3, 4, 99, 2, 1]);
        assert_eq!(favoris, vec![4, 1]);
        assert_eq!(autres, vec![3, 99, 2]);
    }

    /// Mesure de référence, à lancer à la main :
    /// `cargo test --release mesure_ -- --ignored --nocapture`.
    #[test]
    #[ignore = "mesure de performance, pas une vérification"]
    fn mesure_lister_et_sauver_sur_1000_jeux() {
        const JEUX: usize = 1000;
        const SESSIONS: u64 = 200;
        const TOURS: u32 = 200;
        let mut b = bib_test("mesure", &[]);
        for i in 0..JEUX {
            let id = b.config.nouvel_id();
            let exe = PathBuf::from(format!("C:/absent/jeu{i}.exe"));
            let mut j = Jeu::nouveau(id, format!("Jeu numéro {i:04}"), exe, None);
            j.favori = i % 7 == 0;
            for k in 0..SESSIONS {
                j.ajouter_session(k * 1000, 600);
            }
            b.config.jeux.push(j);
        }
        let tout = Section::Tout;
        let chrono = std::time::Instant::now();
        for _ in 0..TOURS {
            let ids = b.lister(filtre(&tout, ""));
            std::hint::black_box(b.separer_favoris(&ids));
        }
        println!(
            "lister + separer_favoris : {:?} par appel",
            chrono.elapsed() / TOURS
        );
        let chrono = std::time::Instant::now();
        for _ in 0..TOURS {
            std::hint::black_box(b.config.tags());
        }
        println!("tags : {:?} par appel", chrono.elapsed() / TOURS);
        let aujourdhui = chrono::Local::now().date_naive();
        let chrono = std::time::Instant::now();
        for _ in 0..TOURS {
            std::hint::black_box(crate::stats::activite_par_jour(
                &b.config.jeux,
                aujourdhui,
                14,
            ));
        }
        println!(
            "activite_par_jour : {:?} par appel",
            chrono.elapsed() / TOURS
        );
        // Une image dessine ~60 tuiles visibles : chacune cherche son jeu, puis le clone.
        let visibles: Vec<u64> = (0..60).map(|i| 900 + i as u64).collect();
        let chrono = std::time::Instant::now();
        for _ in 0..TOURS {
            for &id in &visibles {
                std::hint::black_box(b.jeu(id));
            }
        }
        println!("60 × jeu(id) : {:?} par image", chrono.elapsed() / TOURS);
        let chrono = std::time::Instant::now();
        for _ in 0..TOURS {
            for &id in &visibles {
                std::hint::black_box(b.jeu(id).cloned());
            }
        }
        println!(
            "60 × jeu(id).cloned() : {:?} par image",
            chrono.elapsed() / TOURS
        );
        let chrono = std::time::Instant::now();
        for _ in 0..10 {
            b.sauver().unwrap();
        }
        println!("sauver : {:?} par appel", chrono.elapsed() / 10);
        let _ = fs::remove_dir_all(&b.dossiers.racine);
    }

    #[test]
    fn liste_triee_par_nom_et_recherche_sur_les_tags() {
        let mut b = bib_test(
            "tri",
            &[
                ("Zelda", Statut::Aucun, false, None),
                ("Astro", Statut::Aucun, false, None),
            ],
        );
        b.config.jeux[0].ajouter_tag("Coop");
        assert_eq!(b.lister(filtre(&Section::Tout, "")), vec![2, 1]);
        assert_eq!(b.lister(filtre(&Section::Tout, "coop")), vec![1]);
        assert_eq!(
            b.lister(filtre(&Section::Tout, "astro zelda")),
            Vec::<u64>::new()
        );
    }

    #[test]
    fn sections_favoris_collection_et_recents() {
        let mut b = bib_test(
            "sections",
            &[
                ("A", Statut::Aucun, true, Some(10)),
                ("B", Statut::Aucun, false, Some(30)),
                ("C", Statut::Aucun, false, None),
            ],
        );
        b.config.jeux[2].ajouter_tag("Rétro");
        assert_eq!(b.lister(filtre(&Section::Favoris, "")), vec![1]);
        assert_eq!(
            b.lister(filtre(&Section::Collection("Rétro".into()), "")),
            vec![3]
        );
        assert_eq!(b.lister(filtre(&Section::Recents, "")), vec![2, 1]);
    }

    #[test]
    fn filtre_de_statut() {
        let b = bib_test(
            "statut",
            &[
                ("A", Statut::Termine, false, None),
                ("B", Statut::EnCours, false, None),
            ],
        );
        let f = Filtre {
            section: &Section::Tout,
            recherche: "",
            statut: Some(Statut::EnCours),
        };
        assert_eq!(b.lister(f), vec![2]);
    }

    #[test]
    fn favoris_separes_sans_changer_l_ordre() {
        let b = bib_test(
            "fav",
            &[
                ("A", Statut::Aucun, false, None),
                ("B", Statut::Aucun, true, None),
                ("C", Statut::Aucun, false, None),
            ],
        );
        assert_eq!(b.separer_favoris(&[3, 2, 1]), (vec![2], vec![3, 1]));
    }

    #[test]
    fn ecriture_refusee_si_le_fichier_n_a_pas_pu_etre_lu() {
        let mut b = bib_test("bloquee", &[("A", Statut::Aucun, false, None)]);
        fs::write(&b.dossiers.config, "contenu d'origine").unwrap();
        b.ecriture_bloquee = Some("accès refusé".into());
        let erreur = b.sauver().unwrap_err().to_string();
        assert!(erreur.contains("accès refusé"), "{erreur}");
        assert_eq!(
            fs::read_to_string(&b.dossiers.config).unwrap(),
            "contenu d'origine"
        );
        b.ecriture_bloquee = None;
        b.sauver().unwrap();
        assert!(Config::depuis_json(&fs::read_to_string(&b.dossiers.config).unwrap()).is_ok());
    }

    #[test]
    fn nouveaux_jeux_comptes_sans_casse_ni_separateur() {
        let b = bib_test(
            "nouveaux",
            &[
                ("A", Statut::Aucun, false, None),
                ("B", Statut::Aucun, false, None),
            ],
        );
        let mut autre = Config::default();
        for exe in [r"c:\ABSENT\0.exe", "C:/absent/1.exe", "C:/ailleurs/2.exe"] {
            let id = autre.nouvel_id();
            autre
                .jeux
                .push(Jeu::nouveau(id, "X".into(), PathBuf::from(exe), None));
        }
        assert_eq!(b.compter_nouveaux(&autre), 1);
        assert_eq!(b.compter_nouveaux(&Config::default()), 0);
        // Même résultat que la fusion réelle.
        let mut fusion = b.config.clone();
        assert_eq!(fusion.fusionner(autre), 1);
    }

    #[test]
    fn un_jeu_retrouve_propose_ses_voisins_deplaces_au_meme_endroit() {
        let mut b = bib_test(
            "voisins",
            &[
                ("Un", Statut::Aucun, false, None),
                ("Deux", Statut::Aucun, false, None),
                ("Trois", Statut::Aucun, false, None),
                ("Quatre", Statut::Aucun, false, None),
            ],
        );
        let racine = b.dossiers.racine.clone();
        let (vieux, neuf) = (racine.join("D_ancien"), racine.join("E_nouveau"));
        let ecrire = |chemin: &Path| {
            fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            fs::write(chemin, "x").unwrap();
        };
        for (i, nom) in ["un", "deux", "trois", "quatre"].iter().enumerate() {
            b.config.jeux[i].exe = vieux.join(nom).join(format!("{nom}.exe"));
        }
        // Le premier jeu vient d'être localisé ; le deuxième existe aux deux
        // endroits, le troisième seulement au nouvel endroit, le quatrième nulle part.
        ecrire(&neuf.join("un/un.exe"));
        ecrire(&neuf.join("trois/trois.exe"));
        ecrire(&vieux.join("deux/deux.exe"));
        b.config.jeux[0].exe = neuf.join("un/un.exe");

        let voisins = b.voisins_deplaces(&vieux.join("un/un.exe"), &neuf.join("un/un.exe"));
        assert_eq!(voisins, vec![(3, neuf.join("trois/trois.exe"))]);

        // Sans suite commune (autre exécutable choisi), rien n'est deviné.
        assert!(
            b.voisins_deplaces(&vieux.join("un/un.exe"), &neuf.join("autre/lanceur.exe"))
                .is_empty()
        );

        let n = b.deplacer_voisins(&voisins);
        assert_eq!(n, 1);
        assert_eq!(b.config.jeux[2].exe, neuf.join("trois/trois.exe"));
        let _ = fs::remove_dir_all(&racine);
    }

    #[test]
    fn jeux_introuvables_et_manquants_concordent() {
        let mut b = bib_test(
            "introuvables",
            &[
                ("A", Statut::Aucun, false, None),
                ("B", Statut::Aucun, false, None),
            ],
        );
        let present = b.dossiers.racine.join("present.exe");
        fs::write(&present, "x").unwrap();
        b.config.jeux[0].exe = present;
        b.verifier_manquants();
        assert_eq!(b.ids_introuvables(), vec![2]);
        assert_eq!(b.manquants, HashSet::from([2]));
        let noms: Vec<&str> = b.jeux_introuvables().map(|j| j.nom.as_str()).collect();
        assert_eq!(noms, ["B"]);
    }

    #[test]
    fn ajout_ignore_les_doublons() {
        let mut b = bib_test("ajout", &[("A", Statut::Aucun, false, None)]);
        let bilan = b.ajouter_exes(vec![
            PathBuf::from("C:/absent/0.exe"),
            PathBuf::from("C:/absent/nouveau.exe"),
        ]);
        assert_eq!(bilan.ids.len(), 1);
        assert_eq!(b.config.jeux.len(), 2);
        assert_eq!(b.manquants.len(), 2);
    }

    #[test]
    fn un_exe_isole_est_suivi_dans_son_dossier_sauf_s_il_le_partage() {
        let mut b = bib_test("suivi_isole", &[("Lanceur", Statut::Aucun, false, None)]);
        let dossier = PathBuf::from("C:/Jeux/Lanceur");
        let exe = dossier.join("lanceur.exe");
        let vrai_jeu = dossier.join("bin/vrai_jeu.exe");
        {
            let j = &mut b.config.jeux[0];
            j.exe = exe.clone();
            j.cible_suppression = Some(exe.clone()); // exe isolé : « dossier » = fichier
        }
        let jeu = b.config.jeux[0].clone();
        // Le vrai jeu est un autre exe du dossier : il est détecté.
        let suivi = b.dossier_de_suivi(&jeu);
        assert_eq!(suivi, Some(dossier.clone()));
        let cible = Cible::nouvelle(&jeu.exe, suivi.as_deref());
        assert!(cible.correspond(&platform::Processus {
            pid: 1,
            chemin: vrai_jeu.clone(),
            creation: 0,
        }));

        // Un autre jeu de la bibliothèque dans le même dossier : retour au seul exe.
        let id = b.config.nouvel_id();
        b.config.jeux.push(Jeu::nouveau(
            id,
            "Voisin".into(),
            dossier.join("voisin.exe"),
            None,
        ));
        assert_eq!(b.dossier_de_suivi(&jeu), Some(exe));

        // Un jeu avec son dossier propre garde ce dossier.
        let mut avec_dossier = jeu.clone();
        avec_dossier.cible_suppression = Some(dossier.clone());
        assert_eq!(b.dossier_de_suivi(&avec_dossier), Some(dossier));
    }

    #[test]
    fn un_programme_ou_un_dossier_choisi_remplace_la_detection_automatique() {
        let mut b = bib_test("suivi_choisi", &[("Lanceur", Statut::Aucun, false, None)]);
        let id = b.config.jeux[0].id;
        b.config.jeux[0].exe = PathBuf::from("C:/Jeux/Lanceur/lanceur.exe");
        let processus = |chemin: &str| platform::Processus {
            pid: 1,
            chemin: PathBuf::from(chemin),
            creation: 0,
        };
        let cible = |b: &Bibliotheque| b.cible_de_suivi(&b.config.jeux[0].clone());

        // Un programme précis : lui seul compte, plus le lanceur.
        b.definir_suivi(id, Some(PathBuf::from("C:/Autre/vrai.exe")));
        let c = cible(&b);
        assert!(c.correspond(&processus("C:/Autre/vrai.exe")));
        assert!(!c.correspond(&processus("C:/Jeux/Lanceur/lanceur.exe")));

        // Un dossier : tout ce qui s'y trouve compte.
        b.definir_suivi(id, Some(PathBuf::from("C:/Jeux/Vrai/Dossier")));
        let c = cible(&b);
        assert!(c.correspond(&processus("C:/Jeux/Vrai/Dossier/bin/x.exe")));
        assert!(!c.correspond(&processus("C:/Jeux/Vrai/Autre/x.exe")));

        // Revenir à l'automatique : le dossier de l'exe.
        b.definir_suivi(id, None);
        assert!(cible(&b).correspond(&processus("C:/Jeux/Lanceur/lanceur.exe")));
        assert!(b.config.jeux[0].suivi.is_none());
    }

    #[test]
    fn le_suivi_choisi_est_enregistre_et_absent_du_fichier_sinon() {
        let mut config = bib_test("suivi_json", &[("Jeu", Statut::Aucun, false, None)]).config;
        let sans = serde_json::to_string(&config).unwrap();
        assert!(!sans.contains("\"suivi\""), "rien d'écrit par défaut");
        config.jeux[0].suivi = Some(PathBuf::from("C:/Autre/vrai.exe"));
        let avec = serde_json::to_string(&config).unwrap();
        let relu = Config::depuis_json(&avec).unwrap();
        assert_eq!(relu.jeux[0].suivi, Some(PathBuf::from("C:/Autre/vrai.exe")));
    }

    #[test]
    fn le_tirage_au_hasard_couvre_tous_les_jeux_et_refuse_une_liste_vide() {
        assert_eq!(tirer_au_hasard(&[], 7), None);
        assert_eq!(tirer_au_hasard(&[42], 123_456), Some(42));
        let ids = [3, 5, 8, 13];
        let tires: HashSet<u64> = (0..ids.len() as u64)
            .filter_map(|g| tirer_au_hasard(&ids, g))
            .collect();
        assert_eq!(tires, ids.into_iter().collect());
        // Même graine, même jeu : le tirage ne dépend que de la graine.
        assert_eq!(tirer_au_hasard(&ids, 9), tirer_au_hasard(&ids, 9));
    }

    #[test]
    fn renommer_refuse_un_nom_vide() {
        let mut b = bib_test("nom", &[("A", Statut::Aucun, false, None)]);
        assert!(!b.renommer(1, "   "));
        assert!(b.renommer(1, " Nouveau "));
        assert_eq!(b.jeu(1).unwrap().nom, "Nouveau");
    }

    #[test]
    fn lancer_un_jeu_absent_le_marque_introuvable() {
        let mut b = bib_test("lancer", &[("A", Statut::Aucun, false, None)]);
        b.manquants.clear();
        assert_eq!(b.lancer(1, false).err(), Some(ErreurLancement::Introuvable));
        assert!(b.manquants.contains(&1));
        assert_eq!(b.lancer(99, false).err(), Some(ErreurLancement::JeuInconnu));
    }

    #[test]
    fn la_recherche_ignore_les_accents_dans_les_deux_sens() {
        let mut b = bib_test(
            "accents",
            &[
                ("Pokémon Été", Statut::Aucun, false, None),
                ("Foret perdue", Statut::Aucun, false, None),
            ],
        );
        b.config.jeu_mut(2).unwrap().ajouter_tag("Rétro");
        let trouver = |recherche: &str| {
            b.lister(Filtre {
                section: &Section::Tout,
                recherche,
                statut: None,
            })
        };
        assert_eq!(trouver("pokemon ete"), [1]);
        assert_eq!(trouver("Forêt"), [2]);
        assert_eq!(trouver("retro"), [2]);
    }

    #[test]
    fn un_jeu_retrouve_n_est_plus_marque_introuvable() {
        let mut b = bib_test("retrouve", &[("A", Statut::Aucun, false, None)]);
        assert!(b.manquants.contains(&1), "l'exe de test n'existe pas");
        // Le disque est rebranché : l'exécutable est de nouveau là.
        let exe = b.dossiers.racine.join("a.exe");
        fs::write(&exe, "x").unwrap();
        b.config.jeux[0].exe = exe;
        assert!(b.trouver_pour_lancer(1).is_ok());
        assert!(b.manquants.is_empty());
    }

    #[test]
    fn changer_visuel_supprime_l_ancien_fichier_et_garde_le_meme_nom() {
        let mut b = bib_test("visuel", &[("A", Statut::Aucun, false, None)]);
        let (ancien, nouveau) = (
            b.dossiers.jaquettes.join("a.png"),
            b.dossiers.jaquettes.join("b.png"),
        );
        fs::write(&ancien, "x").unwrap();
        fs::write(&nouveau, "x").unwrap();
        b.changer_visuel(1, Genre::Banniere, Some("a.png".into()));
        b.changer_visuel(1, Genre::Banniere, Some("a.png".into()));
        assert!(ancien.exists(), "même nom : le fichier reste");
        b.changer_visuel(1, Genre::Banniere, Some("b.png".into()));
        assert!(!ancien.exists());
        b.changer_visuel(42, Genre::Banniere, Some("b.png".into()));
        assert!(!nouveau.exists(), "jeu disparu : l'image est nettoyée");
    }

    #[test]
    fn suppression_refusee_pour_un_chemin_avec_remontee() {
        let mut b = bib_test("remontee", &[("A", Statut::Aucun, false, None)]);
        let dossier = b.dossiers.racine.join("jeu");
        fs::create_dir_all(&dossier).unwrap();
        let piege = b.dossiers.racine.join("jeu").join("..").join("jeu");
        b.config.jeux[0].exe = piege.join("a.exe");
        b.config.jeux[0].cible_suppression = Some(piege);
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("«"), "{erreur}");
    }

    #[test]
    fn suppression_refusee_si_un_autre_jeu_partage_le_dossier_malgre_la_casse() {
        let mut b = bib_test(
            "partage_casse",
            &[
                ("A", Statut::Aucun, false, None),
                ("B", Statut::Aucun, false, None),
            ],
        );
        let dossier = b.dossiers.racine.join("Jeux").join("A");
        fs::create_dir_all(&dossier).unwrap();
        b.config.jeux[0].exe = dossier.join("a.exe");
        // Le second jeu est enregistré avec une autre casse du même dossier.
        let autre = b.dossiers.racine.join("JEUX").join("a").join("b.exe");
        b.config.jeux[1].exe = autre;
        b.config.jeux[0].cible_suppression = Some(dossier);
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("D'autres jeux"), "{erreur}");
    }

    #[test]
    fn suppression_refusee_pour_un_dossier_qui_contient_d_autres_jeux_non_importes() {
        // Jeu importé avant la correction du scan : son dossier est celui de
        // toute la collection, dont les autres jeux ne sont pas dans la bibliothèque.
        let mut b = bib_test("collection_entiere", &[("A", Statut::Aucun, false, None)]);
        let coll = b.dossiers.racine.join("Collection");
        for rel in ["Lancer.exe", "Jeu A/a.exe", "Jeu B/b.exe"] {
            let p = coll.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![0u8; 2000]).unwrap();
        }
        b.config.jeux[0].exe = coll.join("Lancer.exe");
        b.config.jeux[0].cible_suppression = Some(coll);
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("plusieurs jeux"), "{erreur}");
    }

    #[test]
    fn la_cible_ecrite_avec_une_autre_casse_reste_acceptee() {
        let mut b = bib_test("cible_casse", &[("A", Statut::Aucun, false, None)]);
        let dossier = b.dossiers.racine.join("Jeux").join("A");
        fs::create_dir_all(&dossier).unwrap();
        b.config.jeux[0].exe = dossier.join("a.exe");
        b.config.jeux[0].cible_suppression = Some(b.dossiers.racine.join("jeux").join("a"));
        let jeu = b.jeu(1).unwrap().clone();
        assert!(b.verifier_suppression(&jeu).is_ok());
    }

    #[test]
    fn suppression_refusee_pour_un_dossier_protege() {
        let mut b = bib_test("garde", &[("A", Statut::Aucun, false, None)]);
        b.config.jeux[0].cible_suppression = Some(PathBuf::from("Z:/absent"));
        let jeu = b.jeu(1).unwrap().clone();
        assert!(b.verifier_suppression(&jeu).is_err());

        // Le dossier du launcher lui-même est protégé.
        b.config.jeux[0].cible_suppression = Some(b.dossiers.racine.clone());
        b.config.jeux[0].exe = b.dossiers.racine.join("jeu.exe");
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("protégé"), "{erreur}");
    }

    #[test]
    fn jeu_ajoute_a_la_main_ne_met_que_son_exe_a_la_corbeille() {
        // Un exe déposé dans Téléchargements : le dossier parent contient
        // bien d'autres choses que le jeu.
        let mut b = bib_test("manuel", &[("A", Statut::Aucun, false, None)]);
        let dossier = b.dossiers.racine.join("Telechargements");
        fs::create_dir_all(&dossier).unwrap();
        let exe = dossier.join("jeu.exe");
        fs::write(&exe, "x").unwrap();
        fs::write(dossier.join("facture.pdf"), "x").unwrap();
        b.config.jeux[0].exe = exe.clone();
        b.config.jeux[0].cible_suppression = None;
        let jeu = b.jeu(1).unwrap().clone();
        assert_eq!(b.verifier_suppression(&jeu), Ok(exe));
        // Le suivi du temps de jeu regarde toujours le dossier.
        assert_eq!(jeu.dossier_jeu(), Some(dossier));
    }

    #[test]
    fn suppression_refusee_pour_un_dossier_protege_ecrit_autrement() {
        let mut b = bib_test("forme", &[("A", Statut::Aucun, false, None)]);
        let racine = b.dossiers.racine.clone();
        b.config.jeux[0].exe = racine.join("jeu.exe");
        for forme in [
            racine.join("."),
            PathBuf::from(format!("{}\\", racine.display())),
        ] {
            b.config.jeux[0].cible_suppression = Some(forme.clone());
            let jeu = b.jeu(1).unwrap().clone();
            let erreur = b.verifier_suppression(&jeu).unwrap_err();
            assert!(erreur.contains("protégé"), "{forme:?} : {erreur}");
        }
    }

    /// Les tests ne doivent jamais faire apparaître une console au premier plan.
    #[cfg(windows)]
    fn sans_fenetre(mut commande: std::process::Command) -> std::process::Command {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        commande.creation_flags(CREATE_NO_WINDOW);
        commande
    }

    /// Crée une jonction Windows `lien` vers `cible` (sans privilège particulier).
    #[cfg(windows)]
    fn creer_jonction(lien: &Path, cible: &Path) {
        let sortie = sans_fenetre(std::process::Command::new("cmd"))
            .args(["/C", "mklink", "/J"])
            .arg(lien)
            .arg(cible)
            .output()
            .expect("cmd lancé");
        assert!(sortie.status.success(), "mklink a échoué");
    }

    /// Forme courte (8.3) d'un chemin existant, ou `None` si le volume n'en a pas.
    #[cfg(windows)]
    fn forme_courte(chemin: &Path) -> Option<PathBuf> {
        let sortie = sans_fenetre(std::process::Command::new("cmd"))
            .args(["/C", "for", "%I", "in"])
            .arg(format!("(\"{}\")", chemin.display()))
            .args(["do", "@echo", "%~sI"])
            .output()
            .ok()?;
        let court = PathBuf::from(String::from_utf8_lossy(&sortie.stdout).trim());
        (court.exists() && court != chemin).then_some(court)
    }

    #[cfg(windows)]
    #[test]
    fn suppression_refusee_par_une_jonction_vers_un_dossier_protege() {
        let mut b = bib_test("jonction", &[("A", Statut::Aucun, false, None)]);
        let racine = b.dossiers.racine.clone();
        let jeux = racine.join("jeux");
        fs::create_dir_all(&jeux).unwrap();
        let lien = jeux.join("lien");
        creer_jonction(&lien, &racine);
        b.config.jeux[0].exe = lien.join("jeu.exe");
        b.config.jeux[0].cible_suppression = Some(lien);
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("protégé"), "{erreur}");
    }

    #[cfg(windows)]
    #[test]
    fn suppression_refusee_pour_un_dossier_protege_ecrit_en_nom_court() {
        let mut b = bib_test("nom_court_protege", &[("A", Statut::Aucun, false, None)]);
        let racine = b.dossiers.racine.clone();
        let Some(court) = forme_courte(&racine) else {
            return; // Pas de noms 8.3 sur ce volume : rien à vérifier.
        };
        b.config.jeux[0].exe = court.join("jeu.exe");
        b.config.jeux[0].cible_suppression = Some(court.clone());
        let jeu = b.jeu(1).unwrap().clone();
        let erreur = b.verifier_suppression(&jeu).unwrap_err();
        assert!(erreur.contains("protégé"), "{court:?} : {erreur}");
    }

    #[cfg(windows)]
    #[test]
    fn les_dossiers_connus_de_windows_sont_proteges_ou_qu_ils_soient() {
        let connus = platform::dossiers_connus();
        assert!(connus.len() >= 5, "{connus:?}");
        assert!(connus.iter().all(|d| d.is_absolute()));
        let b = bib_test("connus", &[("A", Statut::Aucun, false, None)]);
        let protege = b.dossiers_proteges();
        for d in &connus {
            assert!(
                protege.contains(d),
                "{d:?} manque dans les dossiers protégés"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn suppression_acceptee_pour_un_dossier_ordinaire_reel() {
        // Les garde-fous ne doivent pas refuser un vrai dossier de jeu.
        let mut b = bib_test("ordinaire", &[("A", Statut::Aucun, false, None)]);
        let dossier = std::env::temp_dir().join(format!("omni_ordinaire_{}", std::process::id()));
        fs::create_dir_all(&dossier).unwrap();
        b.config.jeux[0].exe = dossier.join("jeu.exe");
        b.config.jeux[0].cible_suppression = Some(dossier.clone());
        let jeu = b.jeu(1).unwrap().clone();
        let resultat = b.verifier_suppression(&jeu);
        let _ = fs::remove_dir_all(&dossier);
        assert_eq!(resultat, Ok(dossier));
    }

    #[cfg(windows)]
    #[test]
    fn suppression_refusee_dans_windows_et_les_dossiers_du_profil() {
        let mut b = bib_test("systeme", &[("A", Statut::Aucun, false, None)]);
        let windir = PathBuf::from(std::env::var_os("WINDIR").unwrap());
        let profil = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let cibles = [
            windir.join("System32"),
            profil.join("Downloads"),
            profil.join("Documents"),
            profil.join("Desktop"),
        ];
        for cible in cibles.into_iter().filter(|c| c.is_dir()) {
            b.config.jeux[0].exe = cible.join("jeu.exe");
            b.config.jeux[0].cible_suppression = Some(cible.clone());
            let jeu = b.jeu(1).unwrap().clone();
            let erreur = b.verifier_suppression(&jeu).unwrap_err();
            assert!(erreur.contains("protégé"), "{cible:?} : {erreur}");
        }
    }
}
