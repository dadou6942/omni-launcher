//! Sauts dans une longue liste à la manette : de lettre en lettre quand elle
//! est triée par nom, sinon de page en page.

use crate::texte::sans_accents;

/// Ce qui sépare deux groupes d'une liste triée par nom : la première lettre,
/// sans accent. Chiffres et symboles forment un seul groupe.
fn initiale(nom: &str) -> char {
    sans_accents(nom)
        .trim_start()
        .chars()
        .next()
        .filter(|c| c.is_alphabetic())
        .unwrap_or('#')
}

/// Premier élément de la lettre suivante, ou le dernier de la liste.
/// En arrière : début de la lettre en cours, puis de la précédente.
pub(super) fn par_lettre(noms: &[&str], position: usize, avant: bool) -> usize {
    let Some(nom) = noms.get(position) else {
        return 0;
    };
    let debut_du_groupe = |i: usize| {
        let lettre = initiale(noms[i]);
        noms[..i]
            .iter()
            .rposition(|n| initiale(n) != lettre)
            .map_or(0, |precedent| precedent + 1)
    };
    if avant {
        let lettre = initiale(nom);
        return (position..noms.len())
            .find(|&i| initiale(noms[i]) != lettre)
            .unwrap_or(noms.len() - 1);
    }
    match debut_du_groupe(position) {
        debut if debut < position => debut,
        0 => 0,
        debut => debut_du_groupe(debut - 1),
    }
}

/// `pas` éléments plus loin ou plus tôt, sans sortir de la liste.
pub(super) fn par_page(position: usize, n: usize, pas: usize, avant: bool) -> usize {
    if avant {
        (position + pas).min(n.saturating_sub(1))
    } else {
        position.saturating_sub(pas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOMS: [&str; 7] = ["1984", "2048", "Amnesia", "Écho", "Edna", "Hades", "Hollow"];

    #[test]
    fn avancer_va_au_debut_de_la_lettre_suivante() {
        let suites: Vec<usize> = [0, 2, 3, 5, 6]
            .iter()
            .map(|&i| par_lettre(&NOMS, i, true))
            .collect();
        assert_eq!(suites, [2, 3, 5, 6, 6], "puis s'arrête au dernier jeu");
    }

    #[test]
    fn reculer_va_au_debut_de_la_lettre_puis_a_la_precedente() {
        let suites: Vec<usize> = [6, 5, 4, 3, 2, 1, 0]
            .iter()
            .map(|&i| par_lettre(&NOMS, i, false))
            .collect();
        assert_eq!(suites, [5, 3, 3, 2, 0, 0, 0]);
    }

    #[test]
    fn une_page_reste_dans_la_liste() {
        assert_eq!(par_page(0, 25, 10, true), 10);
        assert_eq!(par_page(20, 25, 10, true), 24);
        assert_eq!(par_page(4, 25, 10, false), 0);
        assert_eq!(par_page(0, 0, 10, true), 0);
        assert_eq!(par_lettre(&[], 0, true), 0);
    }
}
