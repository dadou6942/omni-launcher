//! Exécution des actions de l'utilisateur, lancement des jeux et suivi des parties.

use super::*;

impl App {
    pub(super) fn executer(&mut self, action: Action, ctx: &egui::Context) {
        let Some(action) = self.transposer_action(action) else {
            return;
        };
        match action {
            Action::Selectionner(id) => {
                self.selection = Some(id);
                self.selectionnes.clear();
            }
            Action::FermerDetail => self.selection = None,
            Action::AllerAuJeu(id) => self.aller_au_jeu(id),
            Action::AllerSection(section) => self.aller_section(section),
            Action::Ouvrir(vue) => self.ouvrir_vue(vue),
            Action::Ajouter => self.choisir_exe(ctx),
            Action::AjouterAvecProgramme => self.choisir_programme_et_fichiers(ctx),
            Action::Scanner => self.choisir_dossier_scan(ctx),
            Action::Rescanner => self.rescanner(ctx),
            Action::OublierDossier(dossier) => self.oublier_dossier(&dossier),
            Action::VoirIgnores => self.voir_ignores(),
            Action::VoirNouveaux => self.voir_nouveaux(),
            Action::BasculerPleinEcran => self.commandes.push(Commande::BasculerPleinEcran),
            Action::BasculerBarre => self.basculer_barre(),
            Action::Palette => {
                let jeu = self.jeu_affiche();
                self.palette = Some(palette::EtatPalette::pour(jeu));
                self.rafraichir_sauvegardes();
            }
            Action::Aide => self.aide_ouverte = true,
            Action::ChangerAffichage(affichage) => self.changer_affichage(affichage),
            Action::ChangerTri(tri) => self.changer_tri(tri),
            Action::ChangerTheme(theme) => self.changer_theme(theme, ctx),
            Action::ChangerLangue(langue) => self.changer_langue(langue),
            Action::ChangerEchelle(echelle) => self.changer_echelle(echelle),
            Action::Regler(parametre) => self.appliquer_parametre(parametre, ctx),
            Action::DemanderRestauration(i) => self.demander_restauration(i),
            Action::RenommerTagPartout(tag) => {
                self.dialogue = Some(Dialogue::RenommerTag {
                    texte: tag.clone(),
                    ancien: tag,
                });
            }
            Action::SupprimerTagPartout(tag) => self.dialogue = Some(Dialogue::SupprimerTag(tag)),
            Action::Exporter => self.exporter(ctx),
            Action::Importer => self.choisir_import(),
            Action::VerifierIntrouvables => self.verifier_introuvables(),
            Action::JeuAuHasard => self.proposer_au_hasard(),
            Action::RetirerIntrouvables => self.proposer_retrait_introuvables(),
            Action::RecupererImages => self.recuperer_images(ctx),
            Action::AnnulerRecuperation => self.annuler_lot(),
            Action::VerifierMaj => self.verifier_maj_a_la_demande(ctx),
            Action::InstallerMaj => self.installer_maj(ctx),
            Action::RedemarrerMaj => self.redemarrer_apres_maj(ctx),
            Action::OuvrirDonnees => self.ouvrir_dossier(self.bib.dossiers.racine.clone()),
            Action::OuvrirSauvegardes => self.ouvrir_dossier(self.bib.dossiers.sauvegardes.clone()),
            Action::OuvrirJournal => self.ouvrir_journal(),
            Action::CopierRapport => self.copier_rapport(ctx),
            Action::RejouerMessage => self.rejouer_dernier_message(),
            Action::OuvrirPageCle => {
                self.signaler_echec(platform::ouvrir_url(steamgriddb::PAGE_CLE_API));
            }
            Action::SaisirCle => self.ouvrir_vue(Vue::Parametres),
            Action::ViderCache => self.vider_cache(),
            Action::Quitter => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::Lancer(id) => self.lancer(id, ctx),
            Action::LancerQuandMeme(id) => self.lancer_sans_demander(id, ctx),
            Action::BasculerFavori(id) => self.basculer_favori(id),
            Action::ChangerExe(id) => self.choisir_autre_exe(id),
            Action::ChoisirSuivi(id) => self.choisir_suivi(id, false),
            Action::ChoisirSuiviDossier(id) => self.choisir_suivi(id, true),
            Action::OublierSuivi(id) => self.adopter_suivi(id, None),
            Action::CreerRaccourci(id) => self.creer_raccourci(id),
            Action::ChoisirDossierTravail(id) => self.choisir_dossier_travail(id),
            Action::OublierDossierTravail(id) => self.adopter_dossier_travail(id, None),
            Action::BasculerAdministrateur(id) => self.basculer_administrateur(id),
            Action::DebuterRenommage(id) => self.debuter_renommage(id),
            Action::Renommer(id, nom) => self.renommer(id, &nom),
            Action::ChangerIcone(id) => self.changer_icone(id),
            Action::RetablirIcone(id) => self.retablir_icone(id),
            Action::OuvrirEmplacement(id) => self.ouvrir_emplacement(id),
            Action::EditerArguments(id) => self.editer_arguments(id),
            Action::EditerInfos(id) => self.editer_infos(id),
            Action::EditerTemps(id) => self.editer_temps(id),
            Action::EditerTags(id) => self.editer_tags(id),
            Action::BasculerSelection(id) => self.basculer_selection(id),
            Action::Historique(id) => self.dialogue = Some(Dialogue::Historique(id)),
            Action::MenuJeu(id) => self.palette = Some(palette::EtatPalette::menu_du_jeu(id)),
            Action::EtendreSelection(id) => self.etendre_selection(id),
            Action::ViderSelection => self.selectionnes.clear(),
            Action::StatutSelection(statut) => self.statut_selection(statut),
            Action::CollectionsSelection => {
                self.dialogue = Some(Dialogue::TagsSelection {
                    saisie: String::new(),
                });
            }
            Action::EditerNotes(id) => self.editer_notes(id),
            Action::EditerVisuels(id) => self.editer_visuels(id),
            Action::DemanderRetrait(id) => self.dialogue = Some(Dialogue::Retirer(id)),
            Action::AnnulerRetrait => self.annuler_retrait(),
            Action::DemanderSuppression(id) => self.demander_suppression(id),
        }
    }

