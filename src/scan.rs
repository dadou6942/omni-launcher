//! Scan d'un dossier de jeux : chaque sous-dossier est considéré comme un jeu,
//! sauf s'il regroupe lui-même plusieurs jeux (voir [`regrouper`]).
//! Tous les `.exe` utiles sont proposés, le plus probable est pré-coché, et
//! les exécutables parasites (désinstalleurs, redistribuables, crash
//! reporters…) sont écartés.

use crate::config::cle_chemin;
use crate::journal;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

/// Profondeur de parcours depuis chaque entrée du dossier scanné : laisse la
/// place à un dossier de collection (`collection/1234/Jeu/Jeu/jeu.exe`).
const PROFONDEUR_MAX: usize = 8;
const ENTREES_MAX_PAR_JEU: usize = 200_000;
/// Entrées parcourues pour savoir si un dossier réunit plusieurs jeux.
const ENTREES_MAX_SONDAGE: usize = 20_000;
/// Groupe des exe posés directement dans le dossier scanné.
const GROUPE_ISOLES: &str = "(fichiers isolés)";

#[derive(Debug, Clone)]
pub struct Candidat {
    pub exe: PathBuf,
    pub nom: String,
    /// Dossier du jeu (sous-dossier du dossier scanné) ou l'exe lui-même
    /// s'il est posé directement dans le dossier scanné.
    pub cible_suppression: PathBuf,
    /// Pré-sélectionné dans la fenêtre de revue.
    pub coche: bool,
    /// Libellé du groupe (nom du dossier du jeu).
    pub groupe: String,
    /// Déjà dans la bibliothèque : signalé, jamais importé.
    pub doublon: bool,
    /// Écarté par le filtre des utilitaires : proposé à part, jamais coché
    /// d'office.
    pub ignore: bool,
}

impl Candidat {
    /// Nom du fichier, pour distinguer deux exécutables d'un même jeu.
    pub fn fichier(&self) -> String {
        let nom = self.exe.file_name().unwrap_or_default();
        nom.to_string_lossy().into_owned()
    }
}

/// Coche ou décoche tous les jeux proposés, hors doublons et fichiers ignorés.
pub fn cocher_tout(candidats: &mut [Candidat], valeur: bool) {
    for c in candidats {
        c.coche = valeur && !c.doublon && !c.ignore;
    }
}

/// Coche le premier exécutable de chaque jeu, hors doublons et fichiers ignorés.
pub fn cocher_principaux(candidats: &mut [Candidat]) {
    let mut vus = HashSet::new();
    for c in candidats {
        let principal = vus.insert(c.groupe.clone()) || c.groupe == GROUPE_ISOLES;
        c.coche = principal && !c.doublon && !c.ignore;
    }
}

/// Suites de lettres qui, n'importe où dans le nom d'un exe, désignent un
/// utilitaire. Assez longues pour ne pas se former par hasard entre deux mots :
/// « unins » écartait « RunInShadows ».
const EXE_PARASITES: &[&str] = &[
    "uninstall",
    "redist",
    "crashhandler",
    "crashreport",
    "crashpad",
    "crashsender",
    "crashdump",
    "errorreport",
    "bugreport",
    "updater",
    "cefprocess",
    "cefsharp",
    "subprocess",
    "webhelper",
    "prereq",
    "zfgamebrowser",
    "sendlogs",
];

/// Débuts de nom qui désignent un composant ou un outil connu.
const DEBUTS_PARASITES: &[&str] = &[
    "uninst",
    "vcredist",
    "dxsetup",
    "dxwebsetup",
    "dxdiag",
    "directx",
    "dotnet",
    "ndp4",
    "oalinst",
    "beservice",
    "quicksfv",
    "vulkaninfo",
    "7z",
];

/// Utilitaires reconnus à leur nom complet, chiffres et séparateurs retirés :
/// ces mots peuvent figurer dans le titre d'un jeu.
const NOMS_PARASITES: &[&str] = &["unins", "elevate", "cleanup", "touchup", "physx"];

/// Groupe des exécutables écartés, montrés à part dans la revue.
pub const GROUPE_IGNORES: &str = "Fichiers ignorés";

/// Dossiers ignorés entièrement pendant le parcours.
const DOSSIERS_PARASITES: &[&str] = &[
    "_commonredist",
    "commonredist",
    "redist",
    "redistributable",
    "redistributables",
    "directx",
    "dotnet",
    "vcredist",
    "__installer",
    "_installer",
    "installer",
    "installers",
    "prerequisites",
    "prereqs",
    "support",
    "__support",
    "thirdparty",
    "crashreportclient",
    "easyanticheat",
    "battleye",
    "uninstall",
    "crashpad",
    "monobleedingedge",
    "engine",
    "$recycle.bin",
    "system volume information",
];

/// Sous-dossiers qui font partie d'un jeu sans en être un : un dossier dont
/// les exe se répartissent entre eux reste un seul jeu.
const DOSSIERS_TECHNIQUES: &[&str] = &[
    "bin", "bin32", "bin64", "binaries", "x64", "x86", "win32", "win64", "game", "launcher",
    "tools", "utils", "data", "content", "plugins", "mods", "dlc", "extras", "ffmpeg",
];

