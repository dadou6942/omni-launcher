//! Configuration persistante : un seul fichier JSON qui remplace l'ancien
//! dossier de raccourcis `.lnk`.

use crate::journal;
pub use crate::langue::Langue;
use crate::texte::cle_de_tri;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TAILLE_TUILE_MIN: f32 = 90.0;
pub const TAILLE_TUILE_MAX: f32 = 220.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Jeu {
    pub id: u64,
    pub nom: String,
    pub exe: PathBuf,
    /// Arguments de lancement optionnels.
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub favori: bool,
    /// Nom du fichier d'icône personnalisée dans le dossier `icones/`.
    #[serde(default)]
    pub icone_perso: Option<String>,
    /// Dossier à supprimer quand on supprime le jeu du disque
    /// (dossier racine du jeu détecté au scan, sinon dossier de l'exe).
    #[serde(default)]
    pub cible_suppression: Option<PathBuf>,
    #[serde(default)]
    pub ajoute_le: u64,
    #[serde(default)]
    pub dernier_lancement: Option<u64>,
    /// Temps de jeu cumulé, en secondes.
    #[serde(default)]
    pub temps_jeu: u64,
    #[serde(default)]
    pub nb_lancements: u32,
    /// Historique des parties mesurées (les plus récentes à la fin).
    #[serde(default)]
    pub sessions: Vec<Session>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub statut: Statut,
    /// Notes libres de l'utilisateur.
    #[serde(default)]
    pub notes: String,
    /// Nom du fichier de jaquette (portrait) dans le dossier `jaquettes/`.
    #[serde(default)]
    pub jaquette: Option<String>,
    /// Nom du fichier de bannière (large) dans le dossier `jaquettes/`.
    #[serde(default)]
    pub banniere: Option<String>,
    /// Programme (.exe) ou dossier à surveiller pour mesurer le temps de jeu,
    /// quand la détection automatique ne voit jamais le jeu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suivi: Option<PathBuf>,
    /// Dossier de travail du jeu, quand ce n'est pas celui de son exécutable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dossier_travail: Option<PathBuf>,
    /// Le jeu se lance toujours avec les droits administrateur.
    #[serde(default, skip_serializing_if = "est_faux")]
    pub administrateur: bool,
    /// Fichier que `exe` ouvre : un jeu d'émulateur ou d'un autre lanceur. `exe`
    /// est alors le programme, partagé par tous les jeux qu'il ouvre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fichier: Option<PathBuf>,
    /// Année de sortie, saisie à la main.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annee: Option<u16>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub genre: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub editeur: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

fn est_faux(valeur: &bool) -> bool {
    !*valeur
}

/// Où en est l'utilisateur avec un jeu.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Statut {
    #[default]
    Aucun,
    AJouer,
    EnCours,
    Termine,
    Abandonne,
}

impl Statut {
    pub const TOUS: [Statut; 5] = [
        Statut::Aucun,
        Statut::AJouer,
        Statut::EnCours,
        Statut::Termine,
        Statut::Abandonne,
    ];

    pub fn libelle(self) -> &'static str {
        match self {
            Statut::Aucun => "Aucun statut",
            Statut::AJouer => "À jouer",
            Statut::EnCours => "En cours",
            Statut::Termine => "Terminé",
            Statut::Abandonne => "Abandonné",
        }
    }
}

/// Une partie mesurée : début (horodatage Unix) et durée en secondes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Session {
    pub debut: u64,
    pub duree: u64,
}

/// Au-delà, les plus anciennes sessions sont oubliées (le cumul reste juste).
const SESSIONS_MAX: usize = 1000;

/// Fichier temporaire voisin de `chemin`, où l'on écrit avant de renommer.
pub fn chemin_temporaire(chemin: &Path) -> PathBuf {
    let mut nom = chemin.as_os_str().to_os_string();
    nom.push(".tmp");
    PathBuf::from(nom)
}