    /// Jeu que l'écran met en avant : sélectionné au bureau, sous le curseur en
    /// plein écran.
    fn jeu_affiche(&mut self) -> Option<u64> {
        if !self.mode_tv {
            self.selection
        } else if self.style_xmb() {
            self.jeu_sous_le_curseur()
        } else {
            self.tv.selection()
        }
    }

    /// Affiche l'erreur d'une opération qui, réussie, ne demande aucun message.
    fn signaler_echec(&mut self, resultat: Result<(), String>) {
        if let Err(e) = resultat {
            self.notifier_erreur(e);
        }
    }

    pub(super) fn aller_section(&mut self, section: Section) {
        self.vue = Vue::Bibliotheque;
        self.section = section;
        self.filtre_statut = None;
    }

    fn ouvrir_vue(&mut self, vue: Vue) {
        if vue == Vue::Parametres {
            self.rafraichir_sauvegardes();
        }
        self.vue = vue;
    }

    fn rescanner(&mut self, ctx: &egui::Context) {
        let dossiers = self.bib.dossiers_de_jeux();
        if dossiers.is_empty() {
            self.notifier("Aucun dossier scanné pour l'instant.");
        } else {
            self.scanner_dossiers(dossiers, ctx);
        }
    }

    fn oublier_dossier(&mut self, dossier: &std::path::Path) {
        self.bib.oublier_dossier(dossier);
        self.sauver();
        self.notifier(format!(
            "{} ne sera plus rescanné. Ses jeux restent dans la bibliothèque.",
            dossier.display()
        ));
    }

    fn basculer_barre(&mut self) {
        self.bib.config.barre_repliee = !self.bib.config.barre_repliee;
        self.sauver();
        self.preciser_bureau(if self.bib.config.barre_repliee {
            "Barre latérale repliée"
        } else {
            "Barre latérale dépliée"
        });
    }

    fn changer_affichage(&mut self, affichage: Affichage) {
        self.bib.config.affichage = affichage;
        self.sauver();
        let vue = barre::libelle_affichage(affichage);
        self.preciser_bureau(&format!("Vue «\u{a0}{vue}\u{a0}» choisie"));
    }

    /// Un réglage du bureau changé depuis le plein écran n'y montre rien : on
    /// le confirme par un message.
    fn preciser_bureau(&mut self, effet: &str) {
        if self.mode_tv {
            self.notifier(format!("{effet}, visible au bureau."));
        }
    }

