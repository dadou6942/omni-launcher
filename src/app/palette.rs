//! Palette de commandes (Ctrl+K) et aide des raccourcis clavier.

use super::barre::{libelle_affichage, libelle_tri};
use super::*;
use crate::texte::sans_accents;

/// Lignes affichées au maximum, le reste s'obtient en précisant la recherche.
const RESULTATS_MAX: usize = 100;
const LARGEUR_PALETTE: f32 = 620.0;

pub(super) const RACCOURCIS: &[(&str, &str)] = &[
    ("Ctrl+K", "Palette de commandes"),
    ("Ctrl+F", "Rechercher un jeu"),
    ("Entrée", "Jouer au jeu sélectionné ou au premier résultat"),
    (
        "Échap",
        "Tout désélectionner, effacer la recherche ou fermer le panneau",
    ),
    ("Flèches", "Passer d'un jeu à l'autre"),
    ("F2", "Renommer le jeu sélectionné"),
    ("Suppr", "Retirer le jeu sélectionné du launcher"),
    (
        "Ctrl+D",
        "Ajouter le jeu sélectionné aux favoris, ou l'en retirer",
    ),
    ("Menu ou Maj+F10", "Actions du jeu sélectionné"),
    (
        "Ctrl+clic",
        "Ajouter un jeu à la sélection, ou l'en retirer",
    ),
    ("Maj+clic", "Sélectionner tous les jeux jusqu'à celui-ci"),
    ("Ctrl+N", "Ajouter un jeu"),
    ("Ctrl+O", "Scanner un dossier"),
    ("Ctrl+B", "Replier la barre latérale"),
    ("Ctrl+Z", "Annuler le dernier retrait d'un jeu"),
    ("F1", "Afficher cette aide"),
    ("F11", "Mode plein écran"),
];

#[derive(Clone)]
pub(super) struct EntreePalette {
    libelle: String,
    raccourci: &'static str,
    action: Action,
}

fn entree(libelle: impl Into<String>, raccourci: &'static str, action: Action) -> EntreePalette {
    EntreePalette {
        libelle: libelle.into(),
        raccourci,
        action,
    }
}

/// `true` si tous les mots de la saisie figurent dans le libellé.
fn correspond(libelle: &str, saisie: &str) -> bool {
    let libelle = sans_accents(libelle);
    saisie
        .split_whitespace()
        .all(|mot| libelle.contains(&sans_accents(mot)))
}

/// La Grille n'a ni sections, ni pages, ni champ pour renommer : ces commandes
/// n'y montreraient rien.
fn a_un_effet_en_grille(action: &Action) -> bool {
    !matches!(
        action,
        Action::AllerSection(_)
            | Action::Ouvrir(_)
            | Action::DebuterRenommage(_)
            | Action::SaisirCle
    )
}

#[derive(Default)]
pub(super) struct EtatPalette {
    saisie: String,
    index: usize,
    /// Jeu montré à l'ouverture : ses actions sont proposées en premier.
    jeu: Option<u64>,
    /// Ouverte par la touche Menu : seulement les actions du jeu.
    menu_du_jeu: bool,
}

impl EtatPalette {
    pub(super) fn pour(jeu: Option<u64>) -> Self {
        Self {
            jeu,
            ..Self::default()
        }
    }

    pub(super) fn menu_du_jeu(id: u64) -> Self {
        Self {
            jeu: Some(id),
            menu_du_jeu: true,
            ..Self::default()
        }
    }
}