/// Écrit `octets` dans `chemin` sans jamais le laisser à moitié écrit : on
/// écrit un fichier temporaire voisin, puis on le renomme. Une coupure en
/// cours d'écriture laisse l'ancien fichier intact.
///
/// Un antivirus ou un service de synchronisation peut tenir le fichier cible
/// l'espace d'un instant : le renommage est retenté, puis le fichier temporaire
/// est supprimé si rien n'y fait.
pub fn ecrire_atomiquement(chemin: &Path, octets: &[u8]) -> std::io::Result<()> {
    let tmp = chemin_temporaire(chemin);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(octets)?;
        f.sync_all()?;
    }
    renommer_avec_reessais(&tmp, chemin, ESSAIS_RENOMMAGE, PAUSE_RENOMMAGE)
}

/// Nombre d'essais du renommage final et pause entre deux essais.
const ESSAIS_RENOMMAGE: u32 = 3;
const PAUSE_RENOMMAGE: std::time::Duration = std::time::Duration::from_millis(50);

fn renommer_avec_reessais(
    tmp: &Path,
    chemin: &Path,
    essais: u32,
    pause: std::time::Duration,
) -> std::io::Result<()> {
    let mut derniere = None;
    for essai in 0..essais {
        match fs::rename(tmp, chemin) {
            Ok(()) => return Ok(()),
            Err(e) => derniere = Some(e),
        }
        if essai + 1 < essais {
            std::thread::sleep(pause);
        }
    }
    // Sans cela, un `.tmp` resterait à chaque échec.
    let _ = fs::remove_file(tmp);
    Err(derniere.unwrap_or_else(|| std::io::Error::other("aucun essai de renommage")))
}