    fn changer_tri(&mut self, tri: Tri) {
        self.bib.config.tri = tri;
        self.sauver();
    }

    pub(super) fn changer_echelle(&mut self, echelle: crate::config::Echelle) {
        self.bib.config.echelle = echelle;
        self.sauver();
    }

    /// Facteur de zoom voulu : le choix de l'utilisateur, sinon 1 au bureau et,
    /// en plein écran, celui que la hauteur de l'écran demande.
    pub(super) fn facteur_echelle(&self, ctx: &egui::Context) -> f32 {
        use crate::config::Echelle;
        if let Some(facteur) = self.bib.config.echelle.facteur() {
            return facteur;
        }
        if !self.mode_tv {
            return 1.0;
        }
        // egui mesure l'écran avant d'appliquer un nouveau zoom : multiplier par
        // celui de la mesure, et non par le zoom courant, qui ferait osciller.
        let zoom = self.zoom_mesure.unwrap_or_else(|| ctx.zoom_factor());
        let hauteur = ctx.input(|i| i.viewport().monitor_size.map(|ecran| ecran.y * zoom));
        hauteur.map_or(1.0, Echelle::facteur_auto)
    }

    /// À chaque image : ne touche au zoom d'egui que s'il doit changer.
    pub(super) fn appliquer_echelle(&mut self, ctx: &egui::Context) {
        let voulu = self.facteur_echelle(ctx);
        // La prochaine taille d'écran sera mesurée avec le zoom de cette image.
        self.zoom_mesure = Some(ctx.zoom_factor());
        if (ctx.zoom_factor() - voulu).abs() > 0.01 {
            ctx.set_zoom_factor(voulu);
        }
    }

    fn changer_langue(&mut self, langue: crate::config::Langue) {
        self.bib.config.langue = langue;
        crate::langue::definir(langue);
        self.sauver();
    }

    fn changer_theme(&mut self, theme: crate::config::Theme, ctx: &egui::Context) {
        self.bib.config.theme = theme;
        self.bib.config.accent_perso = None;
        self.appliquer_theme(ctx);
        self.sauver();
    }

    pub(super) fn verifier_introuvables(&mut self) {
        self.bib.verifier_manquants();
        let n = self.bib.manquants.len();
        self.notifier(match n {
            0 => "Tous les jeux sont présents.".to_string(),
            n => format!(
                "{} {}.",
                crate::texte::compte(n, "jeu", "jeux"),
                crate::texte::mot(n, "introuvable", "introuvables")
            ),
        });
        self.proposer_introuvables();
    }

    /// Met en file les jeux introuvables : chacun sera proposé, l'un après
    /// l'autre, à la relocalisation ou au retrait dès que l'interface est
    /// libre, plutôt que de rester affiché comme indisponible.
    pub(super) fn proposer_introuvables(&mut self) {
        let mut ids: Vec<u64> = self.bib.manquants.iter().copied().collect();
        // `pop` sert le plus ancien jeu en premier.
        ids.sort_unstable_by(|a, b| b.cmp(a));
        self.introuvables_a_proposer = ids;
    }

    /// Ouvre le dialogue du prochain jeu introuvable de la file.
    pub(super) fn proposer_introuvable_suivant(&mut self) {
        if self.introuvables_a_proposer.is_empty() || !self.interface_libre() {
            return;
        }
        while let Some(id) = self.introuvables_a_proposer.pop() {
            if self.bib.manquants.contains(&id) && self.bib.jeu(id).is_some() {
                self.dialogue = Some(Dialogue::Introuvable(id));
                return;
            }
        }
    }

    /// « Plus tard » : plus aucun introuvable proposé jusqu'à la prochaine
    /// vérification ou au prochain démarrage.
    pub(super) fn reporter_introuvables(&mut self) {
        self.dialogue = None;
        self.introuvables_a_proposer.clear();
    }

    /// Ferme la boîte de dialogue sans choisir (Échap, B, clic à côté).
    /// Pour un jeu introuvable cela vaut « Plus tard » : sinon la boîte du jeu
    /// suivant s'ouvrirait aussitôt, autant de fois que de jeux manquants.
    /// Des notes tapées sont enregistrées : « Annuler » est là pour les jeter.
    pub(super) fn fermer_dialogue(&mut self) {
        if matches!(self.dialogue, Some(Dialogue::Introuvable(_))) {
            self.reporter_introuvables();
        } else if let Some(Dialogue::Notes { id, statut, texte }) = self.dialogue.take() {
            self.enregistrer_notes(id, statut, &texte);
        }
    }

