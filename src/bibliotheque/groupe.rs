//! Plusieurs jeux à la fois : une plage prise dans une liste, puis un statut
//! ou une collection donnés d'un coup.

use super::*;

/// Jeux de `liste` entre `ancre` et `cible`, bornes comprises, dans l'ordre de
/// la liste. Sans ancre dans la liste, la cible seule.
pub fn plage(liste: &[u64], ancre: Option<u64>, cible: u64) -> Vec<u64> {
    let position = |id: u64| liste.iter().position(|&x| x == id);
    let Some(fin) = position(cible) else {
        return Vec::new();
    };
    let debut = ancre.and_then(position).unwrap_or(fin);
    liste[debut.min(fin)..=debut.max(fin)].to_vec()
}

impl Bibliotheque {
    pub fn definir_statut_groupe(&mut self, ids: &[u64], statut: Statut) {
        for &id in ids {
            self.definir_statut(id, statut);
        }
    }

    /// Combien de ces jeux sont rangés dans la collection.
    pub fn compte_tag(&self, ids: &[u64], tag: &str) -> usize {
        ids.iter()
            .filter_map(|&id| self.jeu(id))
            .filter(|j| j.a_tag(tag))
            .count()
    }

    /// Range tous ces jeux dans la collection.
    pub fn ajouter_tag_groupe(&mut self, ids: &[u64], tag: &str) {
        for &id in ids {
            if let Some(j) = self.config.jeu_mut(id) {
                j.ajouter_tag(tag);
            }
        }
    }

    /// Les range tous dans la collection, ou les en retire tous s'ils y
    /// étaient déjà tous.
    pub fn basculer_tag_groupe(&mut self, ids: &[u64], tag: &str) {
        let existants = ids.iter().filter(|&&id| self.jeu(id).is_some()).count();
        if existants == 0 || self.compte_tag(ids, tag) < existants {
            self.ajouter_tag_groupe(ids, tag);
            return;
        }
        for &id in ids {
            if let Some(j) = self.config.jeu_mut(id) {
                j.retirer_tag(tag);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::bib_test;
    use super::*;

    const JEUX: [(&str, Statut, bool, Option<u64>); 3] = [
        ("A", Statut::Aucun, false, None),
        ("B", Statut::EnCours, false, None),
        ("C", Statut::Aucun, false, None),
    ];

    #[test]
    fn une_plage_va_d_un_jeu_a_l_autre_dans_l_ordre_de_la_liste() {
        let liste = [7, 3, 9, 1, 4];
        assert_eq!(plage(&liste, Some(3), 1), [3, 9, 1]);
        assert_eq!(plage(&liste, Some(1), 3), [3, 9, 1], "vers le haut aussi");
        assert_eq!(plage(&liste, Some(9), 9), [9]);
        assert_eq!(plage(&liste, None, 4), [4], "sans ancre, la cible seule");
        assert_eq!(plage(&liste, Some(42), 4), [4], "ancre hors de la liste");
        assert!(
            plage(&liste, Some(3), 42).is_empty(),
            "cible hors de la liste"
        );
    }

    #[test]
    fn un_statut_se_donne_a_plusieurs_jeux() {
        let mut b = bib_test("groupe_statut", &JEUX);
        b.definir_statut_groupe(&[1, 3, 99], Statut::Termine);
        let statuts: Vec<Statut> = b.config.jeux.iter().map(|j| j.statut).collect();
        assert_eq!(statuts, [Statut::Termine, Statut::EnCours, Statut::Termine]);
    }

    #[test]
    fn une_collection_se_donne_a_tous_ou_se_retire_de_tous() {
        let mut b = bib_test("groupe_tags", &JEUX);
        let groupe = [1, 2, 3];
        b.basculer_tag_groupe(&[2], "Coop");
        assert_eq!(
            b.compte_tag(&groupe, "coop"),
            1,
            "sans tenir compte de la casse"
        );
        // Un seul l'avait : tous y sont rangés.
        b.basculer_tag_groupe(&groupe, "Coop");
        assert_eq!(b.compte_tag(&groupe, "Coop"), 3);
        assert_eq!(b.jeu(2).unwrap().tags, ["Coop"], "pas de doublon");
        // Tous l'avaient : tous en sortent, les autres collections restent.
        b.ajouter_tag_groupe(&[1], "Rétro");
        b.basculer_tag_groupe(&groupe, "Coop");
        assert_eq!(b.compte_tag(&groupe, "Coop"), 0);
        assert_eq!(b.jeu(1).unwrap().tags, ["Rétro"]);
    }

    #[test]
    fn un_groupe_sans_jeu_ne_change_rien() {
        let mut b = bib_test("groupe_vide", &JEUX);
        b.basculer_tag_groupe(&[], "Coop");
        b.basculer_tag_groupe(&[99], "Coop");
        assert!(b.config.tags().is_empty());
    }
}