/// Deux tags sont le même, quelle que soit la casse : « Rétro » et « RÉTRO »
/// forment une seule collection (la comparaison ASCII les séparait).
pub fn memes_tags(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

/// Plus grand identifiant de jeu accepté : très au-delà de ce qu'une
/// bibliothèque atteint, et assez loin de `u64::MAX` pour que le compteur
/// ne déborde jamais.
const ID_MAX: u64 = u64::MAX / 2;

impl Jeu {
    pub fn nouveau(id: u64, nom: String, exe: PathBuf, cible_suppression: Option<PathBuf>) -> Self {
        Self {
            id,
            nom,
            exe,
            arguments: String::new(),
            favori: false,
            icone_perso: None,
            cible_suppression,
            ajoute_le: maintenant(),
            dernier_lancement: None,
            temps_jeu: 0,
            nb_lancements: 0,
            sessions: Vec::new(),
            tags: Vec::new(),
            statut: Statut::Aucun,
            notes: String::new(),
            jaquette: None,
            banniere: None,
            suivi: None,
            dossier_travail: None,
            administrateur: false,
            fichier: None,
            annee: None,
            genre: String::new(),
            editeur: String::new(),
            description: String::new(),
        }
    }

    /// Genre, éditeur et année saisis, séparés par « · » ; vide si rien n'est saisi.
    pub fn infos_en_ligne(&self) -> String {
        let annee = self.annee.map(|a| a.to_string()).unwrap_or_default();
        [self.genre.as_str(), self.editeur.as_str(), annee.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Arguments passés au programme : ceux de l'utilisateur, puis le fichier
    /// du jeu entre guillemets s'il y en a un.
    pub fn arguments_complets(&self) -> String {
        let Some(fichier) = &self.fichier else {
            return self.arguments.clone();
        };
        let fichier = format!("\"{}\"", fichier.display());
        if self.arguments.is_empty() {
            fichier
        } else {
            format!("{} {fichier}", self.arguments)
        }
    }

    /// Fixe la durée de la session qui a commencé à `debut`, en la créant si
    /// besoin. Les points de contrôle d'une partie en cours puis sa fin réécrivent
    /// ainsi la même session au lieu d'en empiler : si le launcher plante, le
    /// temps joué jusqu'au dernier point reste enregistré.
    pub fn mettre_a_jour_session(&mut self, debut: u64, duree: u64) {
        match self.sessions.iter_mut().rev().find(|s| s.debut == debut) {
            Some(session) => {
                self.temps_jeu = self
                    .temps_jeu
                    .saturating_sub(session.duree)
                    .saturating_add(duree);
                session.duree = duree;
            }
            None => self.ajouter_session(debut, duree),
        }
    }

    pub fn ajouter_session(&mut self, debut: u64, duree: u64) {
        self.temps_jeu = self.temps_jeu.saturating_add(duree);
        self.sessions.push(Session { debut, duree });
        if self.sessions.len() > SESSIONS_MAX {
            let trop = self.sessions.len() - SESSIONS_MAX;
            self.sessions.drain(..trop);
        }
    }

    pub fn a_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| memes_tags(t, tag))
    }

    /// Ajoute un tag (sans doublon, casse ignorée). Renvoie `false` si rien n'a changé.
    pub fn ajouter_tag(&mut self, tag: &str) -> bool {
        let tag = tag.trim();
        if tag.is_empty() || self.a_tag(tag) {
            return false;
        }
        self.tags.push(tag.to_string());
        self.tags.sort_by_cached_key(|t| cle_de_tri(t));
        true
    }

    pub fn retirer_tag(&mut self, tag: &str) {
        self.tags.retain(|t| !memes_tags(t, tag));
    }

    /// Dossier dans lequel on cherche les processus du jeu pour mesurer
    /// le temps de jeu.
    pub fn dossier_jeu(&self) -> Option<PathBuf> {
        self.cible_suppression
            .clone()
            .or_else(|| self.exe.parent().map(Path::to_path_buf))
    }

    /// Dossier ou fichier envoyé à la corbeille lors d'une suppression. Sans
    /// dossier repéré par le scan (jeu ajouté à la main ou relocalisé), seul
    /// l'exécutable part : son dossier parent peut être Téléchargements ou le
    /// Bureau.
    pub fn cible_corbeille(&self) -> PathBuf {
        self.cible_suppression
            .clone()
            .unwrap_or_else(|| self.exe.clone())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Tri {
    #[default]
    Nom,
    DernierLancement,
    DateAjout,
    TempsDeJeu,
    Annee,
}

/// Présentation de la bibliothèque.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Affichage {
    #[default]
    Grille,
    Jaquettes,
    Liste,
}

/// Présentation du mode plein écran.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum StylePleinEcran {
    #[default]
    Xmb,
    Grille,
}

/// Boutons affichés dans les aides du mode plein écran.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Glyphes {
    /// Selon la manette branchée.
    #[default]
    Auto,
    Xbox,
    PlayStation,
}

/// Taille de l'interface. « Auto » ne change rien au bureau et, en plein écran,
/// agrandit l'interface selon la hauteur de l'écran (voir `facteur_auto`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Echelle {
    #[default]
    Auto,
    Pct100,
    Pct125,
    Pct150,
    Pct200,
}

impl Echelle {
    pub const TOUTES: [Echelle; 5] = [
        Echelle::Auto,
        Echelle::Pct100,
        Echelle::Pct125,
        Echelle::Pct150,
        Echelle::Pct200,
    ];

    /// Pour `skip_serializing_if` : le réglage par défaut n'est pas écrit, le
    /// fichier reste identique tant que personne n'y touche.
    pub fn est_auto(&self) -> bool {
        *self == Echelle::Auto
    }

