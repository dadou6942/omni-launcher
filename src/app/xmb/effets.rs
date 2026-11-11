//! Effets des éléments du menu XMB : réglages, sélection de fichiers, actions internes et saisies.

use super::*;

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
                if let Page::ImagesJeu(id) = page {
                    self.ouvrir_visuels(id);
                }
                self.xmb.fichiers = None;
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
        match but {
            But::Ajouter => self.ajouter_exes(vec![chemin]),
            But::Scanner => self.lancer_scan(chemin, ctx),
            But::Localiser(id) => {
                self.dialogue = None;
                self.adopter_exe(id, chemin);
            }
            But::Icone(id) => self.adopter_icone(id, &chemin),
            But::Image(id, genre) => self.importer_visuel(id, genre, &chemin),
            But::Exporter => {
                let date = chrono::Local::now().format("%Y-%m-%d").to_string();
                self.exporter_vers(&chemin_export_libre(&chemin, &date));
            }
            But::Importer => self.lire_import(&chemin),
        }
    }

    pub(super) fn appliquer_interne(&mut self, i: Interne, ctx: &egui::Context) {
        match i {
            Interne::Reglage(r) => self.basculer_reglage(r),
            Interne::Accent(c) => {
                self.bib.config.accent_perso = c;
                self.appliquer_theme(ctx);
                self.sauver();
            }
            Interne::Style(s) => {
                self.bib.config.style_plein_ecran = s;
                self.sauver();
            }
            Interne::Glyphes(g) => {
                self.bib.config.glyphes = g;
                self.sauver();
            }
            Interne::Taille(t) => {
                self.bib.config.taille_tuile = t;
                self.sauver();
            }
            Interne::Statut(id, s) => {
                self.bib.definir_statut(id, s);
                self.sauver();
            }
            Interne::BasculerTag(id, t) => {
                if let Some(j) = self.bib.config.jeu_mut(id)
                    && !j.ajouter_tag(&t)
                {
                    j.retirer_tag(&t);
                }
                self.sauver();
            }
            Interne::SupprimerTag(t) => self.dialogue = Some(Dialogue::SupprimerTag(t)),
            Interne::ConfirmerSuppressionTag(t) => {
                self.dialogue = None;
                self.bib.config.supprimer_tag(&t);
                self.sauver();
                self.xmb
                    .pile
                    .retain(|n| !matches!(n.page, Page::OptionsTag(_)));
            }
            Interne::RetirerImage(id, genre) => {
                self.bib.changer_visuel(id, genre, None);
                self.icones.invalider_genre(id, genre);
                self.sauver();
            }
            Interne::Telecharger(id_sgdb) => self.lancer_telechargement(id_sgdb, ctx),
            Interne::OuvrirSauvegardes => {
                self.rafraichir_sauvegardes();
                self.xmb.ouvrir(Page::Sauvegardes);
            }
            Interne::OuvrirPageMaj(url) => self.ouvrir_page_maj(&url),
            Interne::Restaurer(i) => {
                if let Some(s) = self.sauvegardes.get(i).cloned() {
                    self.dialogue = Some(Dialogue::Restaurer(s));
                }
            }
            Interne::Selection(but, chemin) => self.appliquer_selection(but, chemin, ctx),
            Interne::Entrer(but, chemin) => {
                self.xmb.fichiers = None;
                self.xmb.ouvrir(Page::Fichiers(but, Some(chemin)));
            }
            Interne::ToutCocher(valeur) => {
                if let Some(r) = &mut self.revue {
                    r.candidats
                        .iter_mut()
                        .for_each(|c| c.coche = valeur && !c.doublon);
                }
            }
            Interne::Principaux => {
                if let Some(r) = &mut self.revue {
                    cocher_principaux(&mut r.candidats);
                }
            }
            Interne::BasculerCandidat(i) => {
                if let Some(c) = self.revue.as_mut().and_then(|r| r.candidats.get_mut(i)) {
                    c.coche = !c.coche;
                }
            }
            Interne::ImporterRevue => {
                let candidats = self.revue.take().map(|r| r.candidats).unwrap_or_default();
                self.importer_revue(candidats);
            }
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
                for id in self.bib.ids_introuvables() {
                    self.retirer(id);
                }
            }
            Interne::ConfirmerRestauration(chemin) => {
                self.dialogue = None;
                match sauvegarde::lire(&chemin) {
                    Ok(c) => {
                        self.remplacer_config(c, ctx);
                        self.notifier("Sauvegarde restaurée.");
                    }
                    Err(e) => self.notifier_erreur(e),
                }
            }
            Interne::ImportFusion => {
                if let Some(Dialogue::Importer { config, .. }) = self.dialogue.take() {
                    let n = self.bib.config.fusionner(*config);
                    self.sauver();
                    self.bib.verifier_manquants();
                    self.notifier(format!("{n} jeu(x) importé(s)."));
                }
            }
            Interne::ImportRemplacer => {
                if let Some(Dialogue::Importer { config, .. }) = self.dialogue.take() {
                    self.remplacer_config(*config, ctx);
                    self.notifier("Bibliothèque importée.");
                }
            }
            Interne::FermerDialogue => self.dialogue = None,
            Interne::ModeBureau => self.basculer_mode_tv(ctx),
        }
    }

    pub(super) fn appliquer_saisie(&mut self, saisie: Saisie, texte: String, ctx: &egui::Context) {
        match saisie {
            Saisie::Recherche => {
                self.recherche = texte.trim().to_string();
                let deja = matches!(
                    self.xmb.pile.last(),
                    Some(Niveau {
                        page: Page::Recherche,
                        ..
                    })
                );
                if self.recherche.is_empty() {
                    if deja {
                        self.xmb.pile.pop();
                    }
                } else if !deja {
                    self.xmb.ouvrir(Page::Recherche);
                }
                return;
            }
            Saisie::Renommer(id) => {
                self.bib.renommer(id, &texte);
            }
            Saisie::Notes(id) => self.bib.definir_notes(id, &texte),
            Saisie::Arguments(id) => self.bib.definir_arguments(id, &texte),
            Saisie::NouveauTag(id) => {
                if let Some(j) = self.bib.config.jeu_mut(id) {
                    j.ajouter_tag(&texte);
                }
            }
            Saisie::RenommerTag(ancien) => {
                self.bib.config.renommer_tag(&ancien, &texte);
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
                    self.notifier_erreur("Couleur invalide : six chiffres hexadécimaux attendus.");
                    return;
                }
            },
        }
        self.sauver();
    }
}