impl App {
    fn entrees_generales(&self) -> Vec<EntreePalette> {
        let mut e = vec![
            entree("Ajouter un jeu", "Ctrl+N", Action::Ajouter),
            entree("Scanner un dossier", "Ctrl+O", Action::Scanner),
            entree("Rescanner les dossiers de jeux", "", Action::Rescanner),
            entree("Tirer un jeu au hasard", "", Action::JeuAuHasard),
            entree(
                "Aller à : Bibliothèque",
                "",
                Action::AllerSection(Section::Tout),
            ),
            entree(
                "Aller à : Récents",
                "",
                Action::AllerSection(Section::Recents),
            ),
            entree(
                "Aller à : Favoris",
                "",
                Action::AllerSection(Section::Favoris),
            ),
            entree(
                "Ouvrir les statistiques",
                "",
                Action::Ouvrir(Vue::Statistiques),
            ),
            entree("Ouvrir les paramètres", "", Action::Ouvrir(Vue::Parametres)),
            entree("Mode plein écran", "F11", Action::BasculerPleinEcran),
            entree(
                "Replier ou déplier la barre latérale",
                "Ctrl+B",
                Action::BasculerBarre,
            ),
            entree("Raccourcis clavier", "F1", Action::Aide),
            entree(
                "Vérifier les jeux introuvables",
                "",
                Action::VerifierIntrouvables,
            ),
            entree(
                "Retirer les jeux introuvables",
                "",
                Action::RetirerIntrouvables,
            ),
            entree(
                "Récupérer les images manquantes",
                "",
                Action::RecupererImages,
            ),
            entree("Exporter la bibliothèque", "", Action::Exporter),
            entree("Importer une bibliothèque", "", Action::Importer),
            entree("Ouvrir le dossier des données", "", Action::OuvrirDonnees),
            entree("Ouvrir le journal", "", Action::OuvrirJournal),
            entree("Copier le rapport de diagnostic", "", Action::CopierRapport),
            entree("Rejouer le dernier message", "", Action::RejouerMessage),
            entree(
                "Ouvrir le dossier des sauvegardes",
                "",
                Action::OuvrirSauvegardes,
            ),
            entree("Vider le cache d'icônes", "", Action::ViderCache),
            entree("Vérifier les mises à jour", "", Action::VerifierMaj),
            entree("Quitter", "", Action::Quitter),
        ];
        if !self.scan_ignores.is_empty() {
            let libelle = "Voir les fichiers ignorés du dernier scan";
            e.push(entree(libelle, "", Action::VoirIgnores));
        }
        e.extend(self.bib.dossiers_de_jeux().into_iter().map(|d| {
            let libelle = format!("Oublier le dossier de jeux : {}", d.display());
            entree(libelle, "", Action::OublierDossier(d))
        }));
        e.extend(self.retraits_annulables().map(|noms| {
            entree(
                format!("Annuler le retrait : {noms}"),
                "Ctrl+Z",
                Action::AnnulerRetrait,
            )
        }));
        for a in [Affichage::Grille, Affichage::Jaquettes, Affichage::Liste] {
            let libelle = format!("Vue : {}", libelle_affichage(a));
            e.push(entree(libelle, "", Action::ChangerAffichage(a)));
        }
        for t in [
            Tri::Nom,
            Tri::DernierLancement,
            Tri::DateAjout,
            Tri::TempsDeJeu,
        ] {
            e.push(entree(
                format!("Trier par : {}", libelle_tri(t)),
                "",
                Action::ChangerTri(t),
            ));
        }
        for theme_choisi in theme::TOUS {
            let libelle = format!("Thème : {}", theme::nom(theme_choisi));
            e.push(entree(libelle, "", Action::ChangerTheme(theme_choisi)));
        }
        for i in Intelligente::TOUTES {
            e.push(entree(
                format!("Aller à : {}", i.libelle()),
                "",
                Action::AllerSection(Section::Intelligente(i)),
            ));
        }
        for echelle in crate::config::Echelle::TOUTES {
            let libelle = format!("Taille de l'interface : {}", echelle.libelle());
            e.push(entree(libelle, "", Action::ChangerEchelle(echelle)));
        }
        for (tag, _) in self.bib.config.tags() {
            let libelle = format!("Collection : {tag}");
            e.push(entree(
                libelle,
                "",
                Action::AllerSection(Section::Collection(tag.clone())),
            ));
            e.push(entree(
                format!("Collection : renommer « {tag} »"),
                "",
                Action::RenommerTagPartout(tag.clone()),
            ));
            e.push(entree(
                format!("Collection : supprimer « {tag} »"),
                "",
                Action::SupprimerTagPartout(tag),
            ));
        }
        e.extend(self.entrees_selection());
        e.extend(self.entrees_reglages());
        e.extend(self.entrees_sauvegardes());
        e
    }

