//! Messages brefs au bas de la fenêtre : informations, erreurs, erreurs à fermer.

use super::*;

pub(super) struct Notification {
    pub(super) texte: String,
    pub(super) erreur: bool,
    /// Reste affichée, avec un bouton pour la fermer : réservée aux erreurs
    /// après lesquelles l'utilisateur doit agir (bibliothèque non enregistrée).
    pub(super) persistante: bool,
    pub(super) depuis: Instant,
    /// Bouton proposé à côté du message : son libellé et ce qu'il déclenche.
    pub(super) bouton: Option<(&'static str, Action)>,
}

impl Notification {
    pub(super) fn expiree(&self) -> bool {
        !self.persistante && self.depuis.elapsed() > self.duree()
    }

    fn duree(&self) -> Duration {
        if self.bouton.is_some() {
            theme::DUREE_NOTIFICATION_ACTION
        } else {
            theme::DUREE_NOTIFICATION
        }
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
            bouton: None,
        });
    }

    /// Information accompagnée d'un bouton, par exemple pour revenir en arrière.
    /// Au menu XMB, où rien ne se vise à la souris, le message dit plutôt où
    /// trouver la même commande : la page Bibliothèque la propose.
    pub(super) fn notifier_avec_bouton(
        &mut self,
        texte: impl Into<String>,
        libelle: &'static str,
        action: Action,
    ) {
        if self.erreur_du_tour || self.notification_persistante() {
            return;
        }
        if self.mode_tv && self.style_xmb() {
            self.notifier(format!(
                "{} {libelle}\u{a0}: Paramètres, Bibliothèque.",
                texte.into()
            ));
            return;
        }
        self.notifier(texte);
        if let Some(n) = &mut self.notification {
            n.bouton = Some((libelle, action));
        }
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
            bouton: None,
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
            bouton: None,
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
            bouton: None,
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
            ctx.request_repaint_after(n.duree().saturating_sub(n.depuis.elapsed()));
        }
        let mut fermer = false;
        let mut action = None;

        let fermeture = if self.mode_tv {
            let valider = crate::manette::noms_boutons(self.famille_glyphes()).valider;
            format!("Fermer ({valider})")
        } else {
            "Fermer".to_string()
        };
        let panneau_bas = self.tv.hauteur_bas;
        let marge = marge_basse_notification(self.mode_tv, self.style_xmb(), panneau_bas);
        egui::Area::new(egui::Id::unique("notification"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -marge])
            .order(egui::Order::Foreground)
            .interactable(n.persistante || n.bouton.is_some())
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
                    .corner_radius(CornerRadius::same(theme::RAYON_NOTIFICATION))
                    .inner_margin(egui::Margin::symmetric(
                        theme::MARGE_INTERIEURE_NOTIFICATION[0],
                        theme::MARGE_INTERIEURE_NOTIFICATION[1],
                    ))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(crate::langue::tr(&n.texte)).color(if n.erreur {
                                p.danger
                            } else {
                                p.fg
                            }),
                        );
                        if n.persistante {
                            fermer = ui.button(fermeture.as_str()).clicked();
                        }
                        if let Some((libelle, a)) = &n.bouton
                            && ui.button(crate::langue::tr(libelle)).clicked()
                        {
                            action = Some(a.clone());
                        }
                    });
            });
        if fermer || action.is_some() {
            self.notification = None;
        }
        if let Some(action) = action {
            self.executer(action, ctx);
        }
    }
}

/// Distance entre le bas de l'écran et la notification. En plein écran elle se
/// pose au-dessus de ce qui occupe le bas : la barre d'aide du XMB, ou le
/// panneau de détails de la Grille (`panneau_bas`).
pub(super) fn marge_basse_notification(mode_tv: bool, xmb: bool, panneau_bas: f32) -> f32 {
    const MARGE: f32 = theme::MARGE_NOTIFICATION;
    match (mode_tv, xmb) {
        (false, _) => MARGE,
        (true, true) => MARGE + xmb::HAUTEUR_BARRE_AIDE,
        (true, false) => MARGE + panneau_bas,
    }
}
