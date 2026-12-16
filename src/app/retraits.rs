//! Jeux retirés de la bibliothèque ou mis à la corbeille.

use super::*;

impl App {
    /// Demande confirmation avant de retirer les jeux dont l'exe a disparu.
    pub(super) fn demander_retrait_introuvables(&mut self) {
        let noms = self
            .bib
            .jeux_introuvables()
            .map(|j| j.nom.clone())
            .collect();
        self.dialogue = Some(Dialogue::RetirerIntrouvables { noms });
    }

    /// Retire tous les jeux introuvables, avec une seule écriture du fichier.
    pub(super) fn retirer_introuvables(&mut self) {
        self.retirer_jeux(self.bib.ids_introuvables());
    }

    pub(super) fn retirer(&mut self, id: u64) {
        self.retirer_jeux(vec![id]);
    }

    /// Retire des jeux et propose de revenir en arrière.
    fn retirer_jeux(&mut self, ids: Vec<u64>) {
        let retraits: Vec<bibliotheque::Retrait> = ids
            .into_iter()
            .filter_map(|id| {
                self.icones.invalider(id);
                self.bib.retirer(id)
            })
            .collect();
        let Some(dernier) = retraits.last() else {
            return;
        };
        let texte = match retraits.len() {
            1 => format!("«\u{a0}{}\u{a0}» retiré.", dernier.nom()),
            n => format!("{} retirés.", crate::texte::nb_jeux(n)),
        };
        self.oublier_retraits();
        self.retraits = retraits;
        self.sauver();
        // Sans souris, le bouton du message ne se vise pas : on dit où aller.
        if self.mode_tv && self.style_xmb() {
            self.notifier(format!(
                "{texte} Pour annuler\u{a0}: Paramètres, Bibliothèque."
            ));
        } else {
            self.notifier_avec_bouton(texte, "Annuler", Action::AnnulerRetrait);
        }
    }

    /// Remet les derniers jeux retirés, avec leurs images et leur temps de jeu.
    pub(super) fn annuler_retrait(&mut self) {
        if self.retraits.is_empty() {
            self.notifier("Aucun retrait à annuler.");
            return;
        }
        let n = self.bib.remettre(std::mem::take(&mut self.retraits));
        self.sauver();
        self.notifier(match n {
            0 => "Déjà dans la bibliothèque.".to_string(),
            n => format!(
                "{} {} dans la bibliothèque.",
                crate::texte::nb_jeux(n),
                "remis"
            ),
        });
    }

    /// Noms des jeux dont le retrait peut encore être annulé.
    pub(super) fn retraits_annulables(&self) -> Option<String> {
        match self.retraits.as_slice() {
            [] => None,
            [seul] => Some(seul.nom().to_string()),
            plusieurs => Some(crate::texte::nb_jeux(plusieurs.len())),
        }
    }

    /// Rend définitif le dernier retrait : ses images sont effacées.
    pub(super) fn oublier_retraits(&mut self) {
        self.bib
            .oublier_retraits(std::mem::take(&mut self.retraits));
    }

    pub(super) fn supprimer(&mut self, id: u64, cible: PathBuf, ctx: &egui::Context) {
        let nom = self.bib.jeu(id).map(|j| j.nom.clone()).unwrap_or_default();
        let message = format!("Suppression de «\u{a0}{nom}\u{a0}» en cours…");
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = platform::mettre_a_la_corbeille(&cible)
                .map(|_| format!("«\u{a0}{nom}\u{a0}» a été mis à la corbeille."))
                .map_err(|e| format!("Échec de la suppression de «\u{a0}{nom}\u{a0}»\u{a0}: {e}"));
            let _ = tx.send((id, r));
            ctx.request_repaint();
        });
        self.suppressions.push(rx);
        self.notifier(message);
    }

    pub(super) fn suivre_suppressions(&mut self) {
        let mut messages = Vec::new();
        self.suppressions.retain(|rx| match rx.try_recv() {
            Ok(m) => {
                messages.push(m);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for (id, resultat) in messages {
            match resultat {
                // Le jeu ne quitte la bibliothèque qu'une fois ses fichiers
                // partis : en cas d'échec, il reste là où il est sur le disque.
                Ok(texte) => {
                    // Les fichiers sont partis : rien à annuler ici, la corbeille
                    // de Windows s'en charge.
                    self.icones.invalider(id);
                    let retrait = self.bib.retirer(id);
                    self.bib.oublier_retraits(retrait.into_iter().collect());
                    self.sauver();
                    self.notifier(texte);
                }
                Err(texte) => {
                    journal::erreur("Mise à la corbeille", &texte);
                    self.notifier_erreur(texte);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    #[test]
    fn un_retrait_s_annule_avec_son_temps_de_jeu_et_ses_images() {
        let mut app = app_de_test("retrait_annule", config_de_reference());
        let image = app.bib.dossiers.jaquettes.join("neon.png");
        std::fs::write(&image, b"x").unwrap();
        app.bib.config.jeu_mut(1).unwrap().jaquette = Some("neon.png".into());
        app.retirer(1);
        assert!(app.bib.jeu(1).is_none());
        let bouton = app.notification.as_ref().and_then(|n| n.bouton.clone());
        let Some((libelle, action)) = bouton else {
            panic!("le message doit proposer d'annuler");
        };
        assert_eq!(libelle, "Annuler");
        app.executer(action, &egui::Context::default());
        let jeu = app.bib.jeu(1).expect("jeu remis");
        assert_eq!((jeu.temps_jeu, jeu.sessions.len()), (7200, 2));
        assert!(image.exists());
        assert!(app.retraits_annulables().is_none());
    }

    #[test]
    fn le_retrait_suivant_rend_le_precedent_definitif() {
        let mut app = app_de_test("retrait_suivant", config_de_reference());
        let image = app.bib.dossiers.jaquettes.join("neon.png");
        std::fs::write(&image, b"x").unwrap();
        app.bib.config.jeu_mut(1).unwrap().jaquette = Some("neon.png".into());
        app.retirer(1);
        app.retirer(2);
        assert!(!image.exists());
        assert_eq!(
            app.retraits_annulables().as_deref(),
            Some("aventure polaire")
        );
        app.annuler_retrait();
        assert!(app.bib.jeu(1).is_none() && app.bib.jeu(2).is_some());
    }

    #[test]
    fn le_retrait_des_introuvables_s_annule_d_un_bloc() {
        let mut app = app_de_test("retrait_bloc", config_de_reference());
        app.retirer_introuvables();
        assert!(app.bib.config.jeux.is_empty());
        app.annuler_retrait();
        let noms: Vec<&str> = app.bib.config.jeux.iter().map(|j| j.nom.as_str()).collect();
        assert_eq!(
            noms,
            [
                "Cité Néon",
                "aventure polaire",
                "Forêt Perdue",
                "Dernier Train"
            ]
        );
    }

    #[test]
    fn en_plein_ecran_xmb_le_message_dit_ou_annuler() {
        let mut app = app_de_test("retrait_xmb", config_de_reference());
        app.mode_tv = true;
        app.retirer(1);
        let n = app.notification.as_ref().unwrap();
        assert!(n.bouton.is_none());
        assert!(n.texte.contains("Paramètres, Bibliothèque"), "{}", n.texte);
    }
}