    /// Enregistre le statut et les notes d'un jeu, et le dit s'ils ont changé.
    pub(super) fn enregistrer_notes(&mut self, id: u64, statut: Statut, notes: &str) {
        let avant = self.bib.jeu(id).map(|j| (j.statut, j.notes.clone()));
        self.bib.definir_statut(id, statut);
        self.bib.definir_notes(id, notes);
        let Some(j) = self.bib.jeu(id) else { return };
        if avant == Some((j.statut, j.notes.clone())) {
            return;
        }
        let message = format!("Statut et notes de «\u{a0}{}\u{a0}» enregistrés.", j.nom);
        self.sauver();
        self.notifier(message);
    }

    fn proposer_retrait_introuvables(&mut self) {
        self.bib.verifier_manquants();
        if self.bib.manquants.is_empty() {
            self.notifier("Tous les jeux sont présents.");
        } else {
            self.demander_retrait_introuvables();
        }
    }

    fn recuperer_images(&mut self, ctx: &egui::Context) {
        if self.cle_sgdb.trim().is_empty() {
            self.notifier("Ajoutez d'abord votre clé SteamGridDB dans les paramètres.");
        } else {
            self.lancer_lot(ctx);
        }
    }

    fn verifier_maj_a_la_demande(&mut self, ctx: &egui::Context) {
        self.chercher_maj(ctx, true);
        self.notifier("Recherche d'une mise à jour…");
    }

    pub(super) fn ouvrir_journal(&mut self) {
        let journal = journal::chemin_du_journal(&self.bib.dossiers.racine);
        self.signaler_echec(platform::ouvrir_dossier(&journal));
    }

    pub(super) fn copier_rapport(&mut self, ctx: &egui::Context) {
        ctx.copy_text(journal::rapport(
            &self.bib.dossiers.racine,
            maj::VERSION_ACTUELLE,
        ));
        self.notifier("Rapport copié\u{a0}: collez-le dans votre message.");
    }

    pub(super) fn ouvrir_dossier(&mut self, dossier: PathBuf) {
        self.signaler_echec(platform::ouvrir_dossier(&dossier));
    }

    fn basculer_favori(&mut self, id: u64) {
        self.bib.basculer_favori(id);
        self.sauver();
    }

    /// Ouvre le champ du nom sur le jeu, et amène le jeu à l'écran : le champ
    /// ne se dessine que sur un jeu visible.
    fn debuter_renommage(&mut self, id: u64) {
        let Some(nom) = self.bib.jeu(id).map(|j| j.nom.clone()) else {
            return;
        };
        self.vue = Vue::Bibliotheque;
        if !self.ids_visibles().contains(&id) {
            self.aller_section(Section::Tout);
            self.recherche.clear();
        }
        self.selection = Some(id);
        self.defiler_bureau = true;
        self.renommage = Some(Renommage {
            id,
            texte: nom,
            premiere_frame: true,
        });
    }

    fn renommer(&mut self, id: u64, nom: &str) {
        if self.bib.renommer(id, nom) {
            self.sauver();
        }
    }

    fn retablir_icone(&mut self, id: u64) {
        self.bib.changer_icone(id, None);
        self.icones.invalider(id);
        self.sauver();
    }

    fn ouvrir_emplacement(&mut self, id: u64) {
        if let Some(exe) = self.bib.jeu(id).map(|j| j.exe.clone())
            && let Err(e) = platform::ouvrir_dans_explorateur(&exe)
        {
            self.notifier_erreur(format!("Impossible d'ouvrir l'emplacement\u{a0}: {e}"));
        }
    }

    fn editer_infos(&mut self, id: u64) {
        if let Some(j) = self.bib.jeu(id) {
            self.dialogue = Some(Dialogue::Infos {
                id,
                annee: j.annee.map(|a| a.to_string()).unwrap_or_default(),
                genre: j.genre.clone(),
                editeur: j.editeur.clone(),
                description: j.description.clone(),
            });
        }
    }

    fn editer_arguments(&mut self, id: u64) {
        if let Some(j) = self.bib.jeu(id) {
            self.dialogue = Some(Dialogue::Arguments {
                id,
                texte: j.arguments.clone(),
            });
        }
    }

