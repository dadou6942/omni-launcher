//! Langue de l'interface. Le français est la langue d'origine : tous les textes
//! du code sont écrits en français, et `tr` les traduit au moment où ils
//! deviennent un élément de menu, une entrée de la palette ou un message.
//!
//! Sont traduits : le menu plein écran, la palette `Ctrl+K`, les messages et la
//! barre du bureau. Un texte absent de la table reste en français. Les noms de
//! jeux, de collections et de dossiers ne sont jamais touchés.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Langue {
    #[default]
    Francais,
    Anglais,
}

impl Langue {
    pub const TOUTES: [Langue; 2] = [Langue::Francais, Langue::Anglais];

    /// Nom de la langue, écrit dans cette langue : il se lit même si on s'est trompé.
    pub fn nom(self) -> &'static str {
        match self {
            Langue::Francais => "Français",
            Langue::Anglais => "English",
        }
    }

    /// Pour ne pas écrire le réglage dans `config.json` tant qu'il est d'origine.
    pub fn est_francais(&self) -> bool {
        *self == Langue::Francais
    }
}

thread_local! {
    /// Propre au fil d'interface : les tests, qui tournent en parallèle, ne se
    /// voient pas les uns les autres.
    static COURANTE: Cell<Langue> = const { Cell::new(Langue::Francais) };
}

pub fn definir(langue: Langue) {
    COURANTE.with(|c| c.set(langue));
}

pub fn courante() -> Langue {
    COURANTE.with(Cell::get)
}

/// Traduit un texte écrit en français ; le renvoie tel quel en français, ou si
/// rien ne le traduit.
pub fn tr(texte: &str) -> Cow<'_, str> {
    if courante() == Langue::Francais {
        return Cow::Borrowed(texte);
    }
    match traduire(texte) {
        Some(anglais) => Cow::Owned(anglais),
        None => Cow::Borrowed(texte),
    }
}

/// Même chose pour un texte qu'on possède déjà.
pub fn tr_chaine(texte: String) -> String {
    match tr(&texte) {
        Cow::Borrowed(_) => texte,
        Cow::Owned(anglais) => anglais,
    }
}

const SEPARATEURS: [&str; 3] = ["\u{a0}: ", " : ", ": "];

fn traduire(texte: &str) -> Option<String> {
    if let Some(anglais) = table().get(texte) {
        return Some((*anglais).to_string());
    }
    if let Some(anglais) = avec_nombre(texte) {
        return Some(anglais);
    }
    // « 🏷  Collections… » : le pictogramme et les points de suspension restent.
    if let Some((glyphe, reste)) = texte.split_once("  ")
        && glyphe.chars().count() <= 2
    {
        return traduire(reste).map(|r| format!("{glyphe}  {r}"));
    }
    if let Some(sans_points) = texte.strip_suffix('…')
        && let Some(anglais) = traduire(sans_points)
    {
        return Some(format!("{anglais}…"));
    }
    for (prefixe, anglais) in PREFIXES {
        if let Some(reste) = texte.strip_prefix(prefixe) {
            return Some(format!("{anglais}{}", tr(reste)));
        }
    }
    // « Aller à : Récents » : chaque côté se traduit, le nom d'un jeu reste.
    for separateur in SEPARATEURS {
        if let Some((gauche, droite)) = texte.split_once(separateur) {
            let (g, d) = (traduire(gauche), traduire(droite));
            if g.is_some() || d.is_some() {
                let g = g.unwrap_or_else(|| gauche.to_string());
                let d = d.unwrap_or_else(|| droite.to_string());
                return Some(format!("{g}: {d}"));
            }
        }
    }
    None
}