    pub fn libelle(self) -> &'static str {
        match self {
            Echelle::Auto => "Automatique",
            Echelle::Pct100 => "100 %",
            Echelle::Pct125 => "125 %",
            Echelle::Pct150 => "150 %",
            Echelle::Pct200 => "200 %",
        }
    }

    /// Facteur choisi, ou `None` pour « Automatique ».
    pub fn facteur(self) -> Option<f32> {
        match self {
            Echelle::Auto => None,
            Echelle::Pct100 => Some(1.0),
            Echelle::Pct125 => Some(1.25),
            Echelle::Pct150 => Some(1.5),
            Echelle::Pct200 => Some(2.0),
        }
    }

    /// Facteur automatique du plein écran, sur un écran de `hauteur` points
    /// (avant tout zoom). Un téléviseur se regarde de loin : 1080 points
    /// donnent 125 %, puis l'interface grandit par quarts, jusqu'à 250 %.
    pub fn facteur_auto(hauteur: f32) -> f32 {
        let facteur = hauteur / HAUTEUR_DE_REFERENCE * AGRANDISSEMENT_TELEVISEUR;
        ((facteur * 4.0).floor() / 4.0).clamp(1.0, FACTEUR_AUTO_MAX)
    }
}

/// Hauteur d'écran, en points, des tailles de `theme`.
const HAUTEUR_DE_REFERENCE: f32 = 1080.0;
/// Agrandissement du plein écran, lu de plus loin qu'un bureau.
const AGRANDISSEMENT_TELEVISEUR: f32 = 1.25;
const FACTEUR_AUTO_MAX: f32 = 2.5;

pub const VERSION_CONFIG: u32 = 6;
/// Avant cette version, un dossier regroupant plusieurs jeux pouvait être pris
/// pour un seul jeu à l'import : leurs dossiers sont recalculés au chargement.
const VERSION_DOSSIERS_COLLECTIONS: u32 = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub taille_tuile: f32,
    /// À la fin d'une partie : fermer le launcher (sinon il réapparaît).
    #[serde(default = "fermeture_d_origine")]
    pub fermer_apres_lancement: bool,
    pub tri: Tri,
    pub affichage: Affichage,
    /// Affiche la section « Joués récemment » en tête de la bibliothèque.
    pub afficher_recents: bool,
    /// Cherche une nouvelle version sur GitHub au démarrage.
    pub verifier_maj: bool,
    pub barre_repliee: bool,
    pub style_plein_ecran: StylePleinEcran,
    pub glyphes: Glyphes,
    /// Taille de l'interface (n'apparaît dans le fichier que si elle est choisie).
    #[serde(skip_serializing_if = "Echelle::est_auto")]
    pub echelle: Echelle,
    /// Fond animé du mode plein écran.
    pub fond_anime: bool,
    pub sons: bool,
    pub demarrer_plein_ecran: bool,
    /// Passe en plein écran quand une manette est branchée.
    pub bascule_manette: bool,
    pub dernier_dossier_scan: Option<PathBuf>,
    /// Dossiers de jeux parcourus par « Rescanner » (n'apparaît dans le fichier
    /// que s'il y en a).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dossiers_scan: Vec<PathBuf>,
    /// Exécutables laissés décochés à l'import d'un scan (n'apparaît dans le
    /// fichier que s'il y en a).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fichiers_ecartes: Vec<PathBuf>,
    pub theme: Theme,
    /// Langue de l'interface ; absente du fichier tant que c'est le français.
    #[serde(skip_serializing_if = "Langue::est_francais")]
    pub langue: Langue,
    /// Couleur d'accent choisie par l'utilisateur, à la place de celle du thème.
    pub accent_perso: Option<[u8; 3]>,
    pub prochain_id: u64,
    pub jeux: Vec<Jeu>,
    /// Les dossiers des jeux importés sont à recalculer (configuration
    /// antérieure à [`VERSION_DOSSIERS_COLLECTIONS`]). Jamais enregistré.
    #[serde(skip)]
    pub dossiers_a_reparer: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Omni,
    OledNoir,
    Nord,
    Dracula,
    Catppuccin,
    Synthwave,
    Clair,
}

/// Un fichier qui ne dit rien de ce réglage vient d'une version où le launcher
/// se fermait toujours après une partie.
fn fermeture_d_origine() -> bool {
    true
}

/// Numéro de format écrit dans un `config.json`, sans lire le reste : une
/// variante inconnue d'une version plus récente ne doit pas faire échouer la lecture.
fn version_du_fichier(texte: &str) -> Option<u32> {
    #[derive(Deserialize)]
    struct EnTete {
        #[serde(default)]
        version: u32,
    }
    let texte = texte.strip_prefix('\u{feff}').unwrap_or(texte);
    serde_json::from_str::<EnTete>(texte)
        .ok()
        .map(|e| e.version)
}

