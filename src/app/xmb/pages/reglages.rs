//! Pages des paramètres : bibliothèque, apparence, plein écran, images, tags, sauvegardes, mises à jour, statistiques.

use super::*;

impl App {
    /// Dossiers parcourus par « Rescanner » ; valider en oublie un.
    pub(super) fn elements_dossiers_de_jeux(&self) -> Vec<Element> {
        let dossiers = self.bib.dossiers_de_jeux();
        if dossiers.is_empty() {
            return vec![info("Aucun dossier scanné", "")];
        }
        dossiers
            .into_iter()
            .map(|d| {
                action(
                    "➖",
                    format!("Oublier {}", d.display()),
                    "Il ne sera plus rescanné, ses jeux restent dans la bibliothèque",
                    Action::OublierDossier(d),
                )
            })
            .collect()
    }

    pub(super) fn elements_bibliotheque(&self) -> Vec<Element> {
        let c = &self.bib.config;
        let dossiers = self.bib.dossiers_de_jeux();
        let noms: Vec<String> = dossiers.iter().map(|d| d.display().to_string()).collect();
        let liste = match noms.is_empty() {
            true => "Aucun dossier scanné".to_string(),
            false => noms.join(", "),
        };
        let favoris = c.jeux.iter().filter(|j| j.favori).count();
        let mut e = vec![info(
            crate::texte::nb_jeux(c.jeux.len()),
            format!(
                "Dont {}",
                crate::texte::compte(favoris, "favori", "favoris")
            ),
        )];
        e.extend(self.retraits_annulables().map(|noms| {
            action(
                "↺",
                "Annuler le dernier retrait",
                noms,
                Action::AnnulerRetrait,
            )
        }));
        if self.nouveaux_a_voir() > 0 {
            e.push(action(
                "🆕",
                "Voir les nouveaux jeux trouvés au démarrage",
                crate::texte::nb_jeux(self.nouveaux_a_voir()),
                Action::VoirNouveaux,
            ));
        }
        if !self.scan_ignores.is_empty() {
            e.push(action(
                "🔍",
                "Voir les fichiers ignorés du dernier scan",
                crate::texte::compte(self.scan_ignores.len(), "fichier", "fichiers"),
                Action::VoirIgnores,
            ));
        }
        e.extend([
            page(
                "+",
                "Ajouter un jeu",
                "Choisir un exécutable",
                Page::Fichiers(But::Ajouter, None),
            ),
            page(
                "+",
                "Ajouter avec un programme",
                "Émulateur ou lanceur : le programme, puis le fichier",
                Page::Fichiers(But::Programme, None),
            ),
            page(
                "🗁",
                "Scanner un dossier",
                "",
                Page::Fichiers(But::Scanner, None),
            ),
            action(
                "🔄",
                "Rescanner les dossiers de jeux",
                liste,
                Action::Rescanner,
            ),
            page(
                "🗁",
                "Dossiers de jeux",
                &crate::texte::compte(dossiers.len(), "dossier", "dossiers"),
                Page::DossiersDeJeux,
            ),
            action(
                "🎲",
                "Tirer un jeu au hasard",
                "Parmi tous les jeux, proposé avant d'être lancé",
                Action::JeuAuHasard,
            ),
            page("☰", "Trier par", barre::libelle_tri(c.tri), Page::Tri),
            page(
                "☰",
                "Taille des tuiles",
                format!("{:.0} px", c.taille_tuile).as_str(),
                Page::TaillesTuile,
            ),
            interne(
                coche(c.afficher_recents),
                "Bannière «\u{a0}Reprendre\u{a0}»",
                etat(c.afficher_recents),
                Interne::Reglage(Reglage::Recents),
            ),
            interne(
                coche(c.fermer_apres_lancement),
                "Fermer le launcher à la fin de la partie",
                "En mode bureau uniquement",
                Interne::Reglage(Reglage::FermerFin),
            ),
            action(
                "✔",
                "Vérifier les jeux introuvables",
                "",
                Action::VerifierIntrouvables,
            ),
            action(
                "🗑",
                "Retirer les jeux introuvables",
                "",
                Action::RetirerIntrouvables,
            ),
        ]);
        e
    }

