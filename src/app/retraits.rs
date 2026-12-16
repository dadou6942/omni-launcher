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
        let mut retires = false;
        for id in self.bib.ids_introuvables() {
            if self.bib.retirer(id).is_some() {
                self.icones.invalider(id);
                retires = true;
            }
        }
        if retires {
            self.sauver();
        }
    }

    pub(super) fn retirer(&mut self, id: u64) {
        if self.bib.retirer(id).is_some() {
            self.icones.invalider(id);
            self.sauver();
        }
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
                    self.retirer(id);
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