    /// Les réglages du plein écran et de l'apparence, comme dans le menu XMB.
    fn entrees_reglages(&self) -> Vec<EntreePalette> {
        use crate::config::{Glyphes, StylePleinEcran};
        let c = &self.bib.config;
        let mut e = Vec::new();
        for (r, nom, actif) in [
            (
                Reglage::Recents,
                "Bannière « Reprendre »",
                c.afficher_recents,
            ),
            (
                Reglage::FermerFin,
                "Fermer le launcher à la fin de la partie",
                c.fermer_apres_lancement,
            ),
            (
                Reglage::FondAnime,
                "Fond animé du plein écran",
                c.fond_anime,
            ),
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
            (
                Reglage::VerifierMaj,
                "Vérifier les mises à jour au démarrage",
                c.verifier_maj,
            ),
        ] {
            let etat = if actif { "désactiver" } else { "activer" };
            e.push(entree(
                format!("{nom} : {etat}"),
                "",
                Action::Regler(Parametre::Basculer(r)),
            ));
        }
        for (style, nom) in [
            (StylePleinEcran::Xmb, "Menu XMB"),
            (StylePleinEcran::Grille, "Grille"),
        ] {
            e.push(entree(
                format!("Style du plein écran : {nom}"),
                "",
                Action::Regler(Parametre::Style(style)),
            ));
        }
        for (glyphes, nom) in [
            (Glyphes::Auto, "automatiques"),
            (Glyphes::Xbox, "Xbox"),
            (Glyphes::PlayStation, "PlayStation"),
        ] {
            e.push(entree(
                format!("Boutons affichés : {nom}"),
                "",
                Action::Regler(Parametre::Glyphes(glyphes)),
            ));
        }
        e.push(entree(
            "Couleur d'accent : celle du thème",
            "",
            Action::Regler(Parametre::Accent(None)),
        ));
        for (nom, couleur) in theme::ACCENTS {
            e.push(entree(
                format!("Couleur d'accent : {nom}"),
                "",
                Action::Regler(Parametre::Accent(Some(couleur))),
            ));
        }
        for taille in theme::TAILLES_TUILE {
            e.push(entree(
                format!("Taille des tuiles : {taille:.0} px"),
                "",
                Action::Regler(Parametre::TailleTuile(taille)),
            ));
        }
        e.push(entree(
            "Obtenir une clé SteamGridDB",
            "",
            Action::OuvrirPageCle,
        ));
        e.push(entree(
            "Saisir la clé SteamGridDB (Paramètres)",
            "",
            Action::SaisirCle,
        ));
        e
    }

    /// Ce qu'on peut donner d'un coup aux jeux sélectionnés, s'il y en a.
    fn entrees_selection(&self) -> Vec<EntreePalette> {
        if self.groupe().is_empty() {
            return Vec::new();
        }
        let statuts = Statut::TOUS.into_iter().map(|s| {
            let libelle = format!("Sélection : statut « {} »", s.libelle());
            entree(libelle, "", Action::StatutSelection(s))
        });
        let mut e: Vec<EntreePalette> = statuts.collect();
        e.push(entree(
            "Sélection : collections",
            "",
            Action::CollectionsSelection,
        ));
        e.push(entree(
            "Tout désélectionner",
            "Échap",
            Action::ViderSelection,
        ));
        e
    }

