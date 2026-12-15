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
        "Clic droit au bureau, bouton d'options en plein écran",
    ),
    (
        "Recherche",
        "Ctrl+F au bureau, bouton de recherche avec le clavier virtuel en plein écran",
    ),
    (
        "Palette de commandes",
        "Ctrl+K ouvre toutes les actions, au bureau comme en plein écran",
    ),
    (
        "Affichage",
        "Le menu à côté du tri passe des icônes aux jaquettes ou à la liste",
    ),
    (
        "Catégories",
        "En plein écran, gâchettes hautes ou gauche et droite pour en changer",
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
        "Le dossier du jeu part à la corbeille\u{a0}: c'est récupérable",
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
    }
}