    pub(super) fn elements_accents(&self) -> Vec<Element> {
        let actuel = self.bib.config.accent_perso;
        let mut e = vec![interne(
            coche(actuel.is_none()),
            "Couleur du thème",
            "",
            Interne::Accent(None),
        )];
        e.extend(
            theme::ACCENTS.into_iter().map(|(nom, c)| {
                interne(coche(actuel == Some(c)), nom, "", Interne::Accent(Some(c)))
            }),
        );
        e.push(saisir(
            "✏",
            "Couleur libre",
            "Code hexadécimal, par exemple ff8800",
            String::new(),
            Saisie::Accent,
        ));
        e
    }

    pub(super) fn elements_plein_ecran(&self) -> Vec<Element> {
        let c = &self.bib.config;
        let style = match c.style_plein_ecran {
            StylePleinEcran::Xmb => "Menu XMB",
            StylePleinEcran::Grille => "Grille",
        };
        let glyphes = match c.glyphes {
            Glyphes::Auto => "Automatique",
            Glyphes::Xbox => "Xbox",
            Glyphes::PlayStation => "PlayStation",
        };
        let mut reglages = vec![
            page("☰", "Style du plein écran", style, Page::StyleEcran),
            page("🎮", "Boutons affichés", glyphes, Page::ChoixGlyphes),
        ];
        for (r, titre, actif) in [
            (Reglage::FondAnime, "Fond animé", c.fond_anime),
            (Reglage::Sons, "Sons de navigation", c.sons),
            (
                Reglage::DemarrerPleinEcran,
                "Démarrer en plein écran",
                c.demarrer_plein_ecran,
            ),
            (
                Reglage::BasculeManette,
                "Plein écran quand une manette est branchée",
                c.bascule_manette,
            ),
        ] {
            reglages.push(interne(
                coche(actif),
                titre,
                etat(actif),
                Interne::Reglage(r),
            ));
        }
        reglages
    }

    pub(super) fn elements_images(&self) -> Vec<Element> {
        let cle = self.cle_sgdb.trim();
        let etat_cle = if cle.is_empty() {
            "Aucune clé"
        } else {
            "Clé enregistrée"
        };
        vec![
            saisir(
                "✏",
                "Clé d'API SteamGridDB",
                etat_cle,
                self.cle_sgdb.clone(),
                Saisie::CleApi,
            ),
            action(
                "🗁",
                "Obtenir une clé",
                "Ouvre SteamGridDB dans le navigateur\u{a0}: il faudra la souris",
                Action::OuvrirPageCle,
            ),
            if self.lot_en_cours() {
                action(
                    "×",
                    "Annuler la récupération des images",
                    "Les images déjà trouvées sont gardées",
                    Action::AnnulerRecuperation,
                )
            } else {
                action(
                    "⬇",
                    "Récupérer les images manquantes",
                    "Prend le premier résultat de chaque jeu",
                    Action::RecupererImages,
                )
            },
        ]
    }

    pub(super) fn elements_tags(&self) -> Vec<Element> {
        let tags = self.bib.config.tags();
        if tags.is_empty() {
            return vec![info("Aucune collection", self.sur_un_jeu("Collections"))];
        }
        tags.into_iter()
            .map(|(t, n)| {
                el(
                    "🏷",
                    t.clone(),
                    crate::texte::nb_jeux(n),
                    Effet::Ouvrir(Page::OptionsTag(t)),
                )
            })
            .collect()
    }

    pub(super) fn elements_sauvegardes(&self) -> Vec<Element> {
        let mut e = vec![
            page(
                "⬆",
                "Exporter la bibliothèque",
                "Choisir un dossier",
                Page::Fichiers(But::Exporter, None),
            ),
            page(
                "⬇",
                "Importer une bibliothèque",
                "Choisir un fichier .json",
                Page::Fichiers(But::Importer, None),
            ),
            action(
                "🗁",
                "Ouvrir le dossier des sauvegardes",
                FENETRE_WINDOWS,
                Action::OuvrirSauvegardes,
            ),
        ];
        e.extend(self.sauvegardes.iter().enumerate().map(|(i, s)| {
            let detail = match s.nb_jeux {
                Some(n) => crate::texte::nb_jeux(n),
                None => "Fichier illisible".to_string(),
            };
            interne(
                "↺",
                format!("Restaurer\u{a0}: {}", sauvegarde::libelle_date(s.date)),
                detail,
                Interne::Restaurer(i),
            )
        }));
        e
    }

