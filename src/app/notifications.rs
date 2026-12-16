//! Messages brefs au bas de la fenêtre : informations, erreurs, erreurs à fermer.

use super::*;

pub(super) const DUREE_NOTIF: Duration = Duration::from_secs(4);

pub(super) struct Notification {
    pub(super) texte: String,
    pub(super) erreur: bool,
    /// Reste affichée, avec un bouton pour la fermer : réservée aux erreurs
    /// après lesquelles l'utilisateur doit agir (bibliothèque non enregistrée).
    pub(super) persistante: bool,
    pub(super) depuis: Instant,
}

impl Notification {
    pub(super) fn expiree(&self) -> bool {
        !self.persistante && self.depuis.elapsed() > DUREE_NOTIF
    }
}

impl App {
    pub(super) fn notifier(&mut self, texte: impl Into<String>) {
        // Une erreur signalée pendant cette image reste visible : sans cela,
        // « Jeu ajouté » recouvrirait aussitôt « Impossible d'enregistrer ».
        if self.erreur_du_tour || self.notification_persistante() {
            return;
        }
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), false));
        self.notification = Some(Notification {
            texte,
            erreur: false,
            persistante: false,
            depuis: Instant::now(),
        });
    }

    pub(super) fn notification_persistante(&self) -> bool {
        self.notification.as_ref().is_some_and(|n| n.persistante)
    }

    pub(super) fn notifier_erreur(&mut self, texte: impl Into<String>) {
        self.erreur_du_tour = true;
        if self.notification_persistante() {
            return;
        }
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), true));
        self.notification = Some(Notification {
            texte,
            erreur: true,
            persistante: false,
            depuis: Instant::now(),
        });
    }

    /// Erreur qui doit rester à l'écran jusqu'à ce que l'utilisateur la ferme.
    pub(super) fn notifier_erreur_persistante(&mut self, texte: impl Into<String>) {
        self.erreur_du_tour = true;
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), true));
        self.notification = Some(Notification {
            texte,
            erreur: true,
            persistante: true,
            depuis: Instant::now(),
        });
    }

    /// Remontre le dernier message, sans le compter comme un nouveau.
    pub(super) fn rejouer_dernier_message(&mut self) {
        let Some((texte, erreur)) = self.dernier_message.clone() else {
            return;
        };
        self.notification = Some(Notification {
            texte,
            erreur,
            persistante: false,
            depuis: Instant::now(),
        });
    }

    pub(super) fn afficher_notification(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.notification else { return };
        let p = theme::p();
        if n.expiree() {
            self.notification = None;
            return;
        }
        if !n.persistante {
            ctx.request_repaint_after(DUREE_NOTIF.saturating_sub(n.depuis.elapsed()));
        }
        let mut fermer = false;

        let panneau_bas = self.tv.hauteur_bas;
        let marge = marge_basse_notification(self.mode_tv, self.style_xmb(), panneau_bas);
        egui::Area::new(egui::Id::unique("notification"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -marge])
            .order(egui::Order::Foreground)
            .interactable(n.persistante)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.bg_menu)
                    .stroke(Stroke::new(
                        1.0,
                        if n.erreur {
                            p.danger
                        } else {
                            p.accent.linear_multiply(0.5)
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&n.texte).color(if n.erreur {
                            p.danger
                        } else {
                            p.fg
                        }));
                        if n.persistante {
                            fermer = ui.button("Fermer").clicked();
                        }
                    });
            });
        if fermer {
            self.notification = None;
        }
    }
}

/// Distance entre le bas de l'écran et la notification. En plein écran elle se
/// pose au-dessus de ce qui occupe le bas : la barre d'aide du XMB, ou le
/// panneau de détails de la Grille (`panneau_bas`).
pub(super) fn marge_basse_notification(mode_tv: bool, xmb: bool, panneau_bas: f32) -> f32 {
    const MARGE: f32 = 20.0;
    match (mode_tv, xmb) {
        (false, _) => MARGE,
        (true, true) => MARGE + xmb::HAUTEUR_BARRE_AIDE,
        (true, false) => MARGE + panneau_bas,
    }
}
