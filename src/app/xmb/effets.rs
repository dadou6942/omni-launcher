//! Effets des éléments du menu XMB : réglages, sélection de fichiers, actions internes et saisies.

use super::*;
use crate::app::donnees::ModeImport;

impl App {
    pub(super) fn appliquer_effet(
        &mut self,
        effet: Effet,
        ctx: &egui::Context,
        actions: &mut Vec<Action>,
    ) {
        match effet {
            Effet::Aucun => {}
            Effet::Action(a) => actions.push(a),
            Effet::Ouvrir(page) => {
                if let Page::Fichiers(but, None) = page {
                    self.ouvrir_navigateur(but);
                    return;
                }
                if let Page::ImagesJeu(id) = page {
                    self.ouvrir_visuels(id);
                }
                self.xmb.oublier_fichiers();
                self.xmb.ouvrir(page);
            }
            Effet::Saisir(titre, initial, saisie) => {
                self.xmb.clavier = Some(Clavier::nouveau(titre, initial, saisie));
            }
            Effet::Interne(i) => self.appliquer_interne(i, ctx),
        }
    }

    pub(super) fn basculer_reglage(&mut self, r: Reglage) {
        let c = &mut self.bib.config;
        let champ = match r {
            Reglage::Recents => &mut c.afficher_recents,
            Reglage::FermerFin => &mut c.fermer_apres_lancement,
            Reglage::FondAnime => &mut c.fond_anime,
            Reglage::Sons => &mut c.sons,
            Reglage::DemarrerPleinEcran => &mut c.demarrer_plein_ecran,
            Reglage::BasculeManette => &mut c.bascule_manette,
            Reglage::VerifierMaj => &mut c.verifier_maj,
        };
        *champ = !*champ;
        self.sauver();
    }

    pub(super) fn appliquer_selection(&mut self, but: But, chemin: PathBuf, ctx: &egui::Context) {
        self.fermer_fichiers();
        self.retenir_dossier(&but, &chemin);
        match but {
            But::Ajouter => self.ajouter_fichiers(vec![chemin], ctx),
            But::Scanner => self.lancer_scan(chemin, ctx),
            But::Programme => self
                .xmb
                .ouvrir(Page::Fichiers(But::FichierDuProgramme(chemin), None)),
            But::FichierDuProgramme(programme) => {
                self.ajouter_avec_programme(programme, vec![chemin], ctx);
            }
            But::Localiser(id) => {
                self.dialogue = None;
                self.adopter_exe(id, chemin);
            }
            But::SuiviProgramme(id) | But::SuiviDossier(id) => {
                self.adopter_suivi(id, Some(chemin));
            }
            But::DossierTravail(id) => self.adopter_dossier_travail(id, Some(chemin)),
            But::Icone(id) => self.adopter_icone(id, &chemin),
            But::Image(id, genre) => self.importer_visuel(id, genre, &chemin),
            But::Exporter => self.exporter_dans(chemin, ctx),
            But::Importer => self.lire_import(&chemin),
        }
    }

    pub(super) fn appliquer_interne(&mut self, i: Interne, ctx: &egui::Context) {
        match i {
            Interne::Reglage(r) => self.appliquer_parametre(Parametre::Basculer(r), ctx),
            Interne::Accent(couleur) => self.appliquer_parametre(Parametre::Accent(couleur), ctx),
            Interne::Style(style) => self.appliquer_parametre(Parametre::Style(style), ctx),
            Interne::Glyphes(glyphes) => self.appliquer_parametre(Parametre::Glyphes(glyphes), ctx),
            Interne::Taille(taille) => {
                self.appliquer_parametre(Parametre::TailleTuile(taille), ctx)
            }
            Interne::Statut(id, statut) => self.definir_statut(id, statut),
            Interne::BasculerTag(id, tag) => self.basculer_tag(id, &tag),
            Interne::BasculerTagSelection(tag) => self.basculer_tag_selection(&tag),
            Interne::SupprimerTag(tag) => self.dialogue = Some(Dialogue::SupprimerTag(tag)),
            Interne::ConfirmerSuppressionTag(tag) => self.confirmer_suppression_tag(&tag),
            Interne::RetirerImage(id, genre) => self.retirer_image(id, genre),
            Interne::Telecharger(id_sgdb) => self.demander_telechargement(id_sgdb, ctx),
            Interne::OuvrirSauvegardes => self.ouvrir_page_sauvegardes(),
            Interne::OuvrirPageMaj(url) => self.ouvrir_page_maj(&url),
            Interne::Restaurer(i) => self.demander_restauration(i),
            Interne::Selection(but, chemin) => self.appliquer_selection(but, chemin, ctx),
            Interne::Entrer(but, chemin) => self.entrer_dans_dossier(but, chemin),
            Interne::ToutCocher(valeur) => self.cocher_candidats(valeur),
            Interne::Principaux => self.cocher_candidats_principaux(),
            Interne::BasculerCandidat(i) => self.basculer_candidat(i),
            Interne::ImporterRevue => self.importer_candidats_revus(ctx),
            Interne::AnnulerRevue => self.revue = None,
            Interne::ConfirmerRetrait(id) => {
                self.dialogue = None;
                self.retirer(id);
            }
            Interne::ConfirmerSuppression(id, cible) => {
                self.dialogue = None;
                self.supprimer(id, cible, ctx);
            }
            Interne::ConfirmerIntrouvables => {
                self.dialogue = None;
                self.retirer_introuvables();
            }
            Interne::ConfirmerRestauration(chemin) => {
                self.dialogue = None;
                self.restaurer_sauvegarde(&chemin, ctx);
            }
            Interne::ImportFusion => {
                if let Some(Dialogue::Importer { config, images, .. }) = self.dialogue.take() {
                    self.lancer_import(*config, images, ModeImport::Fusion, ctx);
                }
            }
            Interne::ImportRemplacer => {
                if let Some(Dialogue::Importer { config, images, .. }) = self.dialogue.take() {
                    self.lancer_import(*config, images, ModeImport::Remplacement, ctx);
                }
            }
            Interne::ConfirmerImages(id_sgdb, genres) => {
                self.dialogue = None;
                self.lancer_telechargement(id_sgdb, genres, ctx);
            }
            Interne::FermerDialogue => self.dialogue = None,
            Interne::JouerTirage(id) => {
                self.dialogue = None;
                self.executer(Action::Lancer(id), ctx);
            }
            Interne::LancerQuandMeme(id) => {
                self.dialogue = None;
                self.executer(Action::LancerQuandMeme(id), ctx);
            }
            Interne::ReparerVoisins => self.deplacer_les_voisins(),
            Interne::IntrouvablesPlusTard => self.reporter_introuvables(),
            Interne::ModeBureau => self.basculer_mode_tv(ctx),
        }
    }

