//! Vue Paramètres : affichage, apparence, bibliothèque, images, tags,
//! sauvegardes, mises à jour.

use super::*;

/// « 140 px », sans décimale : le curseur avance de 5 en 5.
fn texte_taille(valeur: f64) -> String {
    format!("{} px", valeur.round() as i32)
}

/// Valeur tapée dans le curseur, avec ou sans « px ».
fn lire_taille(texte: &str) -> Option<f64> {
    texte.trim().trim_end_matches("px").trim().parse().ok()
}

#[cfg(test)]
#[test]
fn la_taille_des_tuiles_s_affiche_en_nombre_entier() {
    assert_eq!(texte_taille(140.0), "140 px");
    assert_eq!(texte_taille(139.99999), "140 px");
    assert_eq!(lire_taille("150 px"), Some(150.0));
    assert_eq!(lire_taille(" 120 "), Some(120.0));
    assert_eq!(lire_taille("abc"), None);
}

impl App {
    pub(super) fn parametres(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(theme::LARGEUR_PARAMETRES);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Paramètres")
                            .size(theme::POLICE_VUE)
                            .family(theme::gras()),
                    );
                    ui.add_space(24.0);

                    carte(ui, "Affichage", |ui| self.carte_affichage(ui));

                    carte(ui, "Apparence", |ui| self.carte_apparence(ui, &ctx));

                    carte(ui, "Plein écran et manette", |ui| {
                        self.carte_plein_ecran(ui)
                    });

                    carte(ui, "Bibliothèque", |ui| self.carte_bibliotheque(ui, &ctx));

                    carte(ui, "Jaquettes et bannières", |ui| {
                        self.carte_visuels(ui, &ctx)
                    });

                    carte(ui, "Collections", |ui| self.carte_tags(ui));

                    carte(ui, "Sauvegardes", |ui| self.carte_sauvegardes(ui));

                    carte(ui, "Mises à jour", |ui| self.carte_maj(ui, &ctx));

                    carte(ui, "Raccourcis clavier", palette::tableau_raccourcis);

                    carte(ui, "Données", |ui| self.carte_donnees(ui));