    fn editer_temps(&mut self, id: u64) {
        if let Some(j) = self.bib.jeu(id) {
            self.dialogue = Some(Dialogue::TempsDeJeu {
                id,
                texte: temps_a_corriger(j),
            });
        }
    }

    /// Enregistre un temps de jeu tapé ; `false` s'il n'est pas compris.
    pub(super) fn corriger_temps(&mut self, id: u64, texte: &str) -> bool {
        let Some(secondes) = stats::lire_duree(texte) else {
            self.notifier_erreur(format!(
                "Durée non comprise\u{a0}: écrivez {EXEMPLES_DUREE}."
            ));
            return false;
        };
        // La durée proposée, à la minute près, revient sans changement : les
        // secondes qu'elle n'affiche pas restent.
        let inchange = self
            .bib
            .jeu(id)
            .is_some_and(|j| j.temps_jeu / 60 * 60 == secondes);
        if inchange {
            return true;
        }
        self.bib.definir_temps(id, secondes);
        self.sauver();
        true
    }

    /// Enregistre les informations saisies ; rien n'est enregistré si l'année
    /// est fausse. `false` : le formulaire reste ouvert.
    pub(super) fn enregistrer_infos(
        &mut self,
        id: u64,
        annee: &str,
        genre: &str,
        editeur: &str,
        description: &str,
    ) -> bool {
        // L'année d'abord : c'est le seul champ qui peut être refusé.
        let champs = [
            (ChampInfo::Annee, annee),
            (ChampInfo::Genre, genre),
            (ChampInfo::Editeur, editeur),
            (ChampInfo::Description, description),
        ];
        for (champ, texte) in champs {
            if let Err(raison) = self.bib.definir_info(id, champ, texte) {
                self.notifier_erreur(raison);
                return false;
            }
        }
        self.sauver();
        true
    }

    /// Enregistre la boîte « Informations » ; si l'année est fausse, la boîte
    /// se rouvre avec ce qui a été tapé.
    pub(super) fn valider_infos(&mut self, id: u64, saisie: [String; 4]) {
        let [annee, genre, editeur, description] = &saisie;
        if !self.enregistrer_infos(id, annee, genre, editeur, description) {
            let [annee, genre, editeur, description] = saisie;
            self.dialogue = Some(Dialogue::Infos {
                id,
                annee,
                genre,
                editeur,
                description,
            });
        }
    }

    fn editer_tags(&mut self, id: u64) {
        self.dialogue = Some(Dialogue::Tags {
            id,
            saisie: String::new(),
        });
    }

    fn editer_notes(&mut self, id: u64) {
        if let Some(j) = self.bib.jeu(id) {
            self.dialogue = Some(Dialogue::Notes {
                id,
                statut: j.statut,
                texte: j.notes.clone(),
            });
        }
    }

    fn demander_suppression(&mut self, id: u64) {
        let Some(jeu) = self.bib.jeu(id) else { return };
        self.dialogue = Some(match self.bib.verifier_suppression(jeu) {
            Ok(cible) => Dialogue::Supprimer {
                avertissement: crate::corbeille::avertissement_pour(&cible),
                id,
                cible,
            },
            Err(raison) => Dialogue::SuppressionRefusee { id, raison },
        });
    }

    pub(super) fn changer_icone(&mut self, id: u64) {
        let Some(nom_jeu) = self.bib.jeu(id).map(|j| j.nom.clone()) else {
            return;
        };
        let Some(fichier) = rfd::FileDialog::new()
            .set_title(format!("Nouvelle icône pour {nom_jeu}"))
            .add_filter("Images", &["png", "jpg", "jpeg", "ico", "bmp", "webp"])
            .pick_file()
        else {
            return;
        };
        self.adopter_icone(id, &fichier);
    }

    pub(super) fn adopter_icone(&mut self, id: u64, fichier: &std::path::Path) {
        match icons::importer_icone(fichier, id, &self.bib.dossiers) {
            Ok(nouveau) => {
                self.bib.changer_icone(id, Some(nouveau));
                self.icones.invalider(id);
                self.sauver();
            }
            Err(e) => self.notifier_erreur(e),
        }
    }