/// « 3 jeux », « 1 favori », « 14 derniers jours » : le nombre reste, le mot
/// s'accorde en anglais.
fn avec_nombre(texte: &str) -> Option<String> {
    let (nombre, mot) = texte.split_once(' ')?;
    let n: u64 = nombre.parse().ok()?;
    if let Some((singulier, pluriel)) = UNITES
        .iter()
        .find(|(f, _, _)| *f == mot)
        .map(|u| (u.1, u.2))
    {
        return Some(format!("{n} {}", if n == 1 { singulier } else { pluriel }));
    }
    if mot == "derniers jours" {
        return Some(format!("Last {n} days"));
    }
    None
}

/// (français, anglais au singulier, anglais au pluriel). Le français accorde
/// 0 au singulier, l'anglais au pluriel : « 0 jeu », « 0 games ».
const UNITES: [(&str, &str, &str); 12] = [
    ("jeu", "game", "games"),
    ("jeux", "game", "games"),
    ("partie", "session", "sessions"),
    ("parties", "session", "sessions"),
    ("favori", "favorite", "favorites"),
    ("favoris", "favorite", "favorites"),
    ("dossier", "folder", "folders"),
    ("dossiers", "folder", "folders"),
    ("fichier", "file", "files"),
    ("fichiers", "file", "files"),
    ("collection", "collection", "collections"),
    ("collections", "collection", "collections"),
];

/// Début de phrase suivi d'un nom propre ou d'un chemin.
const PREFIXES: [(&str, &str); 6] = [
    ("Jouer à ", "Play "),
    ("Dont ", "Including "),
    ("renommer ", "rename "),
    ("supprimer ", "delete "),
    ("Reprendre au ", "Resume at "),
    ("À la souris · ", "With the mouse · "),
];

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| TRADUCTIONS.iter().copied().collect())
}