                    carte(ui, "Astuces", carte_astuces);
                });
            });
    }

    fn carte_affichage(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 260.0;
            ui.label("Taille des tuiles");
            let r = ui.add(
                egui::Slider::new(
                    &mut self.bib.config.taille_tuile,
                    TAILLE_TUILE_MIN..=TAILLE_TUILE_MAX,
                )
                .step_by(5.0)
                .custom_formatter(|v, _| texte_taille(v))
                .custom_parser(lire_taille),
            );
            if r.changed() {
                self.sauvegarde_differee = true;
            }
        });
        if ui
            .checkbox(
                &mut self.bib.config.afficher_recents,
                "Afficher la bannière «\u{a0}Reprendre\u{a0}»",
            )
            .changed()
        {
            self.sauver();
        }
        if ui
            .checkbox(
                &mut self.bib.config.fermer_apres_lancement,
                "Fermer le launcher à la fin de la partie",
            )
            .changed()
        {
            self.sauver();
        }
        ui.label(
            RichText::new(
                "Pendant une partie, le launcher se réduit pour mesurer le temps de jeu. \
                 Décochez pour qu'il réapparaisse à la fin.",
            )
            .small()
            .color(p.fg_muted),
        );
    }

    fn carte_bibliotheque(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = theme::p();
        let favoris = self.bib.config.jeux.iter().filter(|j| j.favori).count();
        ui.label(format!(
            "{}, dont {}.",
            crate::texte::nb_jeux(self.bib.config.jeux.len()),
            crate::texte::compte(favoris, "favori", "favoris")
        ));
        let dossiers = self.bib.dossiers_de_jeux();
        if !dossiers.is_empty() {
            ui.label(RichText::new("Dossiers de jeux\u{a0}:").color(p.fg_muted));
        }
        for d in &dossiers {
            ui.horizontal(|ui| {
                ui.label(d.display().to_string());
                let oublier = ui
                    .small_button("Oublier")
                    .on_hover_text("Ne plus le rescanner. Ses jeux restent dans la bibliothèque.");
                if oublier.clicked() {
                    self.executer(Action::OublierDossier(d.clone()), ctx);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.scan.is_none(),
                    egui::Button::new("🗁  Scanner un dossier…"),
                )
                .clicked()
            {
                self.choisir_dossier_scan(ctx);
            }
            let avec_programme = egui::Button::new("＋  Avec un programme…");
            if ui
                .add(avec_programme)
                .on_hover_text("Un émulateur ou un autre lanceur ouvre chaque jeu : choisissez le programme, puis les fichiers")
                .clicked()
            {
                self.executer(Action::AjouterAvecProgramme, ctx);
            }
            if !dossiers.is_empty()
                && ui
                    .add_enabled(self.scan.is_none(), egui::Button::new("🔄  Rescanner"))
                    .on_hover_text("Ajoute les jeux installés depuis le dernier scan")
                    .clicked()
            {
                self.executer(Action::Rescanner, ctx);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("🎲  Jeu au hasard")
                .on_hover_text("Propose un jeu parmi ceux de la liste affichée")
                .clicked()
            {
                self.executer(Action::JeuAuHasard, ctx);
            }
            if ui.button("Vérifier les jeux introuvables").clicked() {
                self.verifier_introuvables();
            }
            let n = self.bib.manquants.len();
            if ui
                .add_enabled(
                    n > 0,
                    egui::Button::new(format!("Retirer les introuvables ({n})")),
                )
                .clicked()
            {
                self.demander_retrait_introuvables();
            }
        });
    }

    fn carte_donnees(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        ui.label(
            RichText::new(
                "Paramètres et bibliothèque, icônes personnalisées, sauvegardes et cache\u{a0}:",
            )
            .color(p.fg_muted),
        );
        ui.label(
            RichText::new(self.bib.dossiers.racine.display().to_string())
                .color(p.accent)
                .strong(),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("🗁  Ouvrir le dossier").clicked() {
                self.ouvrir_dossier(self.bib.dossiers.racine.clone());
            }
            if ui.button("Vider le cache d'icônes").clicked() {
                self.vider_cache();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("📄  Ouvrir le journal").clicked() {
                self.ouvrir_journal();
            }
            if ui.button("📋  Copier le rapport").clicked() {
                self.copier_rapport(ui.ctx());
            }
            if ui.button("🔁  Rejouer le dernier message").clicked() {
                self.rejouer_dernier_message();
            }
        });
    }

    fn carte_apparence(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = theme::p();
        ui.label("Thème");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
            for t in theme::TOUS {
                if apercu_theme(ui, t, self.bib.config.theme == t).clicked()
                    && self.bib.config.theme != t
                {
                    self.bib.config.theme = t;
                    // Un nouveau thème vient avec sa propre couleur d'accent.
                    self.bib.config.accent_perso = None;
                    self.appliquer_theme(ctx);
                    self.sauver();
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Taille de l'interface");
            let avant = self.bib.config.echelle;
            for e in crate::config::Echelle::TOUTES {
                ui.selectable_value(&mut self.bib.config.echelle, e, e.libelle());
            }
            if avant != self.bib.config.echelle {
                self.sauver();
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(crate::langue::tr("Langue"));
            for langue in crate::config::Langue::TOUTES {
                let choisie = self.bib.config.langue == langue;
                if ui.selectable_label(choisie, langue.nom()).clicked() && !choisie {
                    self.executer(Action::ChangerLangue(langue), ctx);
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Couleur d'accent");
            let affiche = [p.accent.r(), p.accent.g(), p.accent.b()];
            // La couleur choisie, pas celle affichée : le sélecteur sauterait de
            // l'une à l'autre pendant qu'on le fait glisser.
            let mut couleur = self.bib.config.accent_perso.unwrap_or(affiche);
            let ajustee = couleur != affiche;
            if egui::color_picker::color_edit_button_srgb(ui, &mut couleur).changed() {
                self.bib.config.accent_perso = Some(couleur);
                self.appliquer_theme(ctx);
                self.sauvegarde_differee = true;
            }
            if self.bib.config.accent_perso.is_some() && ui.button("Couleur du thème").clicked() {
                self.bib.config.accent_perso = None;
                self.appliquer_theme(ctx);
                self.sauver();
            }
            if ajustee {
                let sens = if p.clair { "Assombrie" } else { "Éclaircie" };
                let note = format!("{sens} pour rester lisible sur ce thème");
                ui.label(RichText::new(note).small().color(p.fg_muted));
            }
        });
    }

    fn carte_plein_ecran(&mut self, ui: &mut egui::Ui) {
        use crate::config::{Glyphes, StylePleinEcran};
        let avant = (self.bib.config.style_plein_ecran, self.bib.config.glyphes);
        let c = &mut self.bib.config;
        ui.horizontal(|ui| {
            ui.label("Style");
            ui.selectable_value(&mut c.style_plein_ecran, StylePleinEcran::Xmb, "Menu XMB");
            ui.selectable_value(&mut c.style_plein_ecran, StylePleinEcran::Grille, "Grille");
        });
        ui.horizontal(|ui| {
            ui.label("Boutons affichés");
            ui.selectable_value(&mut c.glyphes, Glyphes::Auto, "Automatique");
            ui.selectable_value(&mut c.glyphes, Glyphes::Xbox, "Xbox");
            ui.selectable_value(&mut c.glyphes, Glyphes::PlayStation, "PlayStation");
        });
        let mut change = avant != (c.style_plein_ecran, c.glyphes);
        for (champ, libelle) in [
            (
                &mut c.fond_anime,
                "Fond animé (à désactiver si la machine est lente)",
            ),
            (&mut c.sons, "Sons de navigation"),
            (&mut c.demarrer_plein_ecran, "Démarrer en plein écran"),
            (
                &mut c.bascule_manette,
                "Passer en plein écran quand une manette est branchée",
            ),
        ] {
            change |= ui.checkbox(champ, libelle).changed();
        }
        if change {
            self.sauver();
        }
    }

    fn carte_tags(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        let tags = self.bib.config.tags();
        if tags.is_empty() {
            ui.label(
                RichText::new("Aucune collection. Clic droit sur un jeu ➔ Collections… pour en créer (ex. Coop, Rétro, À finir).")
                    .color(p.fg_muted),
            );
            return;
        }
        ui.label(
            RichText::new(
                "Les collections servent à filtrer la bibliothèque et le mode plein écran.",
            )
            .color(p.fg_muted),
        );
        for (tag, n) in tags {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&tag).strong());
                ui.label(RichText::new(crate::texte::nb_jeux(n)).color(p.fg_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(RichText::new("Supprimer").color(p.danger))
                        .clicked()
                    {
                        self.dialogue = Some(Dialogue::SupprimerTag(tag.clone()));
                    }
                    if ui.button("Renommer").clicked() {
                        self.dialogue = Some(Dialogue::RenommerTag {
                            texte: tag.clone(),
                            ancien: tag.clone(),
                        });
                    }
                });
            });
        }
    }

    fn carte_sauvegardes(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        ui.label(
            RichText::new(format!(
                "Une copie automatique est faite chaque jour au démarrage\u{a0}; les {} plus récentes sont conservées.",
                sauvegarde::SAUVEGARDES_MAX
            ))
            .color(p.fg_muted),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("⬆  Exporter la bibliothèque…").clicked() {
                self.executer(Action::Exporter, ui.ctx());
            }
            if ui.button("⬇  Importer…").clicked() {
                self.executer(Action::Importer, ui.ctx());
            }
            if ui.button("🗁  Ouvrir le dossier").clicked() {
                self.ouvrir_dossier(self.bib.dossiers.sauvegardes.clone());
            }
        });
        ui.add_space(6.0);
        if self.sauvegardes.is_empty() {
            let texte = if self.sauvegardes_en_cours_de_lecture() {
                "Lecture des sauvegardes…"
            } else {
                "Aucune sauvegarde pour l'instant."
            };
            ui.label(RichText::new(texte).italics().color(p.fg_muted));
            return;
        }
        let mut restaurer = None;
        for info in &self.sauvegardes {
            ui.horizontal(|ui| {
                ui.label(sauvegarde::libelle_date(info.date));
                let detail = match info.nb_jeux {
                    Some(n) => crate::texte::nb_jeux(n),
                    None => "fichier illisible".into(),
                };
                ui.label(RichText::new(detail).color(p.fg_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(info.nb_jeux.is_some(), egui::Button::new("Restaurer"))
                        .clicked()
                    {
                        restaurer = Some(info.clone());
                    }
                });
            });
        }
        if let Some(info) = restaurer {
            self.dialogue = Some(Dialogue::Restaurer(info));
        }
    }
}