    /// Une entrée par sauvegarde connue, pour restaurer sans passer par les Paramètres.
    fn entrees_sauvegardes(&self) -> Vec<EntreePalette> {
        self.sauvegardes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.nb_jeux.is_some())
            .map(|(i, s)| {
                entree(
                    format!(
                        "Restaurer la sauvegarde du {}",
                        sauvegarde::libelle_date(s.date)
                    ),
                    "",
                    Action::DemanderRestauration(i),
                )
            })
            .collect()
    }

    /// Actions du jeu affiché, proposées en premier.
    fn entrees_du_jeu(&self) -> Vec<EntreePalette> {
        let jeu = self.palette.as_ref().and_then(|e| e.jeu);
        let Some(j) = jeu.and_then(|id| self.bib.jeu(id)) else {
            return Vec::new();
        };
        let (id, nom) = (j.id, &j.nom);
        let favori = if j.favori {
            "Retirer des favoris"
        } else {
            "Ajouter aux favoris"
        };
        let lot = if self.selectionnes.contains(&id) {
            "retirer de la sélection"
        } else {
            "ajouter à la sélection"
        };
        let mut entrees = vec![
            entree(format!("{nom} : jouer"), "Entrée", Action::Lancer(id)),
            entree(
                format!("{nom} : {favori}"),
                "Ctrl+D",
                Action::BasculerFavori(id),
            ),
            entree(
                format!("{nom} : ouvrir l'emplacement"),
                "",
                Action::OuvrirEmplacement(id),
            ),
            entree(format!("{nom} : collections"), "", Action::EditerTags(id)),
            entree(
                format!("{nom} : {lot}"),
                "Ctrl+clic",
                Action::BasculerSelection(id),
            ),
            entree(
                format!("{nom} : statut et notes"),
                "",
                Action::EditerNotes(id),
            ),
            entree(
                format!("{nom} : renommer"),
                "F2",
                Action::DebuterRenommage(id),
            ),
            entree(
                format!("{nom} : modifier l'icône"),
                "",
                Action::ChangerIcone(id),
            ),
            entree(
                format!("{nom} : jaquette et bannière"),
                "",
                Action::EditerVisuels(id),
            ),
            entree(
                format!("{nom} : arguments de lancement"),
                "",
                Action::EditerArguments(id),
            ),
            entree(
                format!("{nom} : corriger le temps de jeu"),
                "",
                Action::EditerTemps(id),
            ),
            entree(
                format!("{nom} : changer l'exécutable"),
                "",
                Action::ChangerExe(id),
            ),
            entree(
                format!("{nom} : retirer du launcher"),
                "Suppr",
                Action::DemanderRetrait(id),
            ),
            entree(
                format!("{nom} : supprimer du disque"),
                "",
                Action::DemanderSuppression(id),
            ),
        ];
        // Sans icône choisie, il n'y a rien à rétablir.
        if j.icone_perso.is_some() {
            entrees.insert(
                7,
                entree(
                    format!("{nom} : rétablir l'icône d'origine"),
                    "",
                    Action::RetablirIcone(id),
                ),
            );
        }
        entrees
    }

    fn resultats_palette(&self, saisie: &str) -> Vec<EntreePalette> {
        let grille = self.mode_tv && !self.style_xmb();
        let mut toutes = self.entrees_du_jeu();
        let menu_du_jeu = self.palette.as_ref().is_some_and(|e| e.menu_du_jeu);
        if !menu_du_jeu {
            toutes.extend(self.entrees_generales());
        }
        if !menu_du_jeu && !saisie.trim().is_empty() {
            toutes.extend(
                self.bib
                    .config
                    .jeux
                    .iter()
                    .map(|j| entree(format!("Jouer à {}", j.nom), "", Action::Lancer(j.id))),
            );
        }
        toutes
            .into_iter()
            .filter(|e| !grille || a_un_effet_en_grille(&e.action))
            .filter(|e| correspond(&e.libelle, saisie))
            .take(RESULTATS_MAX)
            .collect()
    }

    pub(super) fn fenetre_palette(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(etat) = &self.palette else { return };
        let resultats = self.resultats_palette(&etat.saisie);
        let p = theme::p();
        let n = resultats.len();

        // Avant le champ de saisie, qui garderait ces touches pour lui.
        let (bas, haut, entree_key, echap) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        let indice = match self.palette.as_ref() {
            Some(e) if e.menu_du_jeu => {
                let nom = e
                    .jeu
                    .and_then(|id| self.bib.jeu(id))
                    .map(|j| j.nom.as_str());
                format!("Actions de «\u{a0}{}\u{a0}»…", nom.unwrap_or_default())
            }
            _ => "Tapez une commande ou le nom d'un jeu…".to_string(),
        };
        let Some(etat) = &mut self.palette else {
            return;
        };
        if bas && n > 0 {
            etat.index = (etat.index + 1) % n;
        }
        if haut && n > 0 {
            etat.index = (etat.index + n - 1) % n;
        }
        etat.index = etat.index.min(n.saturating_sub(1));
        let mut choisi = entree_key
            .then(|| resultats.get(etat.index).cloned())
            .flatten();

        let id = egui::Id::unique("palette_commandes");
        let zone = egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, [0.0, 90.0]);
        let reponse = egui::Modal::new(id).area(zone).show(ctx, |ui| {
            ui.set_width(LARGEUR_PALETTE.min(ctx.content_rect().width() - theme::ESPACE_XXL));
            let champ = ui.add(
                egui::TextEdit::singleline(&mut etat.saisie)
                    .hint_text(indice)
                    .desired_width(f32::INFINITY)
                    .margin(egui::vec2(theme::ESPACE_M, theme::ESPACE_S)),
            );
            champ.request_focus();
            if champ.changed() {
                etat.index = 0;
            }
            ui.add_space(theme::ESPACE_S);
            egui::ScrollArea::vertical()
                .max_height(380.0)
                .show(ui, |ui| {
                    if resultats.is_empty() {
                        ui.label(RichText::new("Aucune commande trouvée.").color(p.fg_muted));
                    }
                    for (i, e) in resultats.iter().enumerate() {
                        let actif = i == etat.index;
                        let (rect, r) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 34.0),
                            Sense::click(),
                        );
                        if actif {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(theme::RAYON_S),
                                p.accent.gamma_multiply(0.16),
                            );
                            if bas || haut {
                                ui.scroll_to_rect(rect, None);
                            }
                        }
                        ui.painter().text(
                            rect.left_center() + Vec2::new(theme::ESPACE_M, 0.0),
                            Align2::LEFT_CENTER,
                            &e.libelle,
                            FontId::proportional(theme::POLICE_CORPS),
                            if actif { p.accent } else { p.fg },
                        );
                        ui.painter().text(
                            rect.right_center() - Vec2::new(theme::ESPACE_M, 0.0),
                            Align2::RIGHT_CENTER,
                            e.raccourci,
                            FontId::proportional(theme::POLICE_LEGENDE),
                            p.fg_muted,
                        );
                        if r.clicked() {
                            choisi = Some(e.clone());
                        }
                    }
                });
        });

        if let Some(e) = choisi {
            self.palette = None;
            actions.push(e.action);
        } else if echap || reponse.should_close() {
            self.palette = None;
        }
    }

    pub(super) fn fenetre_aide(&mut self, ctx: &egui::Context) {
        if !self.aide_ouverte {
            return;
        }
        let reponse = egui::Modal::new(egui::Id::unique("aide_raccourcis")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading("Raccourcis clavier");
            ui.add_space(theme::ESPACE_S);
            tableau_raccourcis(ui);
            ui.add_space(theme::ESPACE_M);
            ui.button("Fermer").clicked()
        });
        if reponse.inner || reponse.should_close() {
            self.aide_ouverte = false;
        }
    }
}