/// Mots qui font baisser la priorité sans exclure l'exe.
const EXE_SECONDAIRES: &[&str] = &[
    "config",
    "settings",
    "editor",
    "server",
    "dedicated",
    "tool",
    "benchmark",
    "launcherpatcher",
    "modmanager",
    "debug",
];

/// Mots qui désignent un utilitaire seulement quand ils forment un mot du
/// nom entier : « Setup.exe » ou « GameSetup.exe », pas un jeu qui les contient.
const MOTS_PARASITES: &[&str] = &["setup", "install", "installer", "helper", "notification"];

pub fn est_exe_parasite(exe: &Path) -> bool {
    // Sans séparateurs : « crash_report_client » doit valoir « crashreportclient ».
    let stem = normaliser(&stem_minuscule(exe));
    let sans_chiffres = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    EXE_PARASITES.iter().any(|m| stem.contains(m))
        || DEBUTS_PARASITES.iter().any(|m| stem.starts_with(m))
        || NOMS_PARASITES.contains(&sans_chiffres)
        || est_installeur_physx(&stem)
        || mots_du_nom(exe)
            .iter()
            .any(|m| MOTS_PARASITES.contains(&m.as_str()))
}

/// « PhysX_9.19_SystemSoftware.exe » : le pilote, pas un jeu dont le nom commence ainsi.
fn est_installeur_physx(stem: &str) -> bool {
    stem.starts_with("physx") && stem.contains("systemsoftware")
}

/// Mots d'un nom de fichier, coupés sur les séparateurs et sur les majuscules :
/// « GameSetup_x64 » donne `game`, `setup`, `x`. Les chiffres sont ignorés.
fn mots_du_nom(exe: &Path) -> Vec<String> {
    let Some(stem) = exe.file_stem() else {
        return Vec::new();
    };
    let mut mots = Vec::new();
    let mut courant = String::new();
    let mut precedent_minuscule = false;
    for c in stem.to_string_lossy().chars() {
        let coupe = !c.is_alphabetic() || (c.is_uppercase() && precedent_minuscule);
        if coupe && !courant.is_empty() {
            mots.push(std::mem::take(&mut courant).to_lowercase());
        }
        if c.is_alphabetic() {
            courant.push(c);
        }
        precedent_minuscule = c.is_lowercase();
    }
    if !courant.is_empty() {
        mots.push(courant.to_lowercase());
    }
    mots
}

pub fn est_dossier_parasite(nom: &str) -> bool {
    let n = nom.to_lowercase();
    DOSSIERS_PARASITES.contains(&n.as_str())
}

fn est_exe(p: &Path) -> bool {
    p.extension()
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false)
}