/// Vignette cliquable montrant les couleurs d'un thème.
fn apercu_theme(ui: &mut egui::Ui, t: crate::config::Theme, actif: bool) -> egui::Response {
    let pal = theme::palette_de(t);
    let courant = theme::p();
    let (rect, reponse) = ui.allocate_exact_size(Vec2::new(118.0, 70.0), Sense::click());
    let peintre = ui.painter();
    peintre.rect_filled(rect, CornerRadius::same(8), pal.bg_main);
    let contour = if actif {
        Stroke::new(2.5, courant.accent)
    } else if reponse.hovered() {
        Stroke::new(1.5, courant.fg_muted)
    } else {
        Stroke::new(1.0, courant.bordure)
    };
    peintre.rect_stroke(
        rect,
        CornerRadius::same(8),
        contour,
        egui::StrokeKind::Inside,
    );

    // Une « tuile » et un bouton miniatures.
    let tuile = egui::Rect::from_min_size(rect.min + Vec2::new(10.0, 10.0), Vec2::new(26.0, 26.0));
    peintre.rect_filled(tuile, CornerRadius::same(5), pal.bg_btn);
    let bouton = egui::Rect::from_min_size(rect.min + Vec2::new(44.0, 16.0), Vec2::new(36.0, 14.0));
    peintre.rect_filled(bouton, CornerRadius::same(7), pal.accent);
    peintre.circle_filled(rect.min + Vec2::new(96.0, 23.0), 6.0, pal.fg_muted);
    peintre.text(
        rect.left_bottom() + Vec2::new(10.0, -10.0),
        Align2::LEFT_BOTTOM,
        theme::nom(t),
        FontId::new(theme::POLICE_LEGENDE, theme::gras()),
        pal.fg,
    );
    reponse.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn carte_astuces(ui: &mut egui::Ui) {
    let p = theme::p();
    for (titre, detail) in crate::astuces::ASTUCES {
        ui.label(RichText::new(format!("•  {titre}\u{a0}: {detail}.")).color(p.fg_muted));
    }
}