    pub(super) fn ajouter_tag(&mut self, id: u64, tag: &str) {
        if let Some(j) = self.bib.config.jeu_mut(id) {
            j.ajouter_tag(tag);
        }
        self.sauver();
    }

    pub(super) fn retirer_tag(&mut self, id: u64, tag: &str) {
        if let Some(j) = self.bib.config.jeu_mut(id) {
            j.retirer_tag(tag);
        }
        self.sauver();
    }

    /// Retire un tag de tous les jeux.
    pub(super) fn supprimer_tag_partout(&mut self, tag: &str) {
        self.bib.config.supprimer_tag(tag);
        self.corriger_section();
        self.sauver();
    }

    /// Renomme un tag sur tous les jeux. La collection affichée suit le tag.
    pub(super) fn renommer_tag_partout(&mut self, ancien: &str, nouveau: &str) {
        let nouveau = nouveau.trim();
        if let Section::Collection(t) = &self.section
            && !nouveau.is_empty()
            && crate::config::memes_tags(t, ancien)
        {
            self.section = Section::Collection(nouveau.to_string());
        }
        self.bib.config.renommer_tag(ancien, nouveau);
        self.sauver();
    }

    /// Repasse à « Tout » quand la collection affichée n'existe plus : son tag a
    /// été supprimé, ou son dernier jeu l'a perdu. Sinon la page garde le titre
    /// d'un tag disparu et affiche « Aucun jeu ici ».
    pub(super) fn corriger_section(&mut self) {
        let Section::Collection(tag) = &self.section else {
            return;
        };
        let existe = self
            .bib
            .config
            .tags()
            .iter()
            .any(|(t, _)| crate::config::memes_tags(t, tag));
        if !existe {
            self.section = Section::Tout;
        }
    }

    /// Jeux parmi lesquels tirer : ceux que l'écran montre. Le bureau suit sa
    /// section et sa recherche, la grille son filtre, le menu XMB toute la
    /// bibliothèque.
    pub(super) fn ids_a_tirer(&self) -> Vec<u64> {
        if !self.mode_tv {
            return self.ids_visibles();
        }
        if !self.style_xmb() {
            return self.ids_tv();
        }
        self.bib.lister(crate::bibliotheque::Filtre {
            section: &Section::Tout,
            recherche: "",
            statut: None,
        })
    }

    /// Tire un jeu parmi ceux qu'on voit et le propose, sans le lancer. Un
    /// nouveau tirage écarte le jeu déjà proposé, s'il y en a un autre.
    pub(super) fn proposer_au_hasard(&mut self) {
        let mut ids = self.ids_a_tirer();
        if let Some(Dialogue::Hasard(propose)) = self.dialogue
            && ids.len() > 1
        {
            ids.retain(|&id| id != propose);
        }
        let graine = crate::bibliotheque::graine_aleatoire();
        match crate::bibliotheque::tirer_au_hasard(&ids, graine) {
            Some(id) => self.dialogue = Some(Dialogue::Hasard(id)),
            None => self.notifier("Aucun jeu à tirer au hasard."),
        }
    }

    pub(super) fn vider_cache(&mut self) {
        let mut restes = 0;
        if let Ok(entrees) = std::fs::read_dir(&self.bib.dossiers.cache) {
            for e in entrees.flatten() {
                if !journal::supprimer_fichier(&e.path()) {
                    restes += 1;
                }
            }
        }
        self.icones.tout_invalider();
        if restes == 0 {
            self.notifier("Cache d'icônes vidé, les icônes vont être ré-extraites.");
        } else {
            self.notifier_erreur(format!(
                "Cache d'icônes : {restes} {} n'a pas pu être effacé (voir le journal).",
                crate::texte::mot(restes, "élément", "éléments")
            ));
        }
    }

    /// Permet de pointer vers le nouvel emplacement d'un jeu déplacé.
    /// Demande un autre exécutable pour ce jeu, à partir de son dossier actuel.
    pub(super) fn choisir_autre_exe(&mut self, id: u64) {
        let Some(dossier) = self.bib.jeu(id).and_then(|j| j.exe.parent()) else {
            return;
        };
        let Some(fichier) = rfd::FileDialog::new()
            .set_title("Exécutable du jeu")
            .add_filter("Exécutables", &["exe"])
            .set_directory(dossier)
            .pick_file()
        else {
            return;
        };
        self.adopter_exe(id, fichier);
    }