fn stem_minuscule(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Ne garde que les lettres et chiffres, en minuscules.
fn normaliser(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Si l'utilisateur choisit une bibliothèque Steam, on descend
/// automatiquement dans `steamapps/common`.
pub fn resoudre_racine(racine: &Path) -> PathBuf {
    for sous in ["steamapps/common", "common"] {
        let candidat = racine.join(sous);
        let nom_ok = sous != "common"
            || racine
                .file_name()
                .map(|n| n.eq_ignore_ascii_case("steamapps"))
                .unwrap_or(false);
        if nom_ok && candidat.is_dir() {
            return candidat;
        }
    }
    racine.to_path_buf()
}

/// Note de « probabilité d'être l'exe principal » du jeu.
pub fn score(exe: &Path, dossier_jeu: &Path, taille: u64) -> i32 {
    let stem = stem_minuscule(exe);
    let stem_n = normaliser(&stem);
    let dossier_n = normaliser(
        &dossier_jeu
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );

    let profondeur = exe
        .strip_prefix(dossier_jeu)
        .map(|r| r.components().count().saturating_sub(1))
        .unwrap_or(0) as i32;

    let mut s = -15 * profondeur;

    if !stem_n.is_empty() && !dossier_n.is_empty() {
        if stem_n == dossier_n {
            s += 100;
        } else if dossier_n.contains(&stem_n) || stem_n.contains(&dossier_n) {
            s += 60;
        } else {
            let commun = stem_n
                .chars()
                .zip(dossier_n.chars())
                .take_while(|(a, b)| a == b)
                .count();
            if commun >= 4 {
                s += 20;
            }
        }
    }

    if EXE_SECONDAIRES.iter().any(|m| stem.contains(m)) {
        s -= 40;
    }
    if stem.contains("shipping") {
        s += 20;
    }

    let chemin = exe.to_string_lossy().to_lowercase();
    if chemin.contains("win64") || chemin.contains("x64") {
        s += 5;
    }
    if chemin.contains("win32") || chemin.contains("x86") {
        s -= 5;
    }

    s + ((taille / 1_000_000).min(200) / 10) as i32
}

/// Transforme un nom technique en nom lisible :
/// `Hollow_Knight-Win64-Shipping` → `Hollow Knight`.
pub fn embellir_nom(brut: &str) -> String {
    let mut s = brut.to_string();
    for suffixe in [
        "-win64-shipping",
        "-win32-shipping",
        "-shipping",
        "_x64",
        "_x86",
        "_64",
        "-x64",
        "_win64",
    ] {
        if s.to_lowercase().ends_with(suffixe) {
            s.truncate(s.len() - suffixe.len());
        }
    }

    // Séparateurs → espaces, et découpage CamelCase.
    let mut sortie = String::with_capacity(s.len() + 8);
    let mut precedent: Option<char> = None;
    for c in s.chars() {
        let c = if matches!(c, '_' | '-' | '.') { ' ' } else { c };
        if let Some(p) = precedent
            && c.is_uppercase()
            && p.is_lowercase()
        {
            sortie.push(' ');
        }
        sortie.push(c);
        precedent = Some(c);
    }
    let propre = sortie.split_whitespace().collect::<Vec<_>>().join(" ");
    if propre.is_empty() {
        brut.to_string()
    } else {
        propre
    }
}

/// Scanne `racine`. `deja_present` permet de signaler les exe déjà dans la
/// bibliothèque ; `progression(fait, total, nom)` est appelé pour chaque dossier.
pub fn scanner(
    racine: &Path,
    deja_present: impl Fn(&Path) -> bool,
    mut progression: impl FnMut(usize, usize, &str),
    annule: &AtomicBool,
) -> Vec<Candidat> {
    let racine = resoudre_racine(racine);
    let mut resultats = Vec::new();

    let Ok(lecture) = journal::noter(
        "Lecture du dossier à scanner",
        std::fs::read_dir(&racine).map_err(|e| format!("{} : {e}", racine.display())),
    ) else {
        return resultats;
    };
    let mut entrees: Vec<PathBuf> = lecture.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entrees.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    let total = entrees.len();
    let mut ignores: Vec<PathBuf> = Vec::new();

    for (i, chemin) in entrees.into_iter().enumerate() {
        if annule.load(Ordering::Relaxed) {
            break;
        }
        let nom_entree = chemin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        progression(i, total, &nom_entree);

        // Exécutable posé directement dans le dossier scanné.
        if chemin.is_file() {
            if !est_exe(&chemin) {
                continue;
            }
            if est_exe_parasite(&chemin) {
                ignores.push(chemin);
            } else {
                let doublon = deja_present(&chemin);
                resultats.push(Candidat {
                    nom: nom_depuis_exe(&chemin),
                    cible_suppression: chemin.clone(),
                    exe: chemin,
                    coche: !doublon,
                    groupe: GROUPE_ISOLES.into(),
                    doublon,
                    ignore: false,
                });
            }
            continue;
        }

        if !chemin.is_dir() || est_dossier_parasite(&nom_entree) {
            continue;
        }

        let exes_du_dossier = lister_exes(&chemin, annule);
        // Annulé pendant le parcours : la liste est incomplète, on ne la propose pas.
        if annule.load(Ordering::Relaxed) {
            break;
        }
        ignores.extend(exes_du_dossier.ignores);
        for (prefixe, exes) in regrouper(exes_du_dossier.utiles, 0) {
            let dossier_jeu = chemin.join(&prefixe);
            // Un exe isolé n'a pas de dossier : il se nomme d'après son fichier.
            let dossier_nom = if dossier_jeu.is_file() {
                dossier_jeu.with_extension("")
            } else {
                dossier_du_nom(&chemin, &prefixe, &exes)
            };
            ajouter_jeu(
                &mut resultats,
                &chemin,
                &dossier_jeu,
                &dossier_nom,
                exes,
                &deja_present,
            );
        }
    }
    progression(total, total, "");
    resultats.extend(
        ignores
            .into_iter()
            .filter(|exe| !deja_present(exe))
            .map(candidat_ignore),
    );
    resultats
}

/// Résultat du scan de plusieurs dossiers.
#[derive(Debug, Default)]
pub struct Bilan {
    pub candidats: Vec<Candidat>,
    /// Dossiers introuvables : disque débranché, dossier déplacé.
    pub absents: Vec<PathBuf>,
    /// Dossiers présents que le système refuse de lire (droits, disque en erreur).
    pub illisibles: Vec<PathBuf>,
}

/// Scanne plusieurs dossiers à la suite. Un exécutable commun à deux d'entre
/// eux n'est proposé qu'une fois.
pub fn scanner_tous(
    racines: &[PathBuf],
    deja_present: impl Fn(&Path) -> bool,
    mut progression: impl FnMut(usize, usize, &str),
    annule: &AtomicBool,
) -> Bilan {
    /// Part de la progression totale qui revient à chaque dossier.
    const PART: usize = 1000;
    let mut vus = HashSet::new();
    let mut bilan = Bilan::default();
    for (i, racine) in racines.iter().enumerate() {
        if !racine.is_dir() {
            bilan.absents.push(racine.clone());
            continue;
        }
        if let Err(e) = std::fs::read_dir(racine) {
            journal::erreur(
                "Lecture du dossier à scanner",
                format!("{} : {e}", racine.display()),
            );
            bilan.illisibles.push(racine.clone());
            continue;
        }
        let avancer = |fait: usize, total: usize, nom: &str| {
            let part = fait * PART / total.max(1);
            progression(i * PART + part, racines.len() * PART, nom);
        };
        let trouves = scanner(racine, &deja_present, avancer, annule);
        let nouveaux = trouves
            .into_iter()
            .filter(|c| vus.insert(cle_chemin(&c.exe)));
        bilan.candidats.extend(nouveaux);
    }
    bilan
}

fn nom_depuis_exe(exe: &Path) -> String {
    embellir_nom(&exe.file_stem().unwrap_or_default().to_string_lossy())
}

/// Fichier écarté par le filtre. Sa cible de suppression est lui-même : on ne
/// sait pas de quel jeu il dépend.
fn candidat_ignore(exe: PathBuf) -> Candidat {
    Candidat {
        nom: nom_depuis_exe(&exe),
        cible_suppression: exe.clone(),
        exe,
        coche: false,
        groupe: GROUPE_IGNORES.into(),
        doublon: false,
        ignore: true,
    }
}

/// Exécutables d'un dossier, en chemins relatifs pour les utiles.
#[derive(Default)]
struct ExesDuDossier {
    /// Avec leur taille.
    utiles: Vec<(PathBuf, u64)>,
    /// Chemins complets des utilitaires écartés.
    ignores: Vec<PathBuf>,
}

/// Exe sous `dossier`, hors dossiers de redistribuables. Le
/// parcours s'arrête dès que `annule` est levé : un gros dossier ne retient
/// pas l'annulation jusqu'à la fin de son exploration.
fn lister_exes(dossier: &Path, annule: &AtomicBool) -> ExesDuDossier {
    lister_exes_jusqua(dossier, annule, ENTREES_MAX_PAR_JEU)
}

fn lister_exes_jusqua(dossier: &Path, annule: &AtomicBool, limite: usize) -> ExesDuDossier {
    let mut exes = ExesDuDossier::default();
    let parcours = WalkDir::new(dossier)
        .max_depth(PROFONDEUR_MAX)
        .into_iter()
        .filter_entry(|e| {
            !(e.file_type().is_dir()
                && e.depth() > 0
                && est_dossier_parasite(&e.file_name().to_string_lossy()))
        })
        .take(limite)
        .take_while(|_| !annule.load(Ordering::Relaxed))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && est_exe(e.path()));
    for e in parcours {
        if est_exe_parasite(e.path()) {
            exes.ignores.push(e.into_path());
        } else if let Ok(relatif) = e.path().strip_prefix(dossier) {
            let taille = e.metadata().map(|m| m.len()).unwrap_or(0);
            exes.utiles.push((relatif.to_path_buf(), taille));
        }
    }
    exes
}

fn composant(p: &Path, niveau: usize) -> Option<String> {
    p.components()
        .nth(niveau)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
}

fn prefixe(p: &Path, niveau: usize) -> PathBuf {
    p.components().take(niveau).collect()
}

/// Répartit les exe (relatifs au dossier scanné) entre les jeux. Renvoie, pour
/// chaque jeu, son dossier (relatif) et ses exe.
///
/// Un dossier est une collection de jeux quand au moins deux de ses
/// sous-dossiers non techniques contiennent des exe : chacun est alors examiné
/// à son tour. Un exe posé à côté d'eux, à la racine de la collection, est un
/// jeu à part : il ne reçoit pas le dossier entier, que la suppression
/// enverrait à la corbeille avec les autres jeux. Il est rendu sous la forme
/// `(son chemin, [lui])`.
fn regrouper(exes: Vec<(PathBuf, u64)>, niveau: usize) -> Vec<(PathBuf, Vec<(PathBuf, u64)>)> {
    let Some((premier, _)) = exes.first() else {
        return Vec::new();
    };
    let ici = prefixe(premier, niveau);
    let (directs, autres): (Vec<_>, Vec<_>) = exes
        .into_iter()
        .partition(|(p, _)| p.components().count() == niveau + 1);
    let groupes = par_sous_dossier(autres, niveau);
    let jeux_distincts = groupes
        .keys()
        .filter(|n| !DOSSIERS_TECHNIQUES.contains(&n.as_str()))
        .count();
    if jeux_distincts < 2 {
        let tout = directs.into_iter().chain(groupes.into_values().flatten());
        return vec![(ici, tout.collect())];
    }
    let isoles = directs.into_iter().map(|e| (e.0.clone(), vec![e]));
    let sous_jeux = groupes.into_values().flat_map(|g| regrouper(g, niveau + 1));
    isoles.chain(sous_jeux).collect()
}

/// Les exe rangés par sous-dossier du niveau `niveau`, sans la casse.
fn par_sous_dossier(
    exes: Vec<(PathBuf, u64)>,
    niveau: usize,
) -> BTreeMap<String, Vec<(PathBuf, u64)>> {
    let mut groupes: BTreeMap<String, Vec<(PathBuf, u64)>> = BTreeMap::new();
    for e in exes {
        let cle = composant(&e.0, niveau).unwrap_or_default().to_lowercase();
        groupes.entry(cle).or_default().push(e);
    }
    groupes
}

/// `true` si `dossier` réunit plusieurs jeux : le supprimer en emporterait
/// plus d'un. Le parcours est borné, pour ne pas peser quand on l'appelle au
/// moment où l'on demande la suppression.
pub fn contient_plusieurs_jeux(dossier: &Path) -> bool {
    let exes = lister_exes_jusqua(dossier, &AtomicBool::new(false), ENTREES_MAX_SONDAGE);
    regrouper(exes.utiles, 0).len() >= 2
}

/// Dossier qui donne son nom au jeu. Un dossier sans lettre (`5288`, numéro
/// de collection) cède la place au dossier unique qu'il contient.
fn dossier_du_nom(racine: &Path, dossier_jeu: &Path, exes: &[(PathBuf, u64)]) -> PathBuf {
    let mut relatif = dossier_jeu.to_path_buf();
    loop {
        let absolu = racine.join(&relatif);
        let sans_lettre = absolu
            .file_name()
            .is_some_and(|n| !n.to_string_lossy().chars().any(char::is_alphabetic));
        let niveau = relatif.components().count();
        let suivant = exes.first().and_then(|(p, _)| composant(p, niveau));
        let tous_dedans = suivant.as_deref().is_some_and(|s| {
            exes.iter().all(|(p, _)| {
                p.components().count() > niveau + 1 && composant(p, niveau).as_deref() == Some(s)
            })
        });
        match suivant {
            Some(s) if sans_lettre && tous_dedans => relatif.push(s),
            _ => return absolu,
        }
    }
}

/// Ajoute les candidats d'un jeu, l'exe le plus probable en premier.
fn ajouter_jeu(
    resultats: &mut Vec<Candidat>,
    racine: &Path,
    dossier_jeu: &Path,
    dossier_nom: &Path,
    exes: Vec<(PathBuf, u64)>,
    deja_present: &impl Fn(&Path) -> bool,
) {
    let mut exes: Vec<(PathBuf, i32)> = exes
        .into_iter()
        .map(|(relatif, taille)| {
            let exe = racine.join(relatif);
            let s = score(&exe, dossier_nom, taille);
            (exe, s)
        })
        .collect();
    // Meilleur score en premier, puis ordre alphabétique pour la stabilité.
    exes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let nom_jeu = embellir_nom(
        &dossier_nom
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    // Un autre exécutable de ce jeu a été choisi : ne pas proposer celui-ci.
    let deja_la = exes.iter().any(|(exe, _)| deja_present(exe));
    for (rang, (exe, _)) in exes.into_iter().enumerate() {
        let doublon = deja_present(&exe);
        let nom = if rang == 0 {
            nom_jeu.clone()
        } else {
            format!("{nom_jeu} – {}", nom_depuis_exe(&exe))
        };
        resultats.push(Candidat {
            exe,
            nom,
            cible_suppression: dossier_jeu.to_path_buf(),
            coche: !deja_la && rang == 0,
            groupe: nom_jeu.clone(),
            doublon,
            ignore: false,
        });
    }
}

/// Dossier du jeu auquel appartient `exe`, en traitant `dossier` comme une
/// entrée de scan. Sert à réparer les jeux importés quand un dossier de
/// collection était pris pour un seul jeu.
pub fn dossier_du_jeu(dossier: &Path, exe: &Path) -> Option<PathBuf> {
    let relatif = exe.strip_prefix(dossier).ok()?;
    regrouper(lister_exes(dossier, &AtomicBool::new(false)).utiles, 0)
        .into_iter()
        .find(|(_, exes)| exes.iter().any(|(p, _)| p == relatif))
        .map(|(prefixe, _)| dossier.join(prefixe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn creer(base: &Path, rel: &str, octets: usize) {
        let p = base.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![0u8; octets]).unwrap();
    }

    #[test]
    fn des_jeux_dont_le_nom_contient_crash_ou_report_ne_sont_plus_ecartes() {
        for jeu in [
            "Crash Bandicoot.exe",
            "CrashBandicoot.exe",
            "Crashlands.exe",
            "Crashday.exe",
            "Crash Team Racing.exe",
            "ReportSimulator.exe",
            // « unins » à cheval sur deux mots, « elevate » ou « reporter » dans un titre.
            "RunInShadows.exe",
            "RUNINSHADOWS.exe",
            "Elevated Dread.exe",
            "The Reporters.exe",
            "Cleanup Crew.exe",
            "Physxology.exe",
        ] {
            assert!(!est_exe_parasite(Path::new(jeu)), "{jeu} écarté à tort");
        }
    }

    #[test]
    fn les_vrais_utilitaires_restent_ecartes() {
        for outil in [
            "CrashHandler64.exe",
            "crashpad_handler.exe",
            "CrashReporter.exe",
            "crash_report_client.exe",
            "Setup.exe",
            "game_setup.exe",
            "GameSetup.exe",
            "Installer.exe",
            "install.exe",
            "Helper.exe",
            "bugreport.exe",
            "dxsetup.exe",
            "Uninstall.exe",
            "uninst.exe",
            "unins001.exe",
            "MonJeu_Uninstaller.exe",
            "elevate.exe",
            "Cleanup.exe",
            "Touchup.exe",
            "PhysX_9.19_SystemSoftware.exe",
            "dotNetFx40_Full_x86_x64.exe",
            "NDP472-KB4054530-x86-x64.exe",
            "notification_helper.exe",
            "GameUpdater.exe",
            "7za.exe",
        ] {
            assert!(est_exe_parasite(Path::new(outil)), "{outil} non écarté");
        }
    }

    #[test]
    fn filtres() {
        assert!(est_exe_parasite(Path::new("unins000.exe")));
        assert!(est_exe_parasite(Path::new("UnityCrashHandler64.exe")));
        assert!(est_exe_parasite(Path::new("VC_redist.x64.exe")));
        assert!(!est_exe_parasite(Path::new("HollowKnight.exe")));
        assert!(est_dossier_parasite("_CommonRedist"));
        assert!(!est_dossier_parasite("Binaries"));
    }

    #[test]
    fn noms() {
        assert_eq!(embellir_nom("Hollow_Knight"), "Hollow Knight");
        assert_eq!(embellir_nom("HollowKnight"), "Hollow Knight");
        assert_eq!(embellir_nom("Stray-Win64-Shipping"), "Stray");
        assert_eq!(embellir_nom("Celeste"), "Celeste");
    }

    #[test]
    fn scan_complet() {
        let base = std::env::temp_dir().join(format!("omni_test_scan_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        // Jeu Unity
        creer(&base, "Hollow Knight/hollow_knight.exe", 1000);
        creer(&base, "Hollow Knight/UnityCrashHandler64.exe", 1000);
        creer(&base, "Hollow Knight/unins000.exe", 1000);
        // Jeu Unreal : lanceur racine + exe Shipping profond
        creer(&base, "Stray/Stray.exe", 500);
        creer(
            &base,
            "Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe",
            5000,
        );
        creer(
            &base,
            "Stray/Engine/Binaries/Win64/CrashReportClient.exe",
            100,
        );
        // Redistribuables à ignorer
        creer(&base, "Celeste/Celeste.exe", 1000);
        creer(&base, "Celeste/_CommonRedist/DirectX/DXSETUP.exe", 100);
        // Exe isolé et dossier sans exe
        creer(&base, "Tetris.exe", 100);
        creer(&base, "Vide/lisezmoi.txt", 10);
        // Déjà présent dans la bibliothèque
        creer(&base, "Deja/Deja.exe", 100);

        let deja = base.join("Deja/Deja.exe");
        let annule = AtomicBool::new(false);
        let r = scanner(&base, |p| p == deja, |_, _, _| {}, &annule);

        let coches: Vec<_> = r
            .iter()
            .filter(|c| c.coche)
            .map(|c| c.nom.as_str())
            .collect();
        assert!(coches.contains(&"Hollow Knight"), "{coches:?}");
        assert!(coches.contains(&"Stray"));
        assert!(coches.contains(&"Celeste"));
        assert!(coches.contains(&"Tetris"));
        assert_eq!(coches.len(), 4, "{coches:?}");
        let doublons: Vec<_> = r.iter().filter(|c| c.doublon).collect();
        assert_eq!(doublons.len(), 1, "le doublon reste signalé");
        assert!(!doublons[0].coche, "un doublon n'est jamais pré-coché");

        // L'exe principal de Stray est celui à la racine.
        let stray = r.iter().find(|c| c.nom == "Stray").unwrap();
        assert!(stray.exe.ends_with("Stray/Stray.exe"));
        assert_eq!(stray.cible_suppression, base.join("Stray"));
        // L'exe Shipping est proposé mais non coché.
        assert!(
            r.iter()
                .any(|c| !c.coche && c.exe.ends_with("Stray-Win64-Shipping.exe"))
        );
        // Aucun utilitaire parmi les jeux : ils sont signalés à part, en fin de liste.
        let (ignores, jeux): (Vec<_>, Vec<_>) = r.iter().partition(|c| c.ignore);
        assert!(jeux.iter().all(|c| !est_exe_parasite(&c.exe)));
        let noms: Vec<_> = ignores.iter().map(|c| c.nom.as_str()).collect();
        assert_eq!(noms, ["unins000", "Unity Crash Handler64"]);
        assert!(ignores.iter().all(|c| !c.coche && !c.doublon));
        // Importé malgré tout, un fichier ignoré n'emporte que lui-même à la corbeille.
        assert_eq!(ignores[0].cible_suppression, ignores[0].exe);
        assert!(r[jeux.len()..].iter().all(|c| c.ignore));
        // L'exe isolé ne doit jamais cibler le dossier scanné pour la suppression.
        let tetris = r.iter().find(|c| c.nom == "Tetris").unwrap();
        assert_eq!(tetris.cible_suppression, base.join("Tetris.exe"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn dossier_collection_separe_chaque_jeu() {
        let base = std::env::temp_dir().join(format!("omni_test_coll_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        creer(
            &base,
            "cFindergames/5288/Moon Sweepers/Moon Sweepers/MoonSweepers.exe",
            1000,
        );
        creer(&base, "cFindergames/5288/Moon Sweepers/cfinder_log.log", 10);
        creer(
            &base,
            "cFindergames/5132/Well Dweller/Well Dweller/WellDweller.exe",
            1000,
        );
        creer(
            &base,
            "cFindergames/5329/Underkeep/Underkeep/underkeep.exe",
            1000,
        );
        creer(
            &base,
            "cFindergames/5329/Underkeep/Underkeep/BsSndRpt64.exe",
            100,
        );
        // Jeu sans exe à la racine, réparti entre dossiers techniques : un seul jeu.
        creer(&base, "Crusader Kings III/binaries/ck3.exe", 1000);
        creer(&base, "Crusader Kings III/launcher/dowser.exe", 100);

        let annule = AtomicBool::new(false);
        let r = scanner(&base, |_| false, |_, _, _| {}, &annule);

        let jeu = |nom: &str| {
            r.iter()
                .find(|c| c.nom == nom)
                .unwrap_or_else(|| panic!("{nom} absent : {r:?}"))
        };
        let coll = base.join("cFindergames");
        assert_eq!(jeu("Moon Sweepers").cible_suppression, coll.join("5288"));
        assert_eq!(jeu("Well Dweller").cible_suppression, coll.join("5132"));
        let underkeep = jeu("Underkeep");
        assert_eq!(underkeep.cible_suppression, coll.join("5329"));
        assert!(underkeep.exe.ends_with("underkeep.exe"));
        assert!(underkeep.coche);
        let ck3 = jeu("Crusader Kings III");
        assert_eq!(ck3.cible_suppression, base.join("Crusader Kings III"));
        assert!(r.iter().all(|c| c.cible_suppression != coll), "{r:?}");

        assert_eq!(
            dossier_du_jeu(
                &coll,
                &coll.join("5132/Well Dweller/Well Dweller/WellDweller.exe")
            ),
            Some(coll.join("5132"))
        );
        assert_eq!(
            dossier_du_jeu(
                &base.join("Crusader Kings III"),
                &base.join("Crusader Kings III/binaries/ck3.exe")
            ),
            Some(base.join("Crusader Kings III"))
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn l_annulation_interrompt_le_parcours_d_un_dossier() {
        let base =
            std::env::temp_dir().join(format!("omni_test_annule_dans_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        for i in 0..20 {
            creer(&base, &format!("Gros/dossier{i}/jeu{i}.exe"), 100);
        }
        let libre = AtomicBool::new(false);
        assert_eq!(lister_exes(&base.join("Gros"), &libre).utiles.len(), 20);
        // Déjà annulé : rien n'est parcouru.
        let annule = AtomicBool::new(true);
        assert!(lister_exes(&base.join("Gros"), &annule).utiles.is_empty());
        // Levé pendant l'exploration du dossier : le scan rend la main sans
        // proposer un jeu à moitié exploré.
        let annule = AtomicBool::new(false);
        let r = scanner(
            &base,
            |_| false,
            |_, _, nom| {
                if nom == "Gros" {
                    annule.store(true, Ordering::Relaxed);
                }
            },
            &annule,
        );
        assert!(r.is_empty(), "{r:?}");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn scan_annule_ou_dossier_absent_ne_renvoie_rien() {
        let base = std::env::temp_dir().join(format!("omni_test_annule_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        assert!(scanner(&base, |_| false, |_, _, _| {}, &AtomicBool::new(false)).is_empty());
        creer(&base, "Jeu/Jeu.exe", 100);
        let r = scanner(&base, |_| false, |_, _, _| {}, &AtomicBool::new(true));
        assert!(r.is_empty(), "{r:?}");
        let _ = fs::remove_dir_all(&base);
    }

    /// Résultat complet d'un scan, dans l'ordre présenté à l'utilisateur.
    #[test]
    fn resultat_du_scan_fige() {
        let base = std::env::temp_dir().join(format!("omni_test_fige_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        creer(&base, "zeta_jeu/Zeta.exe", 300);
        creer(&base, "Hollow Knight/hollow_knight.exe", 1000);
        creer(&base, "Hollow Knight/unins000.exe", 1000);
        creer(&base, "Stray/Stray.exe", 500);
        creer(
            &base,
            "Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe",
            5000,
        );
        creer(&base, "Multi/Launcher.exe", 100);
        creer(&base, "Multi/Game.exe", 9000);
        creer(&base, "Multi/Editor.exe", 200);
        creer(&base, "Tetris.exe", 100);
        creer(&base, "Deja/Deja.exe", 100);
        let deja = base.join("Deja/Deja.exe");
        let relatif = |p: &Path| {
            p.strip_prefix(&base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        };
        let mut etapes = Vec::new();
        let r = scanner(
            &base,
            |p| p == deja,
            |fait, total, nom| etapes.push(format!("{fait}/{total} {nom}")),
            &AtomicBool::new(false),
        );
        let lignes: Vec<String> = r
            .iter()
            .map(|c| {
                format!(
                    "{} | {} | {} | {} | coche={} doublon={}{}",
                    c.nom,
                    relatif(&c.exe),
                    relatif(&c.cible_suppression),
                    c.groupe,
                    c.coche,
                    c.doublon,
                    if c.ignore { " ignore" } else { "" }
                )
            })
            .collect();
        assert_eq!(lignes, ATTENDU_SCAN);
        assert_eq!(etapes, ATTENDU_ETAPES);
        let _ = fs::remove_dir_all(&base);
    }

    const ATTENDU_SCAN: [&str; 10] = [
        "Deja | Deja/Deja.exe | Deja | Deja | coche=false doublon=true",
        "Hollow Knight | Hollow Knight/hollow_knight.exe | Hollow Knight | Hollow Knight | coche=true doublon=false",
        "Multi | Multi/Game.exe | Multi | Multi | coche=true doublon=false",
        "Multi – Launcher | Multi/Launcher.exe | Multi | Multi | coche=false doublon=false",
        "Multi – Editor | Multi/Editor.exe | Multi | Multi | coche=false doublon=false",
        "Stray | Stray/Stray.exe | Stray | Stray | coche=true doublon=false",
        "Stray – Stray | Stray/Hk_project/Binaries/Win64/Stray-Win64-Shipping.exe | Stray | Stray | coche=false doublon=false",
        "Tetris | Tetris.exe | Tetris.exe | (fichiers isolés) | coche=true doublon=false",
        "zeta jeu | zeta_jeu/Zeta.exe | zeta_jeu | zeta jeu | coche=true doublon=false",
        "unins000 | Hollow Knight/unins000.exe | Hollow Knight/unins000.exe | Fichiers ignorés | coche=false doublon=false ignore",
    ];
    const ATTENDU_ETAPES: [&str; 7] = [
        "0/6 Deja",
        "1/6 Hollow Knight",
        "2/6 Multi",
        "3/6 Stray",
        "4/6 Tetris.exe",
        "5/6 zeta_jeu",
        "6/6 ",
    ];

    #[test]
    fn noms_embellis() {
        assert_eq!(embellir_nom("DOOMEternal"), "DOOMEternal");
        assert_eq!(embellir_nom("game-win64-shipping"), "game");
        assert_eq!(embellir_nom("My.Game.v1.2"), "My Game v1 2");
        assert_eq!(embellir_nom("  espace  "), "espace");
        assert_eq!(embellir_nom("Jeu2Final"), "Jeu2Final");
        assert_eq!(embellir_nom("x"), "x");
    }

    #[test]
    fn bibliotheque_steam() {
        let base = std::env::temp_dir().join(format!("omni_test_steam_{}", std::process::id()));
        fs::create_dir_all(base.join("steamapps/common")).unwrap();
        assert_eq!(resoudre_racine(&base), base.join("steamapps/common"));
        assert_eq!(
            resoudre_racine(&base.join("steamapps")),
            base.join("steamapps/common")
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn un_jeu_deja_la_par_un_autre_executable_n_est_pas_recoche() {
        let d = std::env::temp_dir().join(format!("omni_scan_autre_exe_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Hades")).unwrap();
        for exe in ["Hades.exe", "HadesVK.exe"] {
            std::fs::write(d.join("Hades").join(exe), "x").unwrap();
        }
        let choisi = d.join("Hades").join("HadesVK.exe");
        let trouves = scanner(&d, |p| p == choisi, |_, _, _| {}, &AtomicBool::new(false));
        assert_eq!(trouves.len(), 2);
        assert!(trouves.iter().all(|c| !c.coche), "{trouves:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn plusieurs_dossiers_se_scannent_ensemble() {
        let d = std::env::temp_dir().join(format!("omni_scan_plusieurs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (disque, jeu) in [("ssd", "Hades"), ("hdd", "Portal")] {
            std::fs::create_dir_all(d.join(disque).join(jeu)).unwrap();
            let exe = d.join(disque).join(jeu).join(format!("{jeu}.exe"));
            std::fs::write(exe, "x").unwrap();
        }
        // Le premier dossier est donné deux fois, le troisième est débranché.
        let racines = [
            d.join("ssd"),
            d.join("absent"),
            d.join("hdd"),
            d.join("ssd"),
        ];
        let mut avancees = Vec::new();
        let bilan = scanner_tous(
            &racines,
            |_| false,
            |fait, total, _| avancees.push(fait as f32 / total as f32),
            &AtomicBool::new(false),
        );
        let noms: Vec<&str> = bilan.candidats.iter().map(|c| c.nom.as_str()).collect();
        assert_eq!(noms, ["Hades", "Portal"]);
        assert_eq!(bilan.absents, [d.join("absent")]);
        assert!(
            avancees.is_sorted(),
            "la barre ne recule jamais : {avancees:?}"
        );
        assert_eq!(avancees.last(), Some(&1.0));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn un_exe_a_cote_de_sous_jeux_ne_donne_pas_le_dossier_entier() {
        let base = std::env::temp_dir().join(format!("omni_isole_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        creer(&base, "Collection/Lancer.exe", 2000);
        creer(&base, "Collection/Jeu A/a.exe", 2000);
        creer(&base, "Collection/Jeu B/b.exe", 2000);
        let annule = AtomicBool::new(false);
        let r = scanner(&base, |_| false, |_, _, _| {}, &annule);
        let coll = base.join("Collection");
        let cible = |fichier: &str| {
            r.iter()
                .find(|c| c.exe.ends_with(fichier))
                .unwrap_or_else(|| panic!("{fichier} absent : {r:?}"))
                .cible_suppression
                .clone()
        };
        assert_eq!(cible("Lancer.exe"), coll.join("Lancer.exe"));
        assert_eq!(cible("a.exe"), coll.join("Jeu A"));
        assert_eq!(cible("b.exe"), coll.join("Jeu B"));
        assert!(r.iter().all(|c| c.cible_suppression != coll), "{r:?}");
        assert!(
            r.iter().all(|c| c.coche),
            "chacun est un jeu à part : {r:?}"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn un_dossier_de_plusieurs_jeux_est_reconnu_a_la_suppression() {
        let base = std::env::temp_dir().join(format!("omni_plusieurs_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        creer(&base, "Collection/Lancer.exe", 2000);
        creer(&base, "Collection/Jeu A/a.exe", 2000);
        creer(&base, "Collection/Jeu B/b.exe", 2000);
        creer(&base, "Seul/seul.exe", 2000);
        creer(&base, "Seul/bin/x64/seul.exe", 2000);
        creer(&base, "Seul/launcher/l.exe", 2000);
        creer(&base, "Pack/Jeu C/c.exe", 2000);
        creer(&base, "Pack/Jeu D/d.exe", 2000);
        assert!(contient_plusieurs_jeux(&base.join("Collection")));
        assert!(contient_plusieurs_jeux(&base.join("Pack")));
        assert!(!contient_plusieurs_jeux(&base.join("Seul")));
        assert!(!contient_plusieurs_jeux(&base.join("absent")));
        let _ = fs::remove_dir_all(&base);
    }
}
