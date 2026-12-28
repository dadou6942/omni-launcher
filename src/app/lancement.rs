//! Lancer un jeu, suivre sa partie et enregistrer son temps de jeu.

use super::*;

impl App {
    /// Le jeu a été lancé d'ici et sa partie n'est pas terminée.
    pub(super) fn est_lance(&self, id: u64) -> bool {
        self.parties.iter().any(|p| p.id == id)
    }

    pub(super) fn lancer(&mut self, id: u64, ctx: &egui::Context) {
        // Un jeu vient de partir : une touche maintenue ne le relance pas.
        if self.reduire_a.is_some() {
            return;
        }
        if self.est_lance(id) {
            self.dialogue = Some(Dialogue::DejaLance(id));
            return;
        }
        self.lancer_sans_demander(id, ctx);
    }

    /// Lance le jeu qu'un raccourci ou une autre ouverture du launcher demande.
    pub(super) fn lancer_demande(&mut self, id: u64, ctx: &egui::Context) {
        if self.bib.jeu(id).is_none() {
            self.notifier_erreur("Ce raccourci mène à un jeu qui n'est plus dans la bibliothèque.");
            return;
        }
        self.lancer(id, ctx);
    }

    /// Lance les jeux que d'autres ouvertures du launcher ont confiés à celui-ci.
    pub(super) fn suivre_demandes(&mut self, ctx: &egui::Context) {
        let Some(reception) = &self.demandes else {
            return;
        };
        let ids: Vec<u64> = reception.try_iter().collect();
        for id in ids {
            self.lancer_demande(id, ctx);
        }
    }

    pub(super) fn lancer_sans_demander(&mut self, id: u64, ctx: &egui::Context) {
        if self.reduire_a.is_some() {
            return;
        }
        let suivi_existant = self.parties.iter().any(|p| p.id == id);
        match self.bib.lancer(id, suivi_existant) {
            Ok(lancement) => {
                self.sauver();
                self.notifier(format!("Lancement de «\u{a0}{}\u{a0}»…", lancement.nom));
                if !suivi_existant {
                    let (reception, dernier_vu) = partie::surveiller(lancement.cible, ctx.clone());
                    self.parties.push(PartieEnCours {
                        id,
                        nom: lancement.nom,
                        debut: None,
                        reception,
                        dernier_vu,
                        dernier_point: Instant::now(),
                    });
                }
                // Le launcher s'efface pendant la partie et revient à la fin.
                self.reduire_a = Some(Instant::now() + DELAI_REDUCTION);
                ctx.request_repaint_after(DELAI_REDUCTION);
            }
            Err(ErreurLancement::JeuInconnu) => {}
            Err(ErreurLancement::Introuvable) => self.dialogue = Some(Dialogue::Introuvable(id)),
            Err(ErreurLancement::Refus { nom, raison }) => {
                self.notifier_erreur(format!(
                    "Impossible de lancer «\u{a0}{nom}\u{a0}»\u{a0}: {raison}"
                ));
            }
        }
    }

    /// Relève les messages des parties en cours. Appelé même quand la
    /// fenêtre est réduite (voir [`eframe::App::logic`]).
    pub(super) fn suivre_parties(&mut self, ctx: &egui::Context) {
        if self.parties.is_empty() {
            return;
        }
        let mut terminees = Vec::new();
        let mut messages = Vec::new();
        for (i, p) in self.parties.iter_mut().enumerate() {
            loop {
                let m = match p.reception.try_recv() {
                    Ok(m) => m,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    // Le fil de surveillance s'est arrêté sans conclure (panique) :
                    // sans cela, la partie resterait « en cours » pour toujours.
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if !terminees.contains(&i) {
                            journal::erreur(
                                "Surveillance d'une partie",
                                format!(
                                    "le fil de «\u{a0}{}\u{a0}» s'est arrêté sans conclure",
                                    p.nom
                                ),
                            );
                            terminees.push(i);
                            messages.push((p.id, p.nom.clone(), None));
                        }
                        break;
                    }
                };
                match m {
                    MsgPartie::Debut(t) => {
                        p.debut = Some(t);
                        p.dernier_point = Instant::now();
                    }
                    MsgPartie::Fin { debut, fin } => {
                        terminees.push(i);
                        messages.push((p.id, p.nom.clone(), Some((debut, fin))));
                    }
                    MsgPartie::NonDetectee => {
                        terminees.push(i);
                        messages.push((p.id, p.nom.clone(), None));
                    }
                }
            }
        }
        self.enregistrer_points_de_controle(ctx);
        if terminees.is_empty() {
            return;
        }
        for i in terminees.into_iter().rev() {
            self.parties.remove(i);
        }

