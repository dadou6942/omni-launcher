//! Astuces affichées au bureau (carte des paramètres) et en plein écran (page
//! « Astuces ») : une seule liste, pour que les deux modes disent la même chose.

/// Titre court et détail de chaque astuce, valables dans les deux modes : le
/// détail nomme la commande de chacun quand elle diffère.
pub const ASTUCES: [(&str, &str); 9] = [
    (
        "Lancer un jeu",
        "Double-clic ou Entrée au bureau, bouton A en plein écran",
    ),
    (
        "Options d'un jeu",
        "Clic droit au bureau, bouton d'options au menu XMB. Dans la Grille, il met en favori",
    ),
    (
        "Recherche",
        "Ctrl+F au bureau, bouton de recherche au menu XMB. Depuis la Grille, ouvrez le menu",
    ),
    (
        "Palette de commandes",
        "Ctrl+K ouvre toutes les actions, au bureau comme en plein écran",
    ),
    (
        "Affichage",
        "Au bureau, le menu à côté du tri passe des icônes aux jaquettes ou à la liste",
    ),
    (
        "Catégories",
        "En plein écran, les gâchettes hautes en changent, ou de filtre dans la Grille",
    ),
    (
        "Plein écran",
        "F11 ou le bouton Start de la manette ouvre le mode plein écran",
    ),
    (
        "Ajouter des jeux",
        "Glissez-déposez des .exe ou un dossier de jeux dans la fenêtre",
    ),
    (
        "Suppression",
        "Le dossier du jeu, ou le seul .exe d'un jeu ajouté à la main, part à la corbeille",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_est_complete_et_mentionne_la_palette() {
        assert!(ASTUCES.iter().all(|(t, d)| !t.is_empty() && !d.is_empty()));
        let mut titres: Vec<&str> = ASTUCES.iter().map(|(t, _)| *t).collect();
        titres.sort_unstable();
        titres.dedup();
        assert_eq!(titres.len(), ASTUCES.len(), "titres distincts");
        assert!(ASTUCES.iter().any(|(_, d)| d.contains("Ctrl+K")));
        // Le menu XMB montre le détail sur une seule ligne.
        for (titre, detail) in ASTUCES {
            assert!(detail.chars().count() <= 90, "{titre} : trop long");
        }
    }
}