    /// Applique un réglage depuis le menu XMB ou la palette.
    pub(in crate::app) fn appliquer_parametre(&mut self, p: Parametre, ctx: &egui::Context) {
        match p {
            Parametre::Basculer(r) => self.basculer_reglage(r),
            Parametre::Accent(couleur) => self.definir_accent(couleur, ctx),
            Parametre::TailleTuile(t) => self.regler(|c| c.taille_tuile = t),
            Parametre::Style(s) => {
                self.regler(|c| c.style_plein_ecran = s);
                if self.tv.menu_ouvert() {
                    self.fermer_menu_grille();
                }
            }
            Parametre::Glyphes(g) => self.regler(|c| c.glyphes = g),
        }
    }

    /// Change un réglage et l'enregistre.
    fn regler(&mut self, modifier: impl FnOnce(&mut Config)) {
        modifier(&mut self.bib.config);
        self.sauver();
    }

    fn definir_accent(&mut self, couleur: Option<[u8; 3]>, ctx: &egui::Context) {
        self.bib.config.accent_perso = couleur;
        self.appliquer_theme(ctx);
        self.sauver();
    }

    fn definir_statut(&mut self, id: u64, statut: Statut) {
        self.bib.definir_statut(id, statut);
        self.sauver();
    }

    /// Ajoute le tag au jeu, ou le retire s'il l'avait déjà.
    fn basculer_tag(&mut self, id: u64, tag: &str) {
        if let Some(j) = self.bib.config.jeu_mut(id)
            && !j.ajouter_tag(tag)
        {
            j.retirer_tag(tag);
        }
        self.sauver();
    }

    fn confirmer_suppression_tag(&mut self, tag: &str) {
        self.dialogue = None;
        self.supprimer_tag_partout(tag);
        self.xmb
            .pile
            .retain(|n| !matches!(n.page, Page::OptionsTag(_)));
    }

    fn retirer_image(&mut self, id: u64, genre: Genre) {
        self.bib.changer_visuel(id, genre, None);
        self.icones.invalider_genre(id, genre);
        self.sauver();
    }

    fn ouvrir_page_sauvegardes(&mut self) {
        self.rafraichir_sauvegardes();
        self.xmb.ouvrir(Page::Sauvegardes);
    }

    pub(in crate::app) fn demander_restauration(&mut self, index: usize) {
        if let Some(s) = self.sauvegardes.get(index).cloned() {
            self.dialogue = Some(Dialogue::Restaurer(s));
        }
    }

    /// Ouvre le navigateur de fichiers sur le dernier dossier utilisé. Chaque
    /// dossier parent a sa page : Retour remonte, jusqu'à la liste des lecteurs.
    pub(super) fn ouvrir_navigateur(&mut self, but: But) {
        let depart = self.dossier_de_depart(&but);
        self.xmb.oublier_fichiers();
        self.xmb.ouvrir(Page::Fichiers(but.clone(), None));
        let mut parents: Vec<&Path> = depart
            .iter()
            .flat_map(|d| d.ancestors())
            .filter(|d| !d.as_os_str().is_empty())
            .collect();
        parents.reverse();
        for d in parents {
            self.xmb
                .ouvrir(Page::Fichiers(but.clone(), Some(d.to_path_buf())));
        }
    }

