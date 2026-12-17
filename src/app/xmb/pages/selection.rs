//! Pages de la sélection : plusieurs jeux mis de côté depuis leurs options,
//! à qui donner un statut ou une collection d'un coup.

use super::*;

/// Noms montrés sous « 3 jeux sélectionnés » : les premiers seulement.
const NOMS_MONTRES: usize = 3;

impl App {
    /// Une page de la sélection quand elle est vide : comment la remplir.
    fn aucun_jeu_selectionne(&self) -> Vec<Element> {
        vec![info(
            "Aucun jeu sélectionné",
            self.sur_un_jeu("Ajouter à la sélection"),
        )]
    }

    /// Lignes des options d'un jeu : le mettre dans la sélection ou l'en
    /// sortir, puis ouvrir la sélection quand elle n'est pas vide.
    pub(super) fn elements_selection_du_jeu(&self, id: u64) -> Vec<Element> {
        let groupe = self.groupe();
        let dedans = groupe.contains(&id);
        let ligne = if dedans {
            action(
                coche(true),
                "Retirer de la sélection",
                "",
                Action::BasculerSelection(id),
            )
        } else {
            action(
                coche(false),
                "Ajouter à la sélection",
                "Pour changer le statut ou les collections de plusieurs jeux",
                Action::BasculerSelection(id),
            )
        };
        let mut e = vec![ligne];
        if !groupe.is_empty() {
            let n = crate::texte::nb_jeux(groupe.len());
            e.push(page("☰", "Sélection", &n, Page::Selection));
        }
        e
    }

    pub(super) fn elements_selection(&self) -> Vec<Element> {
        let groupe = self.groupe();
        if groupe.is_empty() {
            return self.aucun_jeu_selectionne();
        }
        let jeux: Vec<&Jeu> = groupe.iter().filter_map(|&id| self.bib.jeu(id)).collect();
        let mut noms: Vec<&str> = jeux
            .iter()
            .take(NOMS_MONTRES)
            .map(|j| j.nom.as_str())
            .collect();
        if jeux.len() > NOMS_MONTRES {
            noms.push("…");
        }
        let statut = match jeux.first().map(|j| j.statut) {
            Some(s) if jeux.iter().all(|j| j.statut == s) => s.libelle(),
            _ => "Différents",
        };
        vec![
            info(
                crate::texte::compte(jeux.len(), "jeu sélectionné", "jeux sélectionnés"),
                noms.join(", "),
            ),
            page("•", "Statut", statut, Page::StatutSelection),
            page("🏷", "Collections", "", Page::TagsSelection),
            action("×", "Tout désélectionner", "", Action::ViderSelection),
        ]
    }

    pub(super) fn elements_statut_selection(&self) -> Vec<Element> {
        let groupe = self.groupe();
        if groupe.is_empty() {
            return self.aucun_jeu_selectionne();
        }
        let tous = |s: Statut| {
            groupe
                .iter()
                .all(|&id| self.bib.jeu(id).is_some_and(|j| j.statut == s))
        };
        Statut::TOUS
            .into_iter()
            .map(|s| action(coche(tous(s)), s.libelle(), "", Action::StatutSelection(s)))
            .collect()
    }

    pub(super) fn elements_tags_selection(&self) -> Vec<Element> {
        let (n, tags) = self.tags_du_groupe();
        if n == 0 {
            return self.aucun_jeu_selectionne();
        }
        let mut e = vec![saisir(
            "+",
            "Nouvelle collection",
            "",
            String::new(),
            Saisie::NouveauTagSelection,
        )];
        e.extend(tags.into_iter().map(|(t, k)| {
            interne(
                coche(k == n),
                t.clone(),
                format!("{k} sur {n}"),
                Interne::BasculerTagSelection(t),
            )
        }));
        e
    }
}