        // Une partie non détectée n'a rien mesuré : fermer aussitôt ferait
        // disparaître le message qui l'explique.
        let toutes_mesurees = messages.iter().all(|(_, _, mesure)| mesure.is_some());
        let fermer = self.bib.config.fermer_apres_lancement;
        for (id, nom, mesure) in messages {
            // Retour sur le jeu qui vient de se fermer, dans tous les modes.
            self.selection = Some(id);
            self.xmb.retrouver_jeu(id);
            self.tv.retrouver_jeu(id);
            match mesure {
                Some((debut, fin)) => {
                    let duree = fin.saturating_sub(debut);
                    if let Some(j) = self.bib.config.jeu_mut(id) {
                        j.mettre_a_jour_session(debut, duree);
                    }
                    self.sauver();
                    self.notifier(format!(
                        "Partie de «\u{a0}{nom}\u{a0}» terminée\u{a0}: {}.",
                        stats::duree(duree)
                    ));
                }
                None => self.notifier(format!(
                    "Le temps de jeu de «\u{a0}{nom}\u{a0}» n'a pas pu être mesuré (jeu non détecté).{}",
                    if fermer && !self.mode_tv {
                        " Le launcher reste ouvert."
                    } else {
                        ""
                    }
                )),
            }
        }

        if self.parties.is_empty() {
            self.reduire_a = None;
            // En plein écran, le launcher revient toujours sur le jeu.
            if fermer_apres_partie(fermer, self.mode_tv, toutes_mesurees) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
    }

    /// Toutes les [`POINT_DE_CONTROLE`], écrit le temps déjà joué de chaque partie
    /// en cours : une partie de quatre heures ne disparaît pas si le launcher
    /// plante avant sa fin.
    fn enregistrer_points_de_controle(&mut self, ctx: &egui::Context) {
        let fin = maintenant();
        let mut modifie = false;
        for p in &mut self.parties {
            let Some(debut) = p.debut else { continue };
            if p.dernier_point.elapsed() < POINT_DE_CONTROLE {
                continue;
            }
            p.dernier_point = Instant::now();
            if let Some(j) = self.bib.config.jeu_mut(p.id) {
                j.mettre_a_jour_session(debut, fin.saturating_sub(debut));
                modifie = true;
            }
        }
        if modifie {
            self.sauver();
        }
        // Le launcher est souvent réduit pendant une partie : sans réveil
        // programmé, rien ne le ferait repasser ici.
        ctx.request_repaint_after(POINT_DE_CONTROLE);
    }

    /// Enregistre le temps des parties encore en cours (fermeture du launcher),
    /// jusqu'au dernier relevé où le jeu tournait : le jeu a peut-être fini
    /// avant que la surveillance l'ait constaté.
    pub(super) fn enregistrer_parties_en_cours(&mut self) {
        let mut modifie = false;
        for p in std::mem::take(&mut self.parties) {
            if let Some(debut) = p.debut
                && let Some(j) = self.bib.config.jeu_mut(p.id)
            {
                let fin = p.dernier_vu.load(Ordering::Relaxed).max(debut);
                j.mettre_a_jour_session(debut, fin - debut);
                modifie = true;
            }
        }
        if modifie {
            let _ = journal::noter("Enregistrement à la fermeture", self.bib.sauver());
        }
    }
}

/// Le launcher se ferme à la fin d'une partie seulement si c'est demandé, au
/// bureau, et si le temps de jeu a bien été mesuré.
pub(super) fn fermer_apres_partie(demande: bool, mode_tv: bool, toutes_mesurees: bool) -> bool {
    demande && !mode_tv && toutes_mesurees
}