    pub(super) fn elements_maj(&self) -> Vec<Element> {
        use super::super::mises_a_jour::EtatMaj;
        let actif = self.bib.config.verifier_maj;
        let mut e = vec![info(
            format!("Version installée\u{a0}: {}", maj::VERSION_ACTUELLE),
            "",
        )];
        match &self.maj {
            EtatMaj::Inconnu => {}
            EtatMaj::Recherche { .. } => e.push(info("Recherche en cours…", "")),
            EtatMaj::AJour => e.push(info("Le launcher est à jour", "")),
            EtatMaj::Erreur(m) => e.push(info(m.clone(), "")),
            EtatMaj::Disponible(p) => {
                if p.executable.is_some() {
                    e.push(action(
                        "⬇",
                        format!("Installer la version {}", p.version),
                        "Télécharge, garde l'ancienne à côté, puis propose de redémarrer",
                        Action::InstallerMaj,
                    ));
                }
                e.push(interne(
                    "⬆",
                    format!("Version {} disponible", p.version),
                    "Ouvre la page de téléchargement\u{a0}: il faudra la souris",
                    Interne::OuvrirPageMaj(p.url.clone()),
                ));
            }
            EtatMaj::Installation { version, .. } => {
                e.push(info(format!("Installation de la version {version}…"), ""));
            }
            EtatMaj::Installee { version, .. } => e.push(action(
                "↻",
                format!("Redémarrer pour passer à la version {version}"),
                "Elle est installée",
                Action::RedemarrerMaj,
            )),
        }
        e.push(action("🔄", "Vérifier maintenant", "", Action::VerifierMaj));
        e.push(interne(
            coche(actif),
            "Vérifier au démarrage",
            etat(actif),
            Interne::Reglage(Reglage::VerifierMaj),
        ));
        e
    }

    pub(super) fn elements_stats(&self) -> Vec<Element> {
        let jeux = &self.bib.config.jeux;
        let total: u64 = jeux.iter().map(|j| j.temps_jeu).sum();
        let semaine = stats::temps_depuis(jeux, maintenant().saturating_sub(7 * 86400));
        let parties: usize = jeux.iter().map(|j| j.sessions.len()).sum();
        let joues = jeux.iter().filter(|j| j.temps_jeu > 0).count();
        let mut e = vec![
            info("Temps de jeu total", stats::duree(total)),
            info("7 derniers jours", stats::duree(semaine)),
            info("Parties mesurées", parties.to_string()),
            info("Jeux joués", format!("{joues} / {}", jeux.len())),
        ];
        let (annee, lignes_de_l_annee) = self.lignes_de_l_annee();
        if !lignes_de_l_annee.is_empty() {
            e.push(info(format!("Votre année {annee}"), ""));
            e.extend(lignes_de_l_annee.into_iter().map(|(t, v)| info(t, v)));
        }
        if let Some(jour) = stats::date_locale(maintenant()) {
            let activite = stats::activite_par_jour(jeux, jour, 14);
            let quatorze: u64 = activite.iter().map(|(_, s)| *s).sum();
            e.push(info("14 derniers jours", stats::duree(quatorze)));
        }
        e.extend(
            stats::plus_joues(jeux, 10)
                .into_iter()
                .filter_map(|(id, s)| {
                    let j = self.bib.jeu(id)?;
                    Some(info(format!("Plus joué\u{a0}: {}", j.nom), stats::duree(s)))
                }),
        );
        e.extend(
            stats::temps_par_tag(jeux)
                .into_iter()
                .map(|(t, s)| info(format!("Collection\u{a0}: {t}"), stats::duree(s))),
        );
        let jamais = jeux
            .iter()
            .filter(|j| j.dernier_lancement.is_none())
            .count();
        e.push(info("Jeux jamais lancés", jamais.to_string()));
        e
    }
}
