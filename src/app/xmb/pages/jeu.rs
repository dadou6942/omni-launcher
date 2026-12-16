//! Pages d'un jeu : options, statut, tags et images.

use super::*;

impl App {
    pub(super) fn elements_options_jeu(&self, id: u64) -> Vec<Element> {
        let Some(j) = self.bib.jeu(id) else {
            return vec![info("Jeu introuvable", "")];
        };
        let fichier = j.exe.file_name().unwrap_or_default().to_string_lossy();
        let mut e = vec![
            action("▶", "Lancer", "", Action::Lancer(id)),
            action(
                "⭐",
                if j.favori {
                    "Retirer des favoris"
                } else {
                    "Ajouter aux favoris"
                },
                "",
                Action::BasculerFavori(id),
            ),
            page("•", "Statut", j.statut.libelle(), Page::StatutJeu(id)),
            saisir(
                "📝",
                "Notes",
                apercu_notes(&j.notes),
                j.notes.clone(),
                Saisie::Notes(id),
            ),
            page("🏷", "Tags", &j.tags.join(", "), Page::TagsJeu(id)),
            saisir("✏", "Renommer", "", j.nom.clone(), Saisie::Renommer(id)),
            page("🖼", "Jaquette et bannière", "", Page::ImagesJeu(id)),
            page(
                "🖼",
                "Modifier l'icône",
                "",
                Page::Fichiers(But::Icone(id), None),
            ),
        ];
        if j.icone_perso.is_some() {
            e.push(action(
                "↺",
                "Rétablir l'icône d'origine",
                "",
                Action::RetablirIcone(id),
            ));
        }
        e.extend([
            saisir(
                "⚙",
                "Arguments de lancement",
                j.arguments.clone(),
                j.arguments.clone(),
                Saisie::Arguments(id),
            ),
            page(
                "🗁",
                "Changer l'exécutable",
                &fichier,
                Page::Fichiers(But::Localiser(id), None),
            ),
            action(
                "🗁",
                "Ouvrir l'emplacement",
                j.exe.display().to_string(),
                Action::OuvrirEmplacement(id),
            ),
            page(
                "☰",
                "Trier la bibliothèque",
                barre::libelle_tri(self.bib.config.tri),
                Page::Tri,
            ),
            action(
                "➖",
                "Retirer du launcher",
                "Le jeu reste installé",
                Action::DemanderRetrait(id),
            ),
            action(
                "🗑",
                "Supprimer le jeu du disque",
                "Envoi à la corbeille",
                Action::DemanderSuppression(id),
            ),
        ]);
        e
    }

    pub(super) fn elements_statut(&self, id: u64) -> Vec<Element> {
        let actuel = self.bib.jeu(id).map(|j| j.statut);
        Statut::TOUS
            .into_iter()
            .map(|s| {
                interne(
                    coche(actuel == Some(s)),
                    s.libelle(),
                    "",
                    Interne::Statut(id, s),
                )
            })
            .collect()
    }

    pub(super) fn elements_tags_jeu(&self, id: u64) -> Vec<Element> {
        let Some(j) = self.bib.jeu(id) else {
            return Vec::new();
        };
        let mut e = vec![saisir(
            "+",
            "Nouveau tag",
            "",
            String::new(),
            Saisie::NouveauTag(id),
        )];
        e.extend(self.bib.config.tags().into_iter().map(|(t, n)| {
            let g = coche(j.a_tag(&t));
            interne(
                g,
                t.clone(),
                crate::texte::nb_jeux(n),
                Interne::BasculerTag(id, t),
            )
        }));
        e
    }

    pub(super) fn elements_images_jeu(&self, id: u64) -> Vec<Element> {
        let Some(j) = self.bib.jeu(id) else {
            return Vec::new();
        };
        let cle = !self.cle_sgdb.trim().is_empty();
        let mut e = Vec::new();
        if cle {
            e.push(saisir(
                "🔍",
                "Chercher sur SteamGridDB",
                "",
                j.nom.clone(),
                Saisie::RechercheImages(id),
            ));
        } else {
            e.push(info(
                "SteamGridDB",
                "Ajoutez votre clé dans Paramètres, Jaquettes et bannières",
            ));
        }
        if let Some(edition) = &self.edition_visuels {
            if edition.occupe() {
                e.push(info("Recherche en cours…", ""));
            }
            if let Some(m) = edition.message() {
                e.push(info(m.to_string(), ""));
            }
            e.extend(edition.resultats().iter().map(|r| {
                interne(
                    "⬇",
                    r.nom.clone(),
                    "Télécharger les images",
                    Interne::Telecharger(r.id),
                )
            }));
        }
        for (genre, libelle, actuel) in [
            (Genre::Jaquette, "Jaquette", &j.jaquette),
            (Genre::Banniere, "Bannière", &j.banniere),
        ] {
            e.push(page(
                "🖼",
                &format!("{libelle}\u{a0}: choisir une image"),
                if actuel.is_some() {
                    "Définie"
                } else {
                    "Aucune"
                },
                Page::Fichiers(But::Image(id, genre), None),
            ));
            if actuel.is_some() {
                e.push(interne(
                    "🗑",
                    format!("{libelle}\u{a0}: retirer"),
                    "",
                    Interne::RetirerImage(id, genre),
                ));
            }
        }
        e
    }
}