pub(super) fn tableau_raccourcis(ui: &mut egui::Ui) {
    let p = theme::p();
    egui::Grid::new("raccourcis")
        .num_columns(2)
        .spacing([theme::ESPACE_L, theme::ESPACE_S])
        .show(ui, |ui| {
            for (touche, effet) in RACCOURCIS {
                ui.label(RichText::new(*touche).strong().color(p.accent));
                ui.label(*effet);
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::app::essais::{app_de_test, config_de_reference, verifier_reference};

    fn lignes(entrees: &[EntreePalette]) -> String {
        entrees
            .iter()
            .map(|e| format!("  {} | {} | {:?}\n", e.libelle, e.raccourci, e.action))
            .collect()
    }

    /// Commandes de la palette, dans l'ordre : sans saisie, avec un jeu
    /// sélectionné, puis en tapant le nom d'un jeu.
    #[test]
    fn commandes_de_la_palette_figees() {
        let mut app = app_de_test("palette", config_de_reference());
        let mut texte = format!("[sans saisie]\n{}", lignes(&app.resultats_palette("")));
        app.palette = Some(EtatPalette::pour(Some(1)));
        texte += &format!(
            "[jeu 1 sélectionné, « favoris »]\n{}",
            lignes(&app.resultats_palette("favoris"))
        );
        app.palette = None;
        texte += &format!("[« foret »]\n{}", lignes(&app.resultats_palette("foret")));
        texte += &format!(
            "[« theme o »]\n{}",
            lignes(&app.resultats_palette("theme o"))
        );
        verifier_reference("src/app/palette_reference.txt", &texte);
    }

    /// Exécute l'entrée de la palette qui porte exactement ce libellé.
    fn lancer_entree(app: &mut App, libelle: &str) {
        let entree = app
            .resultats_palette(libelle)
            .into_iter()
            .find(|e| e.libelle == libelle)
            .unwrap_or_else(|| panic!("entrée absente de la palette : {libelle}"));
        app.executer(entree.action, &egui::Context::default());
    }

    #[test]
    fn les_reglages_du_menu_plein_ecran_sont_aussi_dans_la_palette() {
        use crate::config::{Glyphes, StylePleinEcran};
        let mut app = app_de_test("palette_reglages", config_de_reference());
        let sons = app.bib.config.sons;
        lancer_entree(
            &mut app,
            &format!(
                "Sons de navigation : {}",
                if sons { "désactiver" } else { "activer" }
            ),
        );
        assert_eq!(app.bib.config.sons, !sons);

        lancer_entree(&mut app, "Style du plein écran : Grille");
        assert_eq!(app.bib.config.style_plein_ecran, StylePleinEcran::Grille);
        lancer_entree(&mut app, "Boutons affichés : PlayStation");
        assert_eq!(app.bib.config.glyphes, Glyphes::PlayStation);
        lancer_entree(&mut app, "Couleur d'accent : Bleu");
        assert_eq!(app.bib.config.accent_perso, Some([0x5a, 0xa9, 0xff]));
        lancer_entree(&mut app, "Couleur d'accent : celle du thème");
        assert_eq!(app.bib.config.accent_perso, None);
        lancer_entree(&mut app, "Taille des tuiles : 180 px");
        assert_eq!(app.bib.config.taille_tuile, 180.0);
    }

    #[test]
    fn la_palette_gere_les_tags_partout_et_la_restauration() {
        let mut app = app_de_test("palette_tags_sauv", config_de_reference());
        let tag = app.bib.config.tags()[0].0.clone();
        lancer_entree(&mut app, &format!("Collection : renommer « {tag} »"));
        assert!(
            matches!(&app.dialogue, Some(Dialogue::RenommerTag { ancien, .. }) if *ancien == tag)
        );
        lancer_entree(&mut app, &format!("Collection : supprimer « {tag} »"));
        assert!(matches!(&app.dialogue, Some(Dialogue::SupprimerTag(t)) if *t == tag));

        app.sauvegardes = vec![
            InfoSauvegarde {
                chemin: PathBuf::from("a.json"),
                date: 1_700_000_000,
                nb_jeux: Some(3),
            },
            InfoSauvegarde {
                chemin: PathBuf::from("b.json"),
                date: 1_600_000_000,
                nb_jeux: None,
            },
        ];
        let restaurations: Vec<_> = app
            .resultats_palette("restaurer")
            .into_iter()
            .map(|e| e.action)
            .collect();
        assert_eq!(
            restaurations.len(),
            1,
            "une sauvegarde illisible n'est pas proposée"
        );
        app.executer(restaurations[0].clone(), &egui::Context::default());
        assert!(matches!(&app.dialogue, Some(Dialogue::Restaurer(s)) if s.nb_jeux == Some(3)));
    }

    /// Nom du jeu dont la palette propose les actions, juste ouverte.
    fn jeu_de_la_palette(app: &mut App) -> Option<String> {
        app.executer(Action::Palette, &egui::Context::default());
        let premiere = app.resultats_palette("jouer").into_iter().next()?;
        app.palette = None;
        premiere
            .libelle
            .strip_suffix(" : jouer")
            .map(str::to_string)
    }

    #[test]
    fn en_grille_la_palette_ne_propose_pas_d_entree_morte() {
        let mut app = app_de_test("palette_grille", config_de_reference());
        app.bib.config.style_plein_ecran = crate::config::StylePleinEcran::Grille;
        app.mode_tv = true;
        app.tv.retrouver_jeu(1);
        app.executer(Action::Palette, &egui::Context::default());
        let mortes: Vec<String> = app
            .resultats_palette("")
            .into_iter()
            .filter(|e| {
                matches!(
                    e.action,
                    Action::AllerSection(_)
                        | Action::Ouvrir(_)
                        | Action::DebuterRenommage(_)
                        | Action::SaisirCle
                )
            })
            .map(|e| e.libelle)
            .collect();
        assert!(mortes.is_empty(), "{mortes:?}");
        assert!(!app.resultats_palette("Thème").is_empty());
    }

    #[test]
    fn la_palette_vise_le_jeu_que_l_ecran_montre() {
        use crate::config::StylePleinEcran;
        let mut app = app_de_test("palette_jeu_vise", config_de_reference());
        assert_eq!(jeu_de_la_palette(&mut app), None);
        app.selection = Some(1);
        assert_eq!(jeu_de_la_palette(&mut app).as_deref(), Some("Cité Néon"));

        // Au menu XMB, la sélection du bureau ne compte plus : c'est le jeu
        // sous le curseur (le premier par ordre alphabétique).
        app.mode_tv = true;
        assert_eq!(
            jeu_de_la_palette(&mut app).as_deref(),
            Some("aventure polaire")
        );
        // En Grille non plus.
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.tv.retrouver_jeu(3);
        assert_eq!(jeu_de_la_palette(&mut app).as_deref(), Some("Forêt Perdue"));
    }

    #[test]
    fn retablir_l_icone_n_est_propose_qu_avec_une_icone_choisie() {
        let mut app = app_de_test("palette_icone", config_de_reference());
        app.palette = Some(EtatPalette::pour(Some(1)));
        let existe = |app: &App| {
            app.resultats_palette("icone")
                .iter()
                .any(|e| e.libelle.contains("rétablir l'icône"))
        };
        app.bib.config.jeu_mut(1).unwrap().icone_perso = None;
        assert!(!existe(&app));
        app.bib.config.jeu_mut(1).unwrap().icone_perso = Some("1.png".into());
        assert!(existe(&app));
    }

    #[test]
    fn palette_limitee_au_maximum_de_resultats() {
        let mut config = Config::default();
        for i in 0..RESULTATS_MAX + 40 {
            let id = config.nouvel_id();
            let exe = PathBuf::from(format!("C:/{i}.exe"));
            config
                .jeux
                .push(Jeu::nouveau(id, format!("Jeu {i}"), exe, None));
        }
        let app = app_de_test("palette_max", config);
        assert_eq!(app.resultats_palette("jeu").len(), RESULTATS_MAX);
    }

    #[test]
    fn tous_les_mots_doivent_correspondre() {
        assert!(correspond("Vérifier les mises à jour", "mises jour"));
        assert!(correspond("Vérifier les mises à jour", "VÉRIFIER"));
        assert!(correspond("Thème : Clair", "theme"));
        assert!(!correspond("Vérifier les mises à jour", "mises tags"));
        assert!(correspond("Quitter", ""));
    }

    #[test]
    fn la_selection_se_retrouve_dans_la_palette() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("palette_selection", config_de_reference());
        app.selection = Some(3);
        app.executer(Action::Palette, &ctx);
        let nom = app.bib.jeu(3).unwrap().nom.clone();
        lancer_entree(&mut app, &format!("{nom} : ajouter à la sélection"));
        assert_eq!(app.groupe(), [3]);
        lancer_entree(&mut app, "Sélection : statut « Abandonné »");
        assert_eq!(app.bib.jeu(3).unwrap().statut, Statut::Abandonne);
        lancer_entree(&mut app, "Sélection : collections");
        assert!(matches!(app.dialogue, Some(Dialogue::TagsSelection { .. })));
        app.dialogue = None;
        lancer_entree(&mut app, "Tout désélectionner");
        assert!(app.groupe().is_empty());
        let restes: Vec<String> = app
            .resultats_palette("Sélection")
            .into_iter()
            .map(|e| e.libelle)
            .filter(|l| l.starts_with("Sélection :"))
            .collect();
        assert!(restes.is_empty(), "{restes:?}");
    }

    #[test]
    fn le_menu_du_jeu_au_clavier_ne_montre_que_ses_actions() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("palette_menu_jeu", config_de_reference());
        app.executer(Action::MenuJeu(3), &ctx);
        let nom = app.bib.jeu(3).unwrap().nom.clone();
        let libelles: Vec<String> = app
            .resultats_palette("")
            .into_iter()
            .map(|e| e.libelle)
            .collect();
        assert!(!libelles.is_empty());
        let autres: Vec<&String> = libelles
            .iter()
            .filter(|l| !l.starts_with(&format!("{nom} :")))
            .collect();
        assert!(autres.is_empty(), "{autres:?}");
        // Taper filtre encore, parmi les actions du jeu.
        let renommer = app.resultats_palette("renommer");
        assert_eq!(renommer.len(), 1);
        assert_eq!(renommer[0].raccourci, "F2");
    }

    #[test]
    fn la_palette_dit_jouer_et_parametres() {
        let mut app = app_de_test("palette_mots", config_de_reference());
        app.selection = Some(1);
        app.executer(Action::Palette, &egui::Context::default());
        let mut textes: Vec<String> = app
            .resultats_palette("a")
            .into_iter()
            .map(|e| e.libelle)
            .collect();
        textes.extend(RACCOURCIS.iter().map(|(_, effet)| effet.to_string()));
        for mot in [
            "Lancer",
            "lancer",
            "Réglages",
            "réglages",
            "Configuration",
            "Options",
        ] {
            let fautifs: Vec<&String> = textes.iter().filter(|t| t.contains(mot)).collect();
            assert!(fautifs.is_empty(), "{mot} : {fautifs:?}");
        }
    }
}