    /// Dossier du jeu à changer s'il est là, sinon le dernier utilisé pour
    /// cette sorte de fichiers. Le disque n'est pas interrogé : un dossier
    /// disparu s'ouvre vide, et Retour remonte.
    fn dossier_de_depart(&self, but: &But) -> Option<PathBuf> {
        if let But::Localiser(id)
        | But::SuiviProgramme(id)
        | But::SuiviDossier(id)
        | But::DossierTravail(id) = but
            && !self.bib.manquants.contains(id)
        {
            let exe = &self.bib.jeu(*id)?.exe;
            return exe.parent().map(Path::to_path_buf);
        }
        let retenu = self.xmb.derniers_dossiers.get(but.sorte()).cloned();
        let pour_des_jeux = matches!(
            but,
            But::Ajouter | But::Scanner | But::Localiser(_) | But::Programme
        );
        retenu.or_else(|| {
            let scanne = self.bib.config.dernier_dossier_scan.clone();
            scanne.filter(|_| pour_des_jeux)
        })
    }

    pub(super) fn retenir_dossier(&mut self, but: &But, choisi: &Path) {
        let dossier = if but.cherche_un_dossier() {
            Some(choisi)
        } else {
            choisi.parent()
        };
        if let Some(d) = dossier {
            self.xmb
                .derniers_dossiers
                .insert(but.sorte(), d.to_path_buf());
        }
    }

    fn entrer_dans_dossier(&mut self, but: But, chemin: PathBuf) {
        self.xmb.oublier_fichiers();
        self.xmb.ouvrir(Page::Fichiers(but, Some(chemin)));
    }

    fn cocher_candidats(&mut self, valeur: bool) {
        if let Some(r) = &mut self.revue {
            scan::cocher_tout(&mut r.candidats, valeur);
        }
    }

    fn cocher_candidats_principaux(&mut self) {
        if let Some(r) = &mut self.revue {
            scan::cocher_principaux(&mut r.candidats);
        }
    }

    fn basculer_candidat(&mut self, index: usize) {
        if let Some(c) = self.revue.as_mut().and_then(|r| r.candidats.get_mut(index)) {
            c.coche = !c.coche;
        }
    }

    fn importer_candidats_revus(&mut self, ctx: &egui::Context) {
        let candidats = self.revue.take().map(|r| r.candidats).unwrap_or_default();
        self.importer_revue(candidats, ctx);
    }

    pub(super) fn appliquer_saisie(&mut self, saisie: Saisie, texte: String, ctx: &egui::Context) {
        match saisie {
            Saisie::Recherche => {
                self.recherche = texte.trim().to_string();
                // La page de résultats peut ne plus être au sommet de la pile
                // (options d'un jeu ouvertes depuis un résultat).
                let deja = self.xmb.pile.iter().any(|n| n.page == Page::Recherche);
                if self.recherche.is_empty() {
                    self.xmb.pile.retain(|n| n.page != Page::Recherche);
                } else if !deja {
                    self.xmb.ouvrir(Page::Recherche);
                } else if let Some(n) = self.xmb.pile.iter_mut().find(|n| n.page == Page::Recherche)
                {
                    // Nouveaux résultats : retour sur le premier.
                    n.focus = 0;
                }
                return;
            }
            Saisie::Renommer(id) => {
                self.bib.renommer(id, &texte);
            }
            Saisie::Notes(id) => self.bib.definir_notes(id, &texte),
            Saisie::Arguments(id) => self.bib.definir_arguments(id, &texte),
            Saisie::Info(id, champ) => {
                if let Err(raison) = self.bib.definir_info(id, champ, &texte) {
                    self.notifier_erreur(raison);
                    return;
                }
            }
            Saisie::TempsDeJeu(id) => {
                self.corriger_temps(id, &texte);
                return;
            }
            Saisie::NouveauTag(id) => {
                if let Some(j) = self.bib.config.jeu_mut(id) {
                    j.ajouter_tag(&texte);
                }
            }
            Saisie::NouveauTagSelection => {
                let groupe = self.groupe();
                self.bib.ajouter_tag_groupe(&groupe, &texte);
            }
            Saisie::RenommerTag(ancien) => {
                self.renommer_tag_partout(&ancien, &texte);
                self.xmb.pile.pop();
            }
            Saisie::CleApi => {
                self.cle_sgdb = texte;
                self.enregistrer_cle();
                return;
            }
            Saisie::RechercheImages(_) => {
                if let Some(e) = &mut self.edition_visuels {
                    e.definir_recherche(texte);
                }
                self.lancer_recherche(ctx);
                return;
            }
            Saisie::NomCandidat(i) => {
                if let Some(c) = self.revue.as_mut().and_then(|r| r.candidats.get_mut(i)) {
                    c.nom = texte;
                }
                return;
            }
            Saisie::Accent => match analyser_couleur(&texte) {
                Some(c) => {
                    self.bib.config.accent_perso = Some(c);
                    self.appliquer_theme(ctx);
                }
                None => {
                    self.notifier_erreur(
                        "Couleur invalide\u{a0}: six chiffres hexadécimaux attendus.",
                    );
                    return;
                }
            },
        }
        self.sauver();
    }
}
