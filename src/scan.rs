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
mod tests;