/// Issue de la lecture de `config.json` au démarrage.
#[derive(Debug)]
pub enum Chargement {
    Lue(Config),
    /// Premier lancement : le fichier n'existe pas encore.
    Absente,
    /// Contenu invalide, copié en `.bak` (nom de la copie, s'il a pu être
    /// fait) : on repart d'une configuration vide.
    Corrompue(Option<String>),
    /// Écrit par une version plus récente (son numéro de format) : le fichier
    /// n'est ni lu ni copié ni remplacé, pour ne rien perdre en l'écrasant.
    PlusRecente(u32),
    /// Le fichier existe mais n'a pas pu être lu (verrou, droits, encodage).
    /// L'écraser ferait perdre la bibliothèque : voir
    /// `Bibliotheque::ecriture_bloquee`.
    Illisible(String),
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION_CONFIG,
            taille_tuile: 140.0,
            fermer_apres_lancement: false,
            tri: Tri::Nom,
            affichage: Affichage::Grille,
            afficher_recents: true,
            verifier_maj: true,
            barre_repliee: false,
            style_plein_ecran: StylePleinEcran::Xmb,
            glyphes: Glyphes::Auto,
            echelle: Echelle::Auto,
            fond_anime: true,
            sons: true,
            demarrer_plein_ecran: false,
            bascule_manette: false,
            dernier_dossier_scan: None,
            dossiers_scan: Vec::new(),
            fichiers_ecartes: Vec::new(),
            theme: Theme::Omni,
            langue: Langue::Francais,
            accent_perso: None,
            prochain_id: 1,
            jeux: Vec::new(),
            dossiers_a_reparer: false,
        }
    }
}

impl Config {
    /// Configuration du fichier, ou configuration vide s'il n'est pas utilisable.
    #[cfg(test)]
    pub fn charger(chemin: &Path) -> Self {
        match Self::lire_fichier(chemin) {
            Chargement::Lue(config) => config,
            Chargement::Absente
            | Chargement::Corrompue(_)
            | Chargement::PlusRecente(_)
            | Chargement::Illisible(_) => Config::default(),
        }
    }

    /// Lit `config.json` en distinguant les cas où repartir de zéro est sûr
    /// (premier lancement, fichier invalide mis de côté) de celui où le
    /// fichier existe sans avoir pu être lu.
    pub fn lire_fichier(chemin: &Path) -> Chargement {
        let texte = match fs::read_to_string(chemin) {
            Ok(texte) => texte,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Chargement::Absente,
            Err(e) => {
                journal::erreur("Lecture de config.json", &e);
                return Chargement::Illisible(e.to_string());
            }
        };
        if let Some(version) = version_du_fichier(&texte)
            && version > VERSION_CONFIG
        {
            journal::info(format_args!(
                "config.json au format {version}, plus récent que {VERSION_CONFIG} : laissé intact"
            ));
            return Chargement::PlusRecente(version);
        }
        match Self::depuis_json(&texte) {
            Ok(config) => Chargement::Lue(config),
            Err(e) => {
                journal::erreur("config.json invalide, mis de côté en .bak", &e);
                // Mis de côté au lieu d'être écrasé à la prochaine écriture. Le
                // nom porte la date : un second fichier invalide ne remplace pas
                // la première copie.
                let nom = format!(
                    "config.json.{}.bak",
                    chrono::Local::now().format("%Y-%m-%d_%H%M%S")
                );
                let copie = fs::copy(chemin, chemin.with_file_name(&nom));
                let reussie = copie.is_ok();
                let _ = journal::noter("Copie de config.json en .bak", copie);
                Chargement::Corrompue(reussie.then_some(nom))
            }
        }
    }