    /// Demande le programme ou le dossier à surveiller pour mesurer les parties
    /// d'un jeu que la détection automatique ne voit jamais.
    fn choisir_suivi(&mut self, id: u64, dossier: bool) {
        let Some(depart) = self.bib.jeu(id).and_then(|j| j.exe.parent()) else {
            return;
        };
        let boite = rfd::FileDialog::new().set_directory(depart);
        let choix = if dossier {
            boite.set_title("Dossier du jeu à surveiller").pick_folder()
        } else {
            boite
                .set_title("Programme du jeu à surveiller")
                .add_filter("Exécutables", &["exe"])
                .pick_file()
        };
        if let Some(chemin) = choix {
            self.adopter_suivi(id, Some(chemin));
        }
    }

    pub(super) fn adopter_suivi(&mut self, id: u64, suivi: Option<PathBuf>) {
        let message = match &suivi {
            Some(c) => format!("Le temps de jeu sera mesuré d'après {}.", c.display()),
            None => "Le temps de jeu est de nouveau détecté automatiquement.".to_string(),
        };
        self.bib.definir_suivi(id, suivi);
        self.sauver();
        self.notifier(message);
    }

    fn choisir_dossier_travail(&mut self, id: u64) {
        let Some(depart) = self.bib.jeu(id).and_then(|j| j.exe.parent()) else {
            return;
        };
        let choix = rfd::FileDialog::new()
            .set_directory(depart)
            .set_title("Dossier de travail du jeu")
            .pick_folder();
        if let Some(dossier) = choix {
            self.adopter_dossier_travail(id, Some(dossier));
        }
    }

    pub(super) fn adopter_dossier_travail(&mut self, id: u64, dossier: Option<PathBuf>) {
        let message = match &dossier {
            Some(d) => format!("Le jeu démarrera dans {}.", d.display()),
            None => "Le jeu démarre de nouveau dans le dossier de son exécutable.".to_string(),
        };
        self.bib.definir_dossier_travail(id, dossier);
        self.sauver();
        self.notifier(message);
    }

    fn basculer_administrateur(&mut self, id: u64) {
        let Some(actuel) = self.bib.jeu(id).map(|j| j.administrateur) else {
            return;
        };
        self.bib.definir_administrateur(id, !actuel);
        self.sauver();
        self.notifier(if actuel {
            "Le jeu ne démarrera plus en administrateur."
        } else {
            "Le jeu démarrera toujours en administrateur."
        });
    }

    /// Répare les jeux proposés après une relocalisation.
    pub(super) fn deplacer_les_voisins(&mut self) {
        if let Some(Dialogue::VoisinsDeplaces { voisins }) = self.dialogue.take() {
            self.reparer_voisins(voisins);
        }
    }

    pub(super) fn reparer_voisins(&mut self, voisins: Vec<(u64, PathBuf)>) {
        let n = self.bib.deplacer_voisins(&voisins);
        self.icones.tout_invalider();
        self.sauver();
        self.notifier(format!(
            "{} {}.",
            crate::texte::nb_jeux(n),
            crate::texte::mot(n, "réparé", "réparés")
        ));
    }

    pub(super) fn adopter_exe(&mut self, id: u64, fichier: PathBuf) {
        let nom = fichier.file_name().unwrap_or_default();
        let nom = nom.to_string_lossy().into_owned();
        let ancien = self.bib.jeu(id).map(|j| j.exe.clone());
        match self.bib.changer_exe(id, fichier.clone()) {
            Ok(()) => {
                self.icones.invalider(id);
                self.sauver();
                self.notifier(format!("Exécutable du jeu\u{a0}: {nom}"));
                if let Some(ancien) = ancien {
                    let voisins = self.bib.voisins_deplaces(&ancien, &fichier);
                    if !voisins.is_empty() {
                        self.dialogue = Some(Dialogue::VoisinsDeplaces { voisins });
                    }
                }
            }
            Err(autre) => {
                self.notifier_erreur(format!(
                    "{nom} est déjà l'exécutable de «\u{a0}{autre}\u{a0}»."
                ));
            }
        }
    }
}

/// Temps de jeu proposé à la correction, écrit comme `stats::lire_duree` le lit.
pub(super) fn temps_a_corriger(jeu: &Jeu) -> String {
    stats::duree(jeu.temps_jeu / 60 * 60)
}