/// Français, anglais. Les mots qui s'écrivent pareil n'y figurent pas.
const TRADUCTIONS: &[(&str, &str)] = &[
    // Palette : actions générales
    ("Ajouter un jeu", "Add a game"),
    (
        "Ajouter des jeux ouverts par un programme (émulateur)",
        "Add games opened by a program (emulator)",
    ),
    ("Scanner un dossier", "Scan a folder"),
    ("Rescanner les dossiers de jeux", "Rescan game folders"),
    ("Tirer un jeu au hasard", "Pick a random game"),
    ("Aller à", "Go to"),
    ("Ouvrir les statistiques", "Open statistics"),
    ("Ouvrir les paramètres", "Open settings"),
    ("Mode plein écran", "Full-screen mode"),
    (
        "Replier ou déplier la barre latérale",
        "Collapse or expand the sidebar",
    ),
    ("Raccourcis clavier", "Keyboard shortcuts"),
    ("Vérifier les jeux introuvables", "Check for missing games"),
    ("Retirer les jeux introuvables", "Remove missing games"),
    ("Récupérer les images manquantes", "Fetch missing images"),
    ("Exporter la bibliothèque", "Export the library"),
    ("Importer une bibliothèque", "Import a library"),
    ("Ouvrir le dossier des données", "Open the data folder"),
    ("Ouvrir le journal", "Open the log"),
    (
        "Copier le rapport de diagnostic",
        "Copy the diagnostic report",
    ),
    ("Rejouer le dernier message", "Replay the last message"),
    (
        "Ouvrir le dossier des sauvegardes",
        "Open the backups folder",
    ),
    ("Vider le cache d'icônes", "Clear the icon cache"),
    ("Vérifier les mises à jour", "Check for updates"),
    ("Installer la mise à jour", "Install the update"),
    (
        "Redémarrer pour terminer la mise à jour",
        "Restart to finish the update",
    ),
    (
        "Voir les nouveaux jeux trouvés au démarrage",
        "See the new games found at startup",
    ),
    ("Quitter", "Quit"),
    // Vue, tri, thème
    ("Vue", "View"),
    ("Icônes", "Icons"),
    ("Jaquettes", "Covers"),
    ("Liste", "List"),
    ("Trier par", "Sort by"),
    ("Nom", "Name"),
    ("Récents", "Recent"),
    ("Favoris", "Favorites"),
    ("Bibliothèque", "Library"),
    ("Date d'ajout", "Date added"),
    ("Temps de jeu", "Play time"),
    ("Année de sortie", "Release year"),
    ("Thème", "Theme"),
    ("OLED noir", "OLED black"),
    ("Clair", "Light"),
    ("Jamais lancés", "Never played"),
    ("À finir", "To finish"),
    ("Joués cette semaine", "Played this week"),
    ("Terminés", "Finished"),
    ("Taille de l'interface", "Interface size"),
    ("Automatique", "Automatic"),
    // Réglages en bascule
    ("Bannière « Reprendre »", "\u{201c}Resume\u{201d} banner"),
    (
        "Bannière «\u{a0}Reprendre\u{a0}»",
        "\u{201c}Resume\u{201d} banner",
    ),
    ("Fond animé", "Animated background"),
    (
        "Fermer le launcher à la fin de la partie",
        "Close the launcher when a game ends",
    ),
    (
        "Fond animé du plein écran",
        "Animated full-screen background",
    ),
    ("Sons de navigation", "Navigation sounds"),
    ("Démarrer en plein écran", "Start in full screen"),
    (
        "Plein écran quand une manette est branchée",
        "Full screen when a controller is connected",
    ),
    (
        "Vérifier les mises à jour au démarrage",
        "Check for updates at startup",
    ),
    ("activer", "turn on"),
    ("désactiver", "turn off"),
    ("Style du plein écran", "Full-screen style"),
    ("Grille", "Grid"),
    ("Boutons affichés", "Button prompts"),
    ("automatiques", "automatic"),
    ("Couleur d'accent", "Accent color"),
    ("celle du thème", "the theme's"),
    ("Vert tilleul", "Lime green"),
    ("Bleu", "Blue"),
    ("Violet", "Purple"),
    ("Rose", "Pink"),
    ("Rouge", "Red"),
    ("Taille des tuiles", "Tile size"),
    ("Obtenir une clé SteamGridDB", "Get a SteamGridDB key"),
    (
        "Saisir la clé SteamGridDB (Paramètres)",
        "Enter the SteamGridDB key (Settings)",
    ),
    // Menu plein écran : catégories et pages
    ("À jouer", "To play"),
    ("En cours", "In progress"),
    ("Terminé", "Finished"),
    ("Abandonné", "Dropped"),
    ("Aucun statut", "No status"),
    (
        "Ajouter, scanner, trier, vérifier",
        "Add, scan, sort, check",
    ),
    ("Apparence", "Appearance"),
    ("Thème et couleur d'accent", "Theme and accent color"),
    ("Plein écran et manette", "Full screen and controller"),
    (
        "Style, boutons, fond, sons, démarrage",
        "Style, buttons, background, sounds, startup",
    ),
    ("Jaquettes et bannières", "Covers and banners"),
    (
        "Clé SteamGridDB, images manquantes",
        "SteamGridDB key, missing images",
    ),
    ("Renommer ou supprimer", "Rename or delete"),
    ("Sauvegardes", "Backups"),
    ("Restaurer, exporter, importer", "Restore, export, import"),
    ("Mises à jour", "Updates"),
    ("Données", "Data"),
    (
        "Dossier des données, cache d'icônes",
        "Data folder, icon cache",
    ),
    ("Statistiques", "Statistics"),
    ("Temps de jeu et classements", "Play time and rankings"),
    ("Astuces", "Tips"),
    ("Revenir au mode bureau", "Back to desktop mode"),
    ("Quitte le plein écran", "Leaves full screen"),
    ("Quitter Omni Launcher", "Quit Omni Launcher"),
    // Options d'un jeu
    ("Jouer", "Play"),
    ("Retirer des favoris", "Remove from favorites"),
    ("Ajouter aux favoris", "Add to favorites"),
    ("Statut", "Status"),
    ("Ajouter à la sélection", "Add to selection"),
    (
        "Pour changer le statut ou les collections de plusieurs jeux",
        "To change the status or collections of several games at once",
    ),
    ("Renommer", "Rename"),
    ("Jaquette et bannière", "Cover and banner"),
    ("Aucune", "None"),
    ("Aucun", "None"),
    ("Modifier l'icône", "Change the icon"),
    ("Celle de l'exécutable", "The executable's"),
    ("Historique des parties", "Play history"),
    ("Non renseigné", "Not set"),
    ("Éditeur", "Publisher"),
    ("Arguments de lancement", "Launch arguments"),
    ("Corriger le temps de jeu", "Correct the play time"),
    ("Changer l'exécutable", "Change the executable"),
    (
        "Programme suivi pour le temps de jeu",
        "Program tracked for play time",
    ),
    ("Détection automatique", "Automatic detection"),
    (
        "Dossier suivi pour le temps de jeu",
        "Folder tracked for play time",
    ),
    (
        "Suivi automatique du temps de jeu",
        "Automatic play-time tracking",
    ),
    (
        "Revient à la détection par défaut",
        "Goes back to default detection",
    ),
    ("Dossier de travail", "Working folder"),
    ("Dossier de l'exécutable", "Executable's folder"),
    (
        "Dossier de travail de l'exécutable",
        "Executable's working folder",
    ),
    (
        "Revient au dossier du programme",
        "Goes back to the program's folder",
    ),
    (
        "Toujours jouer en administrateur",
        "Always play as administrator",
    ),
    ("Non", "No"),
    ("Oui", "Yes"),
    ("Raccourci sur le Bureau", "Desktop shortcut"),
    (
        "Un double-clic lance le jeu",
        "Double-clicking starts the game",
    ),
    ("Ouvrir l'emplacement", "Open location"),
    ("Retirer du launcher", "Remove from the launcher"),
    ("Le jeu reste installé", "The game stays installed"),
    ("Supprimer le jeu du disque", "Delete the game from disk"),
    ("Envoi à la corbeille", "Sent to the Recycle Bin"),
    ("Nouvelle collection", "New collection"),
    (
        "Ajoutez votre clé dans Paramètres, Jaquettes et bannières",
        "Add your key in Settings, Covers and banners",
    ),
    ("Jaquette", "Cover"),
    ("Bannière", "Banner"),
    ("choisir une image", "choose an image"),
    ("Aucun jeu sélectionné", "No game selected"),
    (
        "Touche F sur un jeu, puis Ajouter à la sélection",
        "Press F on a game, then Add to selection",
    ),
    // Bibliothèque et réglages
    ("Choisir un exécutable", "Choose an executable"),
    ("Ajouter avec un programme", "Add with a program"),
    (
        "Émulateur ou lanceur : le programme, puis le fichier",
        "Emulator or other launcher: the program, then the file",
    ),
    ("Aucun dossier scanné", "No scanned folder"),
    ("Dossiers de jeux", "Game folders"),
    (
        "Parmi tous les jeux, proposé avant d'être lancé",
        "Among all games, offered before it starts",
    ),
    ("Activé", "On"),
    ("Désactivé", "Off"),
    ("En mode bureau uniquement", "Desktop mode only"),
    ("Couleur du thème", "Theme color"),
    ("Couleur libre", "Custom color"),
    (
        "Code hexadécimal, par exemple ff8800",
        "Hex code, for example ff8800",
    ),
    (
        "Catégories et liste verticale",
        "Categories and vertical list",
    ),
    ("Grandes tuiles", "Large tiles"),
    (
        "Selon la manette branchée",
        "Depending on the connected controller",
    ),
    (
        "Croix, rond, carré, triangle",
        "Cross, circle, square, triangle",
    ),
    (
        "En plein écran, plus grande pour être lue de loin",
        "In full screen, larger to be read from afar",
    ),
    ("Clé d'API SteamGridDB", "SteamGridDB API key"),
    ("Aucune clé", "No key"),
    ("Obtenir une clé", "Get a key"),
    (
        "Ouvre SteamGridDB dans le navigateur",
        "Opens SteamGridDB in the browser",
    ),
    ("il faudra la souris", "you will need the mouse"),
    (
        "Prend le premier résultat de chaque jeu",
        "Takes the first result for each game",
    ),
    ("Renommer la collection", "Rename the collection"),
    ("Supprimer la collection", "Delete the collection"),
    ("Les jeux ne sont pas touchés", "The games are not affected"),
    ("Choisir un dossier", "Choose a folder"),
    ("Choisir un fichier .json", "Choose a .json file"),
    ("Ouvre une fenêtre Windows", "Opens a Windows window"),
    ("Emplacement", "Location"),
    (
        "Version et fin du journal, à joindre à un signalement",
        "Version and end of the log, to attach to a report",
    ),
    ("Version installée", "Installed version"),
    ("Vérifier maintenant", "Check now"),
    ("Vérifier au démarrage", "Check at startup"),
    ("Le launcher est à jour", "The launcher is up to date"),
    ("Recherche en cours…", "Searching…"),
    ("Installer la version", "Install version"),
    (
        "Télécharge, garde l'ancienne à côté, puis propose de redémarrer",
        "Downloads it, keeps the old one aside, then offers to restart",
    ),
    ("Ouvre la page de téléchargement", "Opens the download page"),
    // Statistiques
    ("Temps de jeu total", "Total play time"),
    ("Parties mesurées", "Sessions measured"),
    ("Jeux joués", "Games played"),
    ("Jeux jamais lancés", "Games never played"),
    ("Plus joué", "Most played"),
    ("Votre année", "Your year"),
    // Astuces
    (
        "Double-clic ou Entrée au bureau, bouton A en plein écran",
        "Double-click or Enter on the desktop, A button in full screen",
    ),
    ("Actions d'un jeu", "Game actions"),
    (
        "Clic droit au bureau, Y ou Triangle au menu XMB (F au clavier). Dans la Grille : favori",
        "Right-click on the desktop, Y or Triangle in the XMB menu (F on the keyboard). In the Grid: favorite",
    ),
    ("Recherche", "Search"),
    (
        "Ctrl+F au bureau, bouton de recherche au menu XMB. Depuis la Grille, ouvrez le menu",
        "Ctrl+F on the desktop, search button in the XMB menu. From the Grid, open the menu",
    ),
    ("Palette de commandes", "Command palette"),
    (
        "Ctrl+K ouvre toutes les actions, au bureau comme en plein écran",
        "Ctrl+K opens every action, on the desktop and in full screen",
    ),
    ("Affichage", "Display"),
    (
        "Au bureau, le menu à côté du tri passe des icônes aux jaquettes ou à la liste",
        "On the desktop, the menu next to the sort switches between icons, covers and the list",
    ),
    ("Catégories", "Categories"),
    (
        "En plein écran, les gâchettes hautes en changent, ou de filtre dans la Grille",
        "In full screen, the shoulder buttons switch them, or the filter in the Grid",
    ),
    ("Plein écran", "Full screen"),
    (
        "F11 ou le bouton Start de la manette ouvre le mode plein écran",
        "F11 or the controller's Start button opens full-screen mode",
    ),
    ("Ajouter des jeux", "Adding games"),
    (
        "Glissez-déposez des .exe ou un dossier de jeux dans la fenêtre",
        "Drag and drop .exe files or a game folder into the window",
    ),
    ("Suppression", "Deleting"),
    (
        "Le dossier du jeu, ou le seul .exe d'un jeu ajouté à la main, part à la corbeille",
        "The game's folder, or the only .exe of a game added by hand, goes to the Recycle Bin",
    ),
    ("Annuler", "Cancel"),
    // Bureau : barre, menu d'un jeu
    ("Ajouter", "Add"),
    ("Rechercher (Ctrl+F)", "Search (Ctrl+F)"),
    (
        "Ajouter un ou plusieurs .exe (Ctrl+N)",
        "Add one or more .exe files (Ctrl+N)",
    ),
    (
        "Ajoute tous les jeux d'un dossier, avec un aperçu avant import",
        "Adds every game in a folder, with a preview before importing",
    ),
    (
        "Aucun dossier scanné pour l'instant",
        "No folder scanned yet",
    ),
    (
        "Palette de commandes : toutes les actions",
        "Command palette: every action",
    ),
    ("Tri", "Sort"),
    ("Statut et notes", "Status and notes"),
    ("Informations", "Information"),
    ("Rétablir l'icône d'origine", "Restore the original icon"),
    ("Programme suivi", "Tracked program"),
    ("Dossier suivi", "Tracked folder"),
    ("Suivi automatique", "Automatic tracking"),
    ("Langue", "Language"),
    // Messages courants
    (
        "Ce jeu est déjà dans la bibliothèque.",
        "This game is already in the library.",
    ),
    ("Tous les jeux sont présents.", "All games are present."),
    ("Aucun nouveau jeu à voir.", "No new games to see."),
    ("Aucune mise à jour à installer.", "No update to install."),
    ("Recherche d'une mise à jour…", "Looking for an update…"),
    ("Voir les nouveaux jeux", "See the new games"),
    ("Redémarrer maintenant", "Restart now"),
    ("Voir les fichiers ignorés", "See the ignored files"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Remet le français à la fin du test, même s'il échoue.
    struct EnAnglais;

    impl EnAnglais {
        fn nouveau() -> Self {
            definir(Langue::Anglais);
            EnAnglais
        }
    }

    impl Drop for EnAnglais {
        fn drop(&mut self) {
            definir(Langue::Francais);
        }
    }

    #[test]
    fn en_francais_rien_ne_change() {
        assert_eq!(tr("Ajouter un jeu"), "Ajouter un jeu");
        assert_eq!(tr_chaine("Quitter".to_string()), "Quitter");
    }

    #[test]
    fn un_texte_connu_se_traduit() {
        let _anglais = EnAnglais::nouveau();
        assert_eq!(tr("Ajouter un jeu"), "Add a game");
        assert_eq!(tr_chaine("Quitter".to_string()), "Quit");
    }

    #[test]
    fn un_texte_inconnu_reste_tel_quel() {
        let _anglais = EnAnglais::nouveau();
        assert_eq!(
            tr("Un texte que personne n'a traduit"),
            "Un texte que personne n'a traduit"
        );
        assert_eq!(tr("Cité Néon"), "Cité Néon", "le nom d'un jeu reste");
    }

    #[test]
    fn chaque_cote_d_un_deux_points_se_traduit_et_les_noms_restent() {
        let _anglais = EnAnglais::nouveau();
        assert_eq!(tr("Aller à : Récents"), "Go to: Recent");
        assert_eq!(tr("Trier par : Temps de jeu"), "Sort by: Play time");
        assert_eq!(
            tr("Cité Néon : Retirer des favoris"),
            "Cité Néon: Remove from favorites"
        );
        assert_eq!(
            tr("Jaquette\u{a0}: choisir une image"),
            "Cover: choose an image"
        );
        assert_eq!(
            tr("Version installée\u{a0}: 3.1.2"),
            "Installed version: 3.1.2"
        );
    }

    #[test]
    fn les_nombres_s_accordent_en_anglais() {
        let _anglais = EnAnglais::nouveau();
        assert_eq!(tr("0 jeu"), "0 games");
        assert_eq!(tr("1 jeu"), "1 game");
        assert_eq!(tr("4 jeux"), "4 games");
        assert_eq!(tr("Dont 2 favoris"), "Including 2 favorites");
        assert_eq!(tr("14 derniers jours"), "Last 14 days");
        assert_eq!(tr("12 min"), "12 min", "une durée n'a rien à traduire");
    }

    #[test]
    fn les_prefixes_gardent_le_nom_qui_suit() {
        let _anglais = EnAnglais::nouveau();
        assert_eq!(tr("Jouer à Forêt Perdue"), "Play Forêt Perdue");
        assert_eq!(tr("Reprendre au chapitre 3"), "Resume at chapitre 3");
    }

    #[test]
    fn la_langue_est_propre_a_chaque_fil() {
        let _anglais = EnAnglais::nouveau();
        let autre = std::thread::spawn(|| tr("Quitter").into_owned())
            .join()
            .unwrap();
        assert_eq!(autre, "Quitter", "un autre fil reste en français");
    }

    #[test]
    fn la_table_n_a_pas_de_doublon_ni_de_ligne_inutile() {
        let mut vus = std::collections::HashSet::new();
        for (fr, en) in TRADUCTIONS {
            assert!(vus.insert(*fr), "traduit deux fois : {fr}");
            assert_ne!(fr, en, "même texte dans les deux langues : {fr}");
        }
    }

    /// Ce que les menus et la palette affichent aujourd'hui, comparé à la table :
    /// une ligne de menu ajoutée sans traduction fait échouer ce test.
    #[test]
    fn les_menus_et_la_palette_sont_traduits() {
        let _anglais = EnAnglais::nouveau();
        // Mots écrits pareil dans les deux langues, nombres, noms de jeux et
        // de collections des jeux d'essai.
        const IDENTIQUES: &[&str] = &[
            "Omni",
            "Nord",
            "Dracula",
            "Catppuccin",
            "Synthwave",
            "Orange",
            "Xbox",
            "PlayStation",
            "Menu XMB",
            "Notes",
            "Genre",
            "Description",
            "Collections",
            "Coop",
            "SteamGridDB",
            "A, B, X, Y",
            "Cité Néon",
            "Forêt Perdue",
            "aventure polaire",
            "Rétro",
            "Dernier Train",
            "Français",
            "English",
            "Coop, Rétro",
            "cite.exe",
            "foret.exe",
            "-fenetre",
            "<donnees>",
            "<version>",
            "Version <version>",
            "Plus joué: Cité Néon",
            "Plus joué: aventure polaire",
            "Collection: Coop",
            "Collection: Rétro",
            "Collection : Coop",
            "Collection : Rétro",
            "Collection\u{a0}: Coop",
            "Collection\u{a0}: Rétro",
            "Collection: renommer « Coop »",
            "Collection: supprimer « Coop »",
            "Collection: renommer « Rétro »",
            "Collection: supprimer « Rétro »",
        ];
        let mut non_traduits = Vec::new();
        for fichier in [
            include_str!("app/palette_reference.txt"),
            include_str!("app/xmb/pages_reference.txt"),
        ] {
            for ligne in fichier.lines().filter(|l| l.starts_with("  ")) {
                let champs: Vec<&str> = ligne.trim().split(" | ").collect();
                // Palette : le libellé seul. Menu : titre et détail, pas le glyphe ni l'effet.
                let textes = if champs.len() >= 4 {
                    &champs[1..3]
                } else {
                    &champs[..1]
                };
                if champs[0].starts_with("jeu ") {
                    continue;
                }
                for texte in textes {
                    let texte = texte.trim();
                    let sans_nombre = texte
                        .chars()
                        .all(|c| c.is_ascii_digit() || " hmin/%px".contains(c));
                    if texte.is_empty() || sans_nombre || IDENTIQUES.contains(&texte) {
                        continue;
                    }
                    if tr(texte) == texte {
                        non_traduits.push(texte.to_string());
                    }
                }
            }
        }
        non_traduits.sort();
        non_traduits.dedup();
        assert!(
            non_traduits.is_empty(),
            "sans traduction : {non_traduits:#?}"
        );
    }
}