    /// Lit une configuration (fichier principal, sauvegarde ou export) et la
    /// remet d'aplomb : les champs absents des anciennes versions prennent
    /// leur valeur par défaut.
    pub fn depuis_json(txt: &str) -> Result<Self, serde_json::Error> {
        // Marque d'ordre des octets ajoutée par le Bloc-notes.
        let txt = txt.strip_prefix('\u{feff}').unwrap_or(txt);
        let mut config: Config = serde_json::from_str(txt)?;
        config.dossiers_a_reparer = config.version < VERSION_DOSSIERS_COLLECTIONS;
        config.version = VERSION_CONFIG;
        config.taille_tuile = config
            .taille_tuile
            .clamp(TAILLE_TUILE_MIN, TAILLE_TUILE_MAX);
        config.reparer_identifiants();
        // Un fichier importé ne doit pas pouvoir désigner un fichier ailleurs
        // sur le disque : ces noms servent aussi à supprimer des images.
        for j in &mut config.jeux {
            for nom in [&mut j.icone_perso, &mut j.jaquette, &mut j.banniere] {
                if nom.as_deref().is_some_and(|n| !nom_de_fichier_simple(n)) {
                    *nom = None;
                }
            }
        }
        Ok(config)
    }

    /// Ajoute les jeux d'une autre configuration absents de celle-ci
    /// (comparaison par exécutable). Renvoie le nombre de jeux ajoutés.
    pub fn fusionner(&mut self, autre: Config) -> usize {
        let mut n = 0;
        for mut jeu in autre.jeux {
            if self.contient_exe(&jeu.exe) {
                continue;
            }
            jeu.id = self.nouvel_id();
            self.jeux.push(jeu);
            n += 1;
        }
        n
    }

