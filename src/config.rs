//! Configuration persistante : un seul fichier JSON qui remplace l'ancien
//! dossier de raccourcis `.lnk`.

use crate::journal;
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
fn choisir_racine(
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Format exact de `config.json` : noms et ordre des champs, variantes
    /// d'enum, options à `null`. Toute différence casserait la compatibilité
    /// avec les fichiers des utilisateurs.
    const JSON_DE_REFERENCE: &str = r#"{
  "version": 6,
  "taille_tuile": 140.0,
  "fermer_apres_lancement": true,
  "tri": "TempsDeJeu",
  "affichage": "Jaquettes",
  "afficher_recents": true,
  "verifier_maj": true,
  "barre_repliee": false,
  "style_plein_ecran": "Xmb",
  "glyphes": "PlayStation",
  "fond_anime": true,
  "sons": true,
  "demarrer_plein_ecran": false,
  "bascule_manette": false,
  "dernier_dossier_scan": null,
  "theme": "OledNoir",
  "accent_perso": [
    10,
    20,
    30
  ],
  "prochain_id": 2,
  "jeux": [
    {
      "id": 1,
      "nom": "Jeu",
      "exe": "C:/Jeux/jeu.exe",
      "arguments": "-fenetre",
      "favori": true,
      "icone_perso": null,
      "cible_suppression": "C:/Jeux",
      "ajoute_le": 100,
      "dernier_lancement": 200,
      "temps_jeu": 60,
      "nb_lancements": 1,
      "sessions": [
        {
          "debut": 200,
          "duree": 60
        }
      ],
      "tags": [
        "Coop"
      ],
      "statut": "AJouer",
      "notes": "note",
      "jaquette": "1_jaquette_5.png",
      "banniere": null
    }
  ]
}"#;

    fn config_de_reference() -> Config {
        let mut jeu = Jeu::nouveau(
            1,
            "Jeu".into(),
            PathBuf::from("C:/Jeux/jeu.exe"),
            Some(PathBuf::from("C:/Jeux")),
        );
        jeu.arguments = "-fenetre".into();
        jeu.favori = true;
        jeu.ajoute_le = 100;
        jeu.dernier_lancement = Some(200);
        jeu.nb_lancements = 1;
        jeu.ajouter_session(200, 60);
        jeu.ajouter_tag("Coop");
        jeu.statut = Statut::AJouer;
        jeu.notes = "note".into();
        jeu.jaquette = Some("1_jaquette_5.png".into());
        Config {
            fermer_apres_lancement: true,
            tri: Tri::TempsDeJeu,
            affichage: Affichage::Jaquettes,
            glyphes: Glyphes::PlayStation,
            theme: Theme::OledNoir,
            accent_perso: Some([10, 20, 30]),
            prochain_id: 2,
            jeux: vec![jeu],
            ..Config::default()
        }
    }

    #[test]
    fn format_du_fichier_fige() {
        let json = serde_json::to_string_pretty(&config_de_reference()).unwrap();
        assert_eq!(json, JSON_DE_REFERENCE);
    }

    #[test]
    fn l_echelle_par_defaut_n_ecrit_rien_et_se_relit() {
        let json = serde_json::to_string(&Config::default()).unwrap();
        assert!(!json.contains("echelle"), "{json}");
        let c = Config {
            echelle: Echelle::Pct150,
            ..Config::default()
        };
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""echelle":"Pct150""#), "{json}");
        assert_eq!(Config::depuis_json(&json).unwrap().echelle, Echelle::Pct150);
        // Un fichier d'avant ce réglage reste lisible.
        assert_eq!(Config::depuis_json("{}").unwrap().echelle, Echelle::Auto);
    }

    #[test]
    fn les_champs_du_scan_ne_s_ecrivent_que_s_ils_servent() {
        let json = serde_json::to_string(&Config::default()).unwrap();
        assert!(!json.contains("fichiers_ecartes"), "{json}");
        assert!(!json.contains("dossiers_scan"), "{json}");
        let c = Config {
            dossiers_scan: vec!["D:/Jeux".into()],
            fichiers_ecartes: vec!["D:/Jeux/a.exe".into()],
            ..Config::default()
        };
        let json = serde_json::to_string(&c).unwrap();
        let relue = Config::depuis_json(&json).unwrap();
        assert_eq!(relue.fichiers_ecartes, c.fichiers_ecartes);
        assert_eq!(relue.dossiers_scan, c.dossiers_scan);
        // Un fichier d'avant ces champs reste lisible.
        let ancienne = Config::depuis_json("{}").unwrap();
        assert!(ancienne.fichiers_ecartes.is_empty());
    }

    #[test]
    fn facteur_automatique_selon_la_hauteur_de_l_ecran() {
        assert_eq!(Echelle::facteur_auto(720.0), 1.0);
        assert_eq!(Echelle::facteur_auto(1080.0), 1.25);
        assert_eq!(Echelle::facteur_auto(1440.0), 1.5);
        assert_eq!(Echelle::facteur_auto(2160.0), 2.5);
        assert_eq!(Echelle::facteur_auto(4320.0), 2.5);
        assert_eq!(Echelle::Auto.facteur(), None);
        assert_eq!(Echelle::Pct125.facteur(), Some(1.25));
    }

    fn config_avec_ids(prochain: &str, ids: &[u64]) -> String {
        let jeux: Vec<String> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| format!(r#"{{"id":{id},"nom":"J{i}","exe":"C:/Jeux/j{i}.exe"}}"#))
            .collect();
        format!(
            r#"{{"version":6,"prochain_id":{prochain},"jeux":[{}]}}"#,
            jeux.join(",")
        )
    }

    #[test]
    fn la_fenetre_est_memorisee_dans_le_dossier_des_donnees() {
        let d = Dossiers::depuis_racine(PathBuf::from("C:/Jeux/Omni/donnees"));
        assert_eq!(d.fenetre, PathBuf::from("C:/Jeux/Omni/donnees/fenetre.ron"));
    }

    #[test]
    fn le_repli_des_donnees_suit_l_ordre_exe_appdata_temp() {
        let exe = Some(PathBuf::from("C:/Jeux/Omni/donnees"));
        let appdata = Some(PathBuf::from("C:/Users/x/AppData/Roaming"));
        let temp = PathBuf::from("C:/Temp");
        let (r, repli) = choisir_racine(exe.clone(), appdata.clone(), temp.clone(), |_| true);
        assert_eq!((r, repli), (PathBuf::from("C:/Jeux/Omni/donnees"), None));

        let sauf_exe = |d: &Path| !d.starts_with("C:/Jeux");
        let (r, repli) = choisir_racine(exe.clone(), appdata.clone(), temp.clone(), sauf_exe);
        assert_eq!(r, PathBuf::from("C:/Users/x/AppData/Roaming/OmniLauncher"));
        assert_eq!(repli, Some(Repli::AppData));

        let (r, repli) = choisir_racine(exe, appdata, temp, |_| false);
        assert_eq!(r, PathBuf::from("C:/Temp/OmniLauncher"));
        assert_eq!(repli, Some(Repli::Temp));
        let texte = Repli::Temp.message(&r);
        assert!(texte.contains("temporaire") && texte.contains("OmniLauncher"));
    }

    #[test]
    fn l_ecriture_atomique_laisse_l_ancien_fichier_si_elle_echoue() {
        let dir = std::env::temp_dir().join(format!("omni_test_atomique_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cible = dir.join("donnees.txt");
        ecrire_atomiquement(&cible, b"ancien").unwrap();
        assert_eq!(fs::read(&cible).unwrap(), b"ancien");
        assert!(
            !chemin_temporaire(&cible).exists(),
            "pas de reste après succès"
        );

        // Le fichier temporaire ne peut pas être créé : la cible n'est pas touchée.
        fs::create_dir(chemin_temporaire(&cible)).unwrap();
        assert!(ecrire_atomiquement(&cible, b"nouveau").is_err());
        assert_eq!(fs::read(&cible).unwrap(), b"ancien");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Ouvre `chemin` en interdisant son renommage, comme le ferait un antivirus.
    #[cfg(windows)]
    fn verrouiller(chemin: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const PARTAGE_LECTURE_SEULE: u32 = 1; // FILE_SHARE_READ
        fs::OpenOptions::new()
            .read(true)
            .share_mode(PARTAGE_LECTURE_SEULE)
            .open(chemin)
            .unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn un_verrou_bref_sur_le_fichier_ne_fait_pas_echouer_l_ecriture() {
        let dir = std::env::temp_dir().join(format!("omni_test_verrou_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cible = dir.join("config.json");
        fs::write(&cible, "ancien").unwrap();

        let verrou = verrouiller(&cible);
        let liberation = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(70));
            drop(verrou);
        });
        ecrire_atomiquement(&cible, b"nouveau").expect("le renommage est retenté");
        liberation.join().unwrap();
        assert_eq!(fs::read(&cible).unwrap(), b"nouveau");
        assert!(!chemin_temporaire(&cible).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn un_verrou_durable_laisse_l_ancien_fichier_et_aucun_reste() {
        let dir =
            std::env::temp_dir().join(format!("omni_test_verrou_long_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cible = dir.join("config.json");
        fs::write(&cible, "ancien").unwrap();
        let _verrou = verrouiller(&cible);
        assert!(ecrire_atomiquement(&cible, b"nouveau").is_err());
        assert!(!chemin_temporaire(&cible).exists(), "le .tmp est nettoyé");
        drop(_verrou);
        assert_eq!(fs::read(&cible).unwrap(), b"ancien");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_temps_de_jeu_demesure_sature_au_lieu_de_deborder() {
        let json = format!(
            r#"{{"version":6,"jeux":[{{"id":1,"nom":"A","exe":"C:/a.exe","temps_jeu":{},"sessions":[{{"debut":1,"duree":{}}}]}}]}}"#,
            u64::MAX - 5,
            u64::MAX - 5
        );
        let mut c = Config::depuis_json(&json).unwrap();
        let j = &mut c.jeux[0];
        j.ajouter_session(10, 100);
        assert_eq!(j.temps_jeu, u64::MAX);
        j.mettre_a_jour_session(10, 200);
        assert_eq!(j.temps_jeu, u64::MAX);
    }

    #[test]
    fn les_collections_accentuees_se_rangent_avec_leur_lettre() {
        let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
        for tag in ["Zen", "Énigmes", "Fantaisie"] {
            j.ajouter_tag(tag);
        }
        assert_eq!(j.tags, ["Énigmes", "Fantaisie", "Zen"]);
        let c = Config {
            jeux: vec![j],
            ..Config::default()
        };
        let noms: Vec<String> = c.tags().into_iter().map(|(n, _)| n).collect();
        assert_eq!(noms, ["Énigmes", "Fantaisie", "Zen"]);
    }

    #[test]
    fn les_tags_accentues_ne_different_pas_par_la_casse() {
        let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
        assert!(j.ajouter_tag("Rétro"));
        assert!(!j.ajouter_tag("RÉTRO"), "même tag, casse différente");
        assert!(j.a_tag("rétro"));
        let mut k = Jeu::nouveau(2, "B".into(), PathBuf::from("C:/b.exe"), None);
        k.ajouter_tag("RÉTRO");
        let c = Config {
            jeux: vec![j.clone(), k],
            ..Config::default()
        };
        assert_eq!(c.tags().len(), 1, "une seule collection : {:?}", c.tags());
        assert_eq!(c.tags()[0].1, 2);
        j.retirer_tag("rÉtRo");
        assert!(j.tags.is_empty());
    }

    #[test]
    fn un_identifiant_en_double_est_renumerote_au_chargement() {
        let c = Config::depuis_json(&config_avec_ids("3", &[2, 2, 1])).unwrap();
        let mut ids: Vec<u64> = c.jeux.iter().map(|j| j.id).collect();
        assert_eq!(c.jeux[0].id, 2, "le premier garde son identifiant");
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(
            ids.len(),
            3,
            "plus aucun doublon : {:?}",
            c.jeux.iter().map(|j| j.id).collect::<Vec<_>>()
        );
        assert!(c.prochain_id > *ids.last().unwrap());
    }

    #[test]
    fn un_identifiant_demesure_ne_fait_pas_deborder_le_compteur() {
        let mut c = Config::depuis_json(&config_avec_ids("1", &[u64::MAX, 5])).unwrap();
        assert!(
            c.jeux.iter().all(|j| j.id <= ID_MAX),
            "id démesuré renuméroté"
        );
        assert_eq!(c.jeux[1].id, 5);
        let a = c.nouvel_id();
        let b = c.nouvel_id();
        assert_ne!(a, b);
        assert!(c.jeux.iter().all(|j| j.id != a && j.id != b));

        let mut c = Config::depuis_json(&config_avec_ids("18446744073709551615", &[1])).unwrap();
        assert!(c.prochain_id <= ID_MAX);
        assert_ne!(c.nouvel_id(), c.nouvel_id());
    }

    #[test]
    fn une_session_mise_a_jour_remplace_la_precedente_sans_compter_deux_fois() {
        let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
        j.mettre_a_jour_session(1000, 300);
        assert_eq!((j.temps_jeu, j.sessions.len()), (300, 1));
        j.mettre_a_jour_session(1000, 900);
        assert_eq!((j.temps_jeu, j.sessions.len()), (900, 1));
        // Une autre partie est une autre session.
        j.mettre_a_jour_session(5000, 60);
        assert_eq!((j.temps_jeu, j.sessions.len()), (960, 2));
    }

    #[test]
    fn fichier_de_reference_relu_a_l_identique() {
        let relu = Config::depuis_json(JSON_DE_REFERENCE).unwrap();
        assert_eq!(relu.jeux, config_de_reference().jeux);
        assert_eq!(
            serde_json::to_string_pretty(&relu).unwrap(),
            JSON_DE_REFERENCE
        );
        assert!(!relu.dossiers_a_reparer);
    }

    #[test]
    fn le_launcher_reste_ouvert_apres_une_partie_sur_une_nouvelle_installation() {
        assert!(!Config::default().fermer_apres_lancement);
        // Une installation existante garde son comportement, même si son
        // fichier ne dit rien de ce réglage.
        assert!(Config::depuis_json("{}").unwrap().fermer_apres_lancement);
    }

    #[test]
    fn fichier_vide_prend_les_valeurs_par_defaut() {
        let c = Config::depuis_json("{}").unwrap();
        assert_eq!(c.version, VERSION_CONFIG);
        assert_eq!(c.taille_tuile, 140.0);
        assert!(c.fermer_apres_lancement && c.afficher_recents && c.verifier_maj);
        assert!(c.fond_anime && c.sons);
        assert!(!c.barre_repliee && !c.demarrer_plein_ecran && !c.bascule_manette);
        assert_eq!(c.tri, Tri::Nom);
        assert_eq!(c.affichage, Affichage::Grille);
        assert_eq!(c.style_plein_ecran, StylePleinEcran::Xmb);
        assert_eq!(c.glyphes, Glyphes::Auto);
        assert_eq!(c.theme, Theme::Omni);
        assert_eq!(c.accent_perso, None);
        assert_eq!(c.dernier_dossier_scan, None);
        assert_eq!(c.prochain_id, 1);
        assert!(c.jeux.is_empty());
    }

    #[test]
    fn jeu_minimal_et_champs_inconnus_acceptes() {
        let c = Config::depuis_json(
            r#"{"version":4,"inconnu":1,"taille_tuile":999,"prochain_id":1,
            "jeux":[{"id":7,"nom":"A","exe":"C:/a.exe","futur":true}]}"#,
        )
        .unwrap();
        assert_eq!(c.version, VERSION_CONFIG);
        assert!(c.dossiers_a_reparer);
        assert_eq!(c.taille_tuile, TAILLE_TUILE_MAX);
        assert_eq!(c.prochain_id, 8);
        let j = &c.jeux[0];
        assert_eq!((j.temps_jeu, j.nb_lancements, j.ajoute_le), (0, 0, 0));
        assert_eq!(j.statut, Statut::Aucun);
        assert!(j.tags.is_empty() && j.sessions.is_empty() && !j.favori);
    }

    /// Copies `config.json.*.bak` d'un dossier de données.
    fn bak_du_dossier(dir: &Path) -> Vec<PathBuf> {
        let Ok(entrees) = fs::read_dir(dir) else {
            return Vec::new();
        };
        entrees
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(".bak"))
            .collect()
    }

    /// L'unique copie `.bak` d'un dossier de données.
    fn copie_bak(dir: &Path) -> PathBuf {
        let mut copies = bak_du_dossier(dir);
        assert_eq!(copies.len(), 1, "{copies:?}");
        copies.remove(0)
    }

    #[test]
    fn une_config_d_une_version_plus_recente_n_est_ni_copiee_ni_ecrasee() {
        let dir = std::env::temp_dir().join(format!("omni_test_recente_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        let futur = format!(
            r#"{{"version":{},"jeux":[{{"id":1,"nom":"X","exe":"C:/x.exe","statut":"VarianteDuFutur"}}]}}"#,
            VERSION_CONFIG + 1
        );
        fs::write(&d.config, &futur).unwrap();
        match Config::lire_fichier(&d.config) {
            Chargement::PlusRecente(v) => assert_eq!(v, VERSION_CONFIG + 1),
            autre => panic!("attendu PlusRecente, obtenu {autre:?}"),
        }
        assert_eq!(fs::read_to_string(&d.config).unwrap(), futur);
        assert!(bak_du_dossier(&dir).is_empty());
        // Le format courant reste lu normalement.
        Config::default().sauvegarder(&d.config).unwrap();
        assert!(matches!(
            Config::lire_fichier(&d.config),
            Chargement::Lue(_)
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn les_copies_bak_sont_horodatees_et_ne_s_ecrasent_pas() {
        let dir = std::env::temp_dir().join(format!("omni_test_horo_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        fs::write(&d.config, "{ premier").unwrap();
        let Chargement::Corrompue(Some(nom)) = Config::lire_fichier(&d.config) else {
            panic!("attendu Corrompue avec une copie");
        };
        assert!(
            nom.starts_with("config.json.") && nom.ends_with(".bak"),
            "{nom}"
        );
        assert!(dir.join(&nom).is_file());
        // Une seconde copie, d'un autre contenu, garde le premier .bak.
        fs::write(dir.join("config.json.2000-01-01_000000.bak"), "ancien").unwrap();
        fs::write(&d.config, "{ second").unwrap();
        let _ = Config::lire_fichier(&d.config);
        assert_eq!(
            fs::read_to_string(dir.join("config.json.2000-01-01_000000.bak")).unwrap(),
            "ancien"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fichier_corrompu_copie_en_bak_et_ecriture_sans_reste() {
        let dir = std::env::temp_dir().join(format!("omni_test_bak_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        fs::write(&d.config, "{ pas du json").unwrap();

        let c = Config::charger(&d.config);
        assert!(c.jeux.is_empty());
        let bak = copie_bak(&dir);
        assert_eq!(fs::read_to_string(&bak).unwrap(), "{ pas du json");

        c.sauvegarder(&d.config).unwrap();
        assert!(!d.config.with_extension("json.tmp").exists());
        assert!(Config::depuis_json(&fs::read_to_string(&d.config).unwrap()).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Chemin Windows qui n'est pas de l'UTF-8 valide (substitut isolé).
    #[cfg(windows)]
    fn chemin_non_utf8() -> PathBuf {
        use std::os::windows::ffi::OsStringExt;
        let mut large: Vec<u16> = "C:\\Jeux\\".encode_utf16().collect();
        large.extend([0xD800, u16::from(b'a')]);
        PathBuf::from(std::ffi::OsString::from_wide(&large))
    }

    #[cfg(windows)]
    #[test]
    fn un_chemin_non_utf8_n_empeche_pas_d_enregistrer_les_autres_jeux() {
        let dir = std::env::temp_dir().join(format!("omni_test_utf8_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        let mut c = Config::default();
        let (bon, mauvais) = (c.nouvel_id(), c.nouvel_id());
        c.jeux.push(Jeu::nouveau(
            bon,
            "Bon".into(),
            PathBuf::from("C:/Jeux/bon.exe"),
            Some(PathBuf::from("C:/Jeux")),
        ));
        c.jeux.push(Jeu::nouveau(
            mauvais,
            "Mauvais".into(),
            chemin_non_utf8(),
            Some(chemin_non_utf8()),
        ));

        c.sauvegarder(&d.config)
            .expect("la bibliothèque s'enregistre");
        let relue = Config::depuis_json(&fs::read_to_string(&d.config).unwrap()).unwrap();
        assert_eq!(relue.jeux.len(), 2);
        assert_eq!(relue.jeux[0].exe, PathBuf::from("C:/Jeux/bon.exe"));
        assert!(relue.jeux[1].exe.to_string_lossy().contains('\u{fffd}'));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fichier_enregistre_par_le_bloc_notes_reste_lisible() {
        // Le Bloc-notes ajoute une marque d'ordre des octets en tête du fichier.
        let json = serde_json::to_string(&Config::default()).unwrap();
        let config = Config::depuis_json(&format!("\u{feff}{json}"));
        assert!(config.is_ok(), "{config:?}");
    }

    #[test]
    fn lecture_distingue_absent_invalide_et_illisible() {
        let dir = std::env::temp_dir().join(format!("omni_test_lecture_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Dossiers::depuis_racine(dir.clone());
        assert!(matches!(
            Config::lire_fichier(&d.config),
            Chargement::Absente
        ));

        Config::default().sauvegarder(&d.config).unwrap();
        assert!(matches!(
            Config::lire_fichier(&d.config),
            Chargement::Lue(_)
        ));

        // Octets qui ne sont pas de l'UTF-8 : le fichier existe, sa lecture échoue.
        fs::write(&d.config, [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(
            Config::lire_fichier(&d.config),
            Chargement::Illisible(_)
        ));
        assert!(
            bak_du_dossier(&dir).is_empty(),
            "rien n'est copié ni écrasé quand la lecture échoue"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn emplacements_des_donnees_figes() {
        let racine = std::env::temp_dir().join(format!("omni_test_dos_{}", std::process::id()));
        let d = Dossiers::depuis_racine(racine.clone());
        assert_eq!(d.config, racine.join("config.json"));
        assert_eq!(d.icones, racine.join("icones"));
        assert_eq!(d.cache, racine.join("cache_icones"));
        assert_eq!(d.sauvegardes, racine.join("sauvegardes"));
        assert_eq!(d.jaquettes, racine.join("jaquettes"));
        assert_eq!(d.cle_api, racine.join("cle_steamgriddb.txt"));
        assert!(d.icones.is_dir() && d.cache.is_dir());
        assert!(d.sauvegardes.is_dir() && d.jaquettes.is_dir());
        let _ = fs::remove_dir_all(&racine);
    }

    #[test]
    fn aller_retour_json() {
        let dir = std::env::temp_dir().join(format!("omni_test_cfg_{}", std::process::id()));
        let d = Dossiers::depuis_racine(dir.clone());
        let mut c = Config::default();
        let id = c.nouvel_id();
        c.jeux.push(Jeu::nouveau(
            id,
            "Test".into(),
            PathBuf::from("C:/Jeux/Test/test.exe"),
            None,
        ));
        c.sauvegarder(&d.config).unwrap();
        let relu = Config::charger(&d.config);
        assert_eq!(relu.jeux, c.jeux);
        assert_eq!(relu.prochain_id, 2);
        assert!(relu.contient_exe(Path::new("c:\\jeux\\test\\TEST.EXE")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn config_corrompue_donne_defaut() {
        let dir = std::env::temp_dir().join(format!("omni_test_bad_{}", std::process::id()));
        let d = Dossiers::depuis_racine(dir.clone());
        fs::write(&d.config, "{ pas du json").unwrap();
        let c = Config::charger(&d.config);
        assert!(c.jeux.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn config_v2_se_charge() {
        let v2 = r#"{"version":2,"taille_tuile":140.0,"fermer_apres_lancement":true,
            "tri":"Nom","dernier_dossier_scan":null,"prochain_id":2,
            "jeux":[{"id":1,"nom":"Ancien","exe":"C:/Jeux/a.exe","ajoute_le":5}]}"#;
        let c = Config::depuis_json(v2).unwrap();
        assert_eq!(c.version, VERSION_CONFIG);
        assert_eq!(c.theme, Theme::Omni);
        assert_eq!(c.jeux[0].temps_jeu, 0);
        assert!(c.jeux[0].tags.is_empty());
    }

    #[test]
    fn config_v3_se_charge() {
        let v3 = r#"{"version":3,"taille_tuile":140.0,"tri":"Nom","prochain_id":2,
            "jeux":[{"id":1,"nom":"Ancien","exe":"C:/Jeux/a.exe","tags":["Coop"]}]}"#;
        let c = Config::depuis_json(v3).unwrap();
        assert_eq!(c.version, VERSION_CONFIG);
        assert_eq!(c.affichage, Affichage::Grille);
        assert!(c.afficher_recents);
        assert!(c.verifier_maj);
        assert!(c.fond_anime && c.sons);
        assert!(!c.demarrer_plein_ecran && !c.bascule_manette);
        assert_eq!(c.style_plein_ecran, StylePleinEcran::Xmb);
        assert_eq!(c.jeux[0].statut, Statut::Aucun);
        assert!(c.jeux[0].notes.is_empty());
        assert!(c.jeux[0].jaquette.is_none());
    }

    #[test]
    fn un_nom_d_image_hors_du_dossier_est_oublie() {
        let json = r#"{"prochain_id":5,"jeux":[
            {"id":1,"nom":"A","exe":"C:/a.exe","jaquette":"C:\\Users\\moi\\doc.png"},
            {"id":2,"nom":"B","exe":"C:/b.exe","banniere":"..\\..\\config.json"},
            {"id":3,"nom":"C","exe":"C:/c.exe","icone_perso":"../secret.png"},
            {"id":4,"nom":"D","exe":"C:/d.exe","jaquette":"4_jaquette_1.png"}]}"#;
        let c = Config::depuis_json(json).unwrap();
        assert_eq!(c.jeux[0].jaquette, None);
        assert_eq!(c.jeux[1].banniere, None);
        assert_eq!(c.jeux[2].icone_perso, None);
        assert_eq!(c.jeux[3].jaquette.as_deref(), Some("4_jaquette_1.png"));
    }

    #[test]
    fn statut_et_notes_survivent_a_l_aller_retour() {
        let mut c = Config::default();
        c.jeux
            .push(Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None));
        c.jeux[0].statut = Statut::Termine;
        c.jeux[0].notes = "Fin secrète à faire".into();
        let relu = Config::depuis_json(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(relu.jeux, c.jeux);
    }

    #[test]
    fn statuts_utilises_avec_leur_compte() {
        let mut c = Config::default();
        for (i, s) in [
            Statut::Termine,
            Statut::Aucun,
            Statut::Termine,
            Statut::AJouer,
        ]
        .into_iter()
        .enumerate()
        {
            let chemin = PathBuf::from(format!("C:/{i}.exe"));
            c.jeux
                .push(Jeu::nouveau(i as u64, "J".into(), chemin, None));
            c.jeux[i].statut = s;
        }
        assert_eq!(c.statuts(), vec![(Statut::AJouer, 1), (Statut::Termine, 2)]);
    }

    #[test]
    fn recents_tries_et_limites() {
        let mut c = Config::default();
        for (i, t) in [Some(10), None, Some(30), Some(20)].into_iter().enumerate() {
            let chemin = PathBuf::from(format!("C:/{i}.exe"));
            c.jeux
                .push(Jeu::nouveau(i as u64, "J".into(), chemin, None));
            c.jeux[i].dernier_lancement = t;
        }
        assert_eq!(c.recents(2), vec![2, 3]);
        assert_eq!(c.recents(10), vec![2, 3, 0], "jamais lancé : exclu");
    }

    #[test]
    fn tags_sans_doublon_et_renommage() {
        let mut c = Config::default();
        for nom in ["A", "B"] {
            let id = c.nouvel_id();
            c.jeux.push(Jeu::nouveau(
                id,
                nom.into(),
                PathBuf::from(format!("C:/{nom}.exe")),
                None,
            ));
        }
        assert!(c.jeux[0].ajouter_tag("Coop"));
        assert!(!c.jeux[0].ajouter_tag(" coop "));
        c.jeux[1].ajouter_tag("COOP");
        c.jeux[1].ajouter_tag("Rétro");
        assert_eq!(
            c.tags(),
            vec![("Coop".to_string(), 2), ("Rétro".to_string(), 1)]
        );
        c.renommer_tag("coop", "Multi");
        assert!(c.jeux.iter().all(|j| j.a_tag("multi")));
        c.supprimer_tag("Multi");
        assert_eq!(c.tags(), vec![("Rétro".to_string(), 1)]);
    }

    #[test]
    fn fusion_ignore_les_doublons() {
        let mut a = Config::default();
        let id = a.nouvel_id();
        a.jeux.push(Jeu::nouveau(
            id,
            "A".into(),
            PathBuf::from("C:/a.exe"),
            None,
        ));
        let mut b = Config::default();
        b.jeux.push(Jeu::nouveau(
            1,
            "A bis".into(),
            PathBuf::from("c:\\A.EXE"),
            None,
        ));
        b.jeux
            .push(Jeu::nouveau(2, "B".into(), PathBuf::from("C:/b.exe"), None));
        assert_eq!(a.fusionner(b), 1);
        assert_eq!(a.jeux.len(), 2);
        assert_ne!(a.jeux[0].id, a.jeux[1].id);
    }

    #[test]
    fn sessions_plafonnees_cumul_conserve() {
        let mut j = Jeu::nouveau(1, "A".into(), PathBuf::from("C:/a.exe"), None);
        for i in 0..(SESSIONS_MAX as u64 + 5) {
            j.ajouter_session(i, 10);
        }
        assert_eq!(j.sessions.len(), SESSIONS_MAX);
        assert_eq!(j.temps_jeu, 10 * (SESSIONS_MAX as u64 + 5));
        assert_eq!(j.sessions[0].debut, 5);
    }
}
