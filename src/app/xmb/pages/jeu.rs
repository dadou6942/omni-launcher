//! Pages d'un jeu : options, statut, tags et images.

use super::*;

/// Images déjà choisies pour un jeu.
fn images_presentes(jeu: &Jeu) -> &'static str {
    match (&jeu.jaquette, &jeu.banniere) {
        (Some(_), Some(_)) => "Les deux sont définies",
        (Some(_), None) => "Jaquette définie",
        (None, Some(_)) => "Bannière définie",
        (None, None) => "Aucune",
    }
}

/// Ce que le temps de jeu surveille, pour la valeur des lignes de suivi.
fn suivi_affiche(jeu: &Jeu) -> String {
    match &jeu.suivi {
        Some(chemin) => chemin.display().to_string(),
        None => "Détection automatique".to_string(),
    }
}

/// Ligne qui saisit une information du jeu, sa valeur actuelle en détail.
fn saisir_info(jeu: &Jeu, champ: ChampInfo) -> Element {
    let valeur = match champ {
        ChampInfo::Annee => jeu.annee.map(|a| a.to_string()).unwrap_or_default(),
        ChampInfo::Genre => jeu.genre.clone(),
        ChampInfo::Editeur => jeu.editeur.clone(),
        ChampInfo::Description => jeu.description.clone(),
    };
    let detail = if valeur.is_empty() {
        "Non renseigné".to_string()
    } else {
        valeur.clone()
    };
    saisir(
        "ℹ",
        champ.libelle(),
        detail,
        valeur,
        Saisie::Info(jeu.id, champ),
    )
}

fn travail_affiche(jeu: &Jeu) -> String {
    match &jeu.dossier_travail {
        Some(chemin) => chemin.display().to_string(),
        None => "Dossier de l'exécutable".to_string(),
    }
}

impl App {
    pub(super) fn elements_options_jeu(&self, id: u64) -> Vec<Element> {
        let Some(j) = self.bib.jeu(id) else {
            return vec![info("Jeu introuvable", "")];
        };
        let fichier = j.exe.file_name().unwrap_or_default().to_string_lossy();
        let ou = |valeur: &str, vide: &str| match valeur {
            "" => vide.to_string(),
            v => v.to_string(),
        };
        let mut e = vec![
            action("▶", "Jouer", "", Action::Lancer(id)),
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
                ou(&apercu_notes(&j.notes), "Aucune"),
                j.notes.clone(),
                Saisie::Notes(id),
            ),
            page(
                "🏷",
                "Collections",
                &ou(&j.tags.join(", "), "Aucun"),
                Page::TagsJeu(id),
            ),
            saisir(
                "✏",
                "Renommer",
                j.nom.clone(),
                j.nom.clone(),
                Saisie::Renommer(id),
            ),
            page(
                "🖼",
                "Jaquette et bannière",
                images_presentes(j),
                Page::ImagesJeu(id),
            ),
            page(
                "🖼",
                "Modifier l'icône",
                if j.icone_perso.is_some() {
                    "Image choisie"
                } else {
                    "Celle de l'exécutable"
                },
                Page::Fichiers(But::Icone(id), None),
            ),
        ];
        let apres_collections = e
            .iter()
            .position(|x| matches!(x.effet, Effet::Ouvrir(Page::TagsJeu(_))))
            .map_or(e.len(), |i| i + 1);
        e.splice(
            apres_collections..apres_collections,
            self.elements_selection_du_jeu(id),
        );
        if j.icone_perso.is_some() {
            e.push(action(
                "↺",
                "Rétablir l'icône d'origine",
                "",
                Action::RetablirIcone(id),
            ));
        }
        if !j.sessions.is_empty() {
            let parties = crate::texte::compte(j.sessions.len(), "partie", "parties");
            e.push(page(
                "🕒",
                "Historique des parties",
                &parties,
                Page::Historique(id),
            ));
        }
        e.extend([
            saisir_info(j, ChampInfo::Annee),
            saisir_info(j, ChampInfo::Genre),
            saisir_info(j, ChampInfo::Editeur),
            saisir_info(j, ChampInfo::Description),
            saisir(
                "⚙",
                "Arguments de lancement",
                ou(&j.arguments, "Aucun"),
                j.arguments.clone(),
                Saisie::Arguments(id),
            ),
            saisir(
                "🕒",
                "Corriger le temps de jeu",
                stats::duree(j.temps_jeu),
                actions::temps_a_corriger(j),
                Saisie::TempsDeJeu(id),
            ),
            page(
                "🗁",
                "Changer l'exécutable",
                &fichier,
                Page::Fichiers(But::Localiser(id), None),
            ),
            page(
                "⏱",
                "Programme suivi pour le temps de jeu",
                &suivi_affiche(j),
                Page::Fichiers(But::SuiviProgramme(id), None),
            ),
            page(
                "⏱",
                "Dossier suivi pour le temps de jeu",
                &suivi_affiche(j),
                Page::Fichiers(But::SuiviDossier(id), None),
            ),
            action(
                "↺",
                "Suivi automatique du temps de jeu",
                "Revient à la détection par défaut",
                Action::OublierSuivi(id),
            ),
            page(
                "📂",
                "Dossier de travail",
                &travail_affiche(j),
                Page::Fichiers(But::DossierTravail(id), None),
            ),
            action(
                "↺",
                "Dossier de travail de l'exécutable",
                "Revient au dossier du programme",
                Action::OublierDossierTravail(id),
            ),
            action(
                "🛡",
                "Toujours jouer en administrateur",
                if j.administrateur { "Oui" } else { "Non" },
                Action::BasculerAdministrateur(id),
            ),
            action(
                "🔗",
                "Raccourci sur le Bureau",
                "Un double-clic lance le jeu",
                Action::CreerRaccourci(id),
            ),
            action(
                "🗁",
                "Ouvrir l'emplacement",
                format!("À la souris · {}", j.exe.display()),
                Action::OuvrirEmplacement(id),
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

    /// Parties d'un jeu, la plus récente d'abord, après son temps récent.
    pub(super) fn elements_historique(&self, id: u64) -> Vec<Element> {
        let Some(j) = self.bib.jeu(id) else {
            return vec![info("Jeu introuvable", "")];
        };
        let maintenant = maintenant();
        let recents = historique::temps_recents(j).map(|t| info("Temps de jeu récent", t));
        let parties = stats::parties_recentes(j, historique::PARTIES_DANS_LE_MENU)
            .into_iter()
            .map(|s| {
                info(
                    stats::date_partie(s.debut, maintenant),
                    stats::duree(s.duree),
                )
            });
        let mut e: Vec<Element> = recents.into_iter().chain(parties).collect();
        let plus_anciennes = j
            .sessions
            .len()
            .saturating_sub(historique::PARTIES_DANS_LE_MENU);
        if plus_anciennes > 0 {
            let reste = crate::texte::compte(
                plus_anciennes,
                "partie plus ancienne",
                "parties plus anciennes",
            );
            e.push(info(reste, "Toutes dans la fiche du jeu, au bureau"));
        }
        if e.is_empty() {
            e.push(info("Aucune partie mesurée", ""));
        }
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
            "Nouvelle collection",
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
                let telecharger = interne(
                    "⬇",
                    r.libelle(),
                    "Télécharger les images",
                    Interne::Telecharger(r.id),
                );
                match edition.vignette(r.id) {
                    Some(_) => Element {
                        visuel: Visuel::Vignette(r.id),
                        ..telecharger
                    },
                    None => telecharger,
                }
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