    /// Tous les tags utilisés, triés, avec le nombre de jeux de chacun.
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut tags: Vec<(String, usize)> = Vec::new();
        for t in self.jeux.iter().flat_map(|j| &j.tags) {
            match tags.iter_mut().find(|(n, _)| memes_tags(n, t)) {
                Some((_, c)) => *c += 1,
                None => tags.push((t.clone(), 1)),
            }
        }
        tags.sort_by_cached_key(|(n, _)| cle_de_tri(n));
        tags
    }

    /// Statuts utilisés (sauf « aucun »), avec le nombre de jeux de chacun.
    pub fn statuts(&self) -> Vec<(Statut, usize)> {
        Statut::TOUS
            .into_iter()
            .filter(|s| *s != Statut::Aucun)
            .map(|s| (s, self.jeux.iter().filter(|j| j.statut == s).count()))
            .filter(|(_, n)| *n > 0)
            .collect()
    }

    /// Les `max` derniers jeux lancés, du plus récent au plus ancien.
    pub fn recents(&self, max: usize) -> Vec<u64> {
        let mut lances: Vec<(u64, u64)> = self
            .jeux
            .iter()
            .filter_map(|j| j.dernier_lancement.map(|t| (t, j.id)))
            .collect();
        lances.sort_by(|a, b| b.cmp(a));
        lances.into_iter().take(max).map(|(_, id)| id).collect()
    }

    pub fn renommer_tag(&mut self, ancien: &str, nouveau: &str) {
        let nouveau = nouveau.trim();
        if nouveau.is_empty() {
            return;
        }
        for j in &mut self.jeux {
            if j.a_tag(ancien) {
                j.retirer_tag(ancien);
                j.ajouter_tag(nouveau);
            }
        }
    }

    pub fn supprimer_tag(&mut self, tag: &str) {
        for j in &mut self.jeux {
            j.retirer_tag(tag);
        }
    }

    /// Écriture atomique : fichier temporaire puis renommage, pour ne jamais
    /// laisser un JSON à moitié écrit en cas de coupure.
    pub fn sauvegarder(&self, chemin: &Path) -> std::io::Result<()> {
        let json = if self.a_un_chemin_non_utf8() {
            // serde refuse un chemin qui n'est pas de l'UTF-8 : un seul jeu ferait
            // échouer l'enregistrement de toute la bibliothèque.
            serde_json::to_string_pretty(&self.avec_chemins_utf8())
        } else {
            serde_json::to_string_pretty(self)
        }
        .map_err(std::io::Error::other)?;
        ecrire_atomiquement(chemin, json.as_bytes())
    }

    fn a_un_chemin_non_utf8(&self) -> bool {
        let invalide = |p: &Path| p.to_str().is_none();
        self.dernier_dossier_scan.as_deref().is_some_and(invalide)
            || self.dossiers_scan.iter().any(|p| invalide(p))
            || self.fichiers_ecartes.iter().any(|p| invalide(p))
            || self
                .jeux
                .iter()
                .any(|j| invalide(&j.exe) || j.cible_suppression.as_deref().is_some_and(invalide))
    }

    /// Copie dont les chemins non UTF-8 sont convertis avec perte (caractère de
    /// remplacement) : le jeu concerné paraîtra introuvable, sans plus. Signalé
    /// une seule fois par session au journal.
    fn avec_chemins_utf8(&self) -> Config {
        static SIGNALE: AtomicBool = AtomicBool::new(false);
        let converti = |p: &Path| PathBuf::from(p.to_string_lossy().into_owned());
        let mut copie = self.clone();
        for j in &mut copie.jeux {
            if j.exe.to_str().is_none() && !SIGNALE.swap(true, Ordering::Relaxed) {
                journal::erreur(
                    "Enregistrement",
                    format!(
                        "le chemin de «\u{a0}{}\u{a0}» n'est pas de l'UTF-8 : converti avec perte",
                        j.nom
                    ),
                );
            }
            j.exe = converti(&j.exe);
            j.cible_suppression = j.cible_suppression.as_deref().map(converti);
        }
        copie.dernier_dossier_scan = copie.dernier_dossier_scan.as_deref().map(converti);
        copie.dossiers_scan = copie.dossiers_scan.iter().map(|p| converti(p)).collect();
        copie.fichiers_ecartes = copie.fichiers_ecartes.iter().map(|p| converti(p)).collect();
        copie
    }

    /// Sécurité si le fichier a été édité à la main : deux jeux au même
    /// identifiant se confondraient (lancer ou supprimer le mauvais), et un
    /// identifiant démesuré ferait déborder le compteur. Le premier jeu garde
    /// son identifiant, les autres en reçoivent un neuf.
    fn reparer_identifiants(&mut self) {
        let mut vus = std::collections::HashSet::new();
        let mut a_renumeroter = Vec::new();
        for (i, j) in self.jeux.iter().enumerate() {
            if j.id > ID_MAX || !vus.insert(j.id) {
                a_renumeroter.push(i);
            }
        }
        let max_valide = vus.iter().copied().max().unwrap_or(0);
        self.prochain_id = self.prochain_id.min(ID_MAX).max(max_valide + 1);
        for i in a_renumeroter {
            self.jeux[i].id = self.nouvel_id();
        }
    }

    pub fn nouvel_id(&mut self) -> u64 {
        let id = self.prochain_id;
        self.prochain_id += 1;
        id
    }

    pub fn contient_exe(&self, exe: &Path) -> bool {
        let cle = cle_chemin(exe);
        self.jeux.iter().any(|j| cle_chemin(&j.exe) == cle)
    }

    pub fn jeu_mut(&mut self, id: u64) -> Option<&mut Jeu> {
        self.jeux.iter_mut().find(|j| j.id == id)
    }
}

/// `true` pour un simple nom de fichier, sans dossier ni lecteur.
fn nom_de_fichier_simple(nom: &str) -> bool {
    !nom.is_empty() && nom != ".." && nom != "." && !nom.contains(['/', '\\', ':'])
}

/// Clé de comparaison de chemins insensible à la casse et aux séparateurs,
/// comme le système de fichiers Windows.
pub fn cle_chemin(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

mod dossiers;
pub use dossiers::{Dossiers, Repli};

#[cfg(test)]
mod tests;
