//! Couche métier : la bibliothèque de jeux et ses opérations. Elle ne dépend
//! pas de l'interface : le mode bureau et le mode plein écran appellent les
//! mêmes fonctions.

mod groupe;
mod retrait;
mod scans;
mod suppression;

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

/// Une information qu'on saisit à la main sur un jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChampInfo {
    Annee,
    Genre,
    Editeur,
    Description,
}

impl ChampInfo {
    pub fn libelle(self) -> &'static str {
        match self {
            ChampInfo::Annee => "Année de sortie",
            ChampInfo::Genre => "Genre",
            ChampInfo::Editeur => "Éditeur",
            ChampInfo::Description => "Description",
        }
    }
}

/// Années acceptées pour la sortie d'un jeu.
const ANNEES: std::ops::RangeInclusive<u16> = 1950..=2100;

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
        self.autoriser_ecriture()?;
        self.config.sauvegarder(&self.dossiers.config)
    }

    /// Refuse d'écrire si `config.json` n'a pas pu être lu au démarrage : il
    /// serait remplacé par une bibliothèque vide.
    pub fn autoriser_ecriture(&self) -> std::io::Result<()> {
        match &self.ecriture_bloquee {
            Some(raison) => Err(std::io::Error::other(format!(
                "config.json n'a pas pu être lu au démarrage ({raison}), \
                 il n'est pas remplacé pour ne pas perdre la bibliothèque"
            ))),
            None => Ok(()),
        }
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
            // Les plus récents d'abord ; `None` est plus petit que toute année,
            // donc les jeux sans année passent à la fin.
            Tri::Annee => jeux.sort_by_cached_key(|j| (Reverse(j.annee), cle_de_tri(&j.nom))),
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

    /// Ajoute un jeu par fichier, tous ouverts par le même `programme`
    /// (émulateur, autre lanceur). Un fichier déjà ajouté avec ce programme est
    /// ignoré.
    pub fn ajouter_avec_programme(&mut self, programme: &Path, fichiers: Vec<PathBuf>) -> Ajout {
        let mut ajout = Ajout {
            ids: Vec::new(),
            dernier_nom: String::new(),
        };
        for fichier in fichiers {
            let deja = self.config.jeux.iter().any(|j| {
                cle_chemin(&j.exe) == cle_chemin(programme)
                    && j.fichier
                        .as_ref()
                        .is_some_and(|f| cle_chemin(f) == cle_chemin(&fichier))
            });
            if deja {
                continue;
            }
            let stem = fichier.file_stem().unwrap_or_default().to_string_lossy();
            let nom = scan::embellir_nom(&stem);
            let id = self.config.nouvel_id();
            let mut jeu = Jeu::nouveau(id, nom.clone(), programme.to_path_buf(), None);
            jeu.fichier = Some(fichier);
            ajout.dernier_nom = nom;
            self.config.jeux.push(jeu);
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

    /// Choisit le dossier de travail d'un jeu ; `None` rétablit celui de son
    /// exécutable.
    pub fn definir_dossier_travail(&mut self, id: u64, dossier: Option<PathBuf>) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.dossier_travail = dossier;
        }
    }

    pub fn definir_administrateur(&mut self, id: u64, administrateur: bool) {
        if let Some(j) = self.config.jeu_mut(id) {
            j.administrateur = administrateur;
        }
    }

    /// Enregistre une information d'un jeu. Un texte vide l'efface ; une année
    /// qui n'en est pas une est refusée, sans rien changer.
    pub fn definir_info(&mut self, id: u64, champ: ChampInfo, texte: &str) -> Result<(), String> {
        let texte = texte.trim();
        let annee = match champ {
            ChampInfo::Annee if texte.is_empty() => None,
            ChampInfo::Annee => match texte.parse::<u16>() {
                Ok(a) if ANNEES.contains(&a) => Some(a),
                _ => {
                    return Err(format!(
                        "L'année doit être un nombre entre {} et {}.",
                        ANNEES.start(),
                        ANNEES.end()
                    ));
                }
            },
            _ => None,
        };
        let Some(jeu) = self.config.jeu_mut(id) else {
            return Ok(());
        };
        match champ {
            ChampInfo::Annee => jeu.annee = annee,
            ChampInfo::Genre => jeu.genre = texte.to_string(),
            ChampInfo::Editeur => jeu.editeur = texte.to_string(),
            ChampInfo::Description => jeu.description = texte.to_string(),
        }
        Ok(())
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
        if jeu.dossier_travail.as_ref().is_some_and(|d| !d.is_dir()) {
            return Err(ErreurLancement::Refus {
                nom: jeu.nom,
                raison: "Le dossier de travail choisi n'existe plus.".to_string(),
            });
        }
        if jeu.fichier.as_ref().is_some_and(|f| !f.is_file()) {
            return Err(ErreurLancement::Refus {
                nom: jeu.nom,
                raison: "Le fichier de ce jeu est introuvable.".to_string(),
            });
        }
        let travail = jeu.dossier_travail.as_deref();
        let arguments = jeu.arguments_complets();
        platform::lancer(&jeu.exe, &arguments, travail, jeu.administrateur).map_err(|raison| {
            ErreurLancement::Refus {
                nom: jeu.nom.clone(),
                raison,
            }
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
}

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

/// `true` si `chemin` est `dossier` ou s'y trouve, sans tenir compte de la casse
/// ni du sens des barres : sous Windows « D:\Jeux\A » et « d:/jeux/a » sont le
/// même dossier.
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
    let infos = [
        sans_accents(&jeu.genre),
        sans_accents(&jeu.editeur),
        jeu.annee.map(|a| a.to_string()).unwrap_or_default(),
    ];
    termes.iter().all(|t| {
        nom.contains(t.as_str())
            || infos.iter().any(|i| i.contains(t.as_str()))
            || jeu
                .tags
                .iter()
                .any(|g| sans_accents(g).contains(t.as_str()))
    })
}

#[cfg(test)]
mod tests;
