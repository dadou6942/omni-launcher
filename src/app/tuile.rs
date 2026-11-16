//! Tuile d'un jeu : icône ou jaquette, titre, menu contextuel et infobulle.

use super::*;

impl App {
    /// Dessine l'icône d'un jeu (ou son initiale tant qu'elle n'est pas prête).
    pub(super) fn dessiner_icone(
        &mut self,
        ui: &egui::Ui,
        jeu: &Jeu,
        zone: egui::Rect,
        manquant: bool,
    ) {
        let p = theme::p();
        let cote = zone.width();
        let peintre = ui.painter_at(zone.expand(2.0));
        match self
            .icones
            .texture(jeu.id, &jeu.exe, jeu.icone_perso.as_deref())
        {
            Some(t) => {
                let ts = t.size_vec2();
                let echelle = (cote / ts.x).min(cote / ts.y);
                let r = egui::Rect::from_center_size(zone.center(), ts * echelle);
                let mut img = egui::Image::new(&t).corner_radius(CornerRadius::same(8));
                if manquant {
                    img = img.tint(Color32::from_gray(90));
                }
                img.paint_at(ui, r);
            }
            None => {
                peintre.rect_filled(
                    zone.shrink(6.0),
                    CornerRadius::same(theme::RAYON_L),
                    p.bg_btn,
                );
                peintre.rect_stroke(
                    zone.shrink(6.0),
                    CornerRadius::same(theme::RAYON_L),
                    Stroke::new(1.5, p.bordure),
                    egui::StrokeKind::Inside,
                );
                let initiale = jeu
                    .nom
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
                peintre.text(
                    zone.center(),
                    Align2::CENTER_CENTER,
                    initiale,
                    FontId::new(cote * 0.42, theme::gras()),
                    p.fg_muted,
                );
            }
        }
        if manquant && cote >= TAILLE_TUILE_MIN {
            peintre.text(
                zone.center_bottom() - Vec2::new(0.0, 8.0),
                Align2::CENTER_BOTTOM,
                "Introuvable",
                FontId::new(theme::POLICE_LEGENDE, theme::gras()),
                p.danger,
            );
        }
    }

    /// Dessine la jaquette d'un jeu, ou à défaut son icône sur une carte.
    pub(super) fn dessiner_jaquette(
        &mut self,
        ui: &egui::Ui,
        jeu: &Jeu,
        zone: egui::Rect,
        manquant: bool,
    ) {
        let texture = jeu
            .jaquette
            .as_deref()
            .and_then(|f| self.icones.visuel(jeu.id, Genre::Jaquette, f));
        self.dessiner_couverture(ui, jeu, zone, manquant, texture);
    }

    pub(super) fn dessiner_couverture(
        &mut self,
        ui: &egui::Ui,
        jeu: &Jeu,
        zone: egui::Rect,
        manquant: bool,
        texture: Option<egui::TextureHandle>,
    ) {
        let p = theme::p();
        let arrondi = CornerRadius::same(theme::RAYON_M);
        match texture {
            Some(t) => {
                let uv = icons::uv_couvrir(t.size_vec2(), zone.size());
                let mut img = egui::Image::new(&t).uv(uv).corner_radius(arrondi);
                if manquant {
                    img = img.tint(Color32::from_gray(90));
                }
                img.paint_at(ui, zone);
                if manquant {
                    ui.painter().text(
                        zone.center_bottom() - Vec2::new(0.0, 8.0),
                        Align2::CENTER_BOTTOM,
                        "Introuvable",
                        FontId::new(theme::POLICE_LEGENDE, theme::gras()),
                        p.danger,
                    );
                }
            }
            None => {
                ui.painter().rect_filled(zone, arrondi, p.bg_btn);
                let icone =
                    egui::Rect::from_center_size(zone.center(), Vec2::splat(zone.width() * 0.62));
                self.dessiner_icone(ui, jeu, icone, manquant);
            }
        }
    }

    /// Champ de saisie du renommage en cours.
    pub(super) fn champ_renommage(
        &mut self,
        ui: &mut egui::Ui,
        zone: egui::Rect,
        alignement: Align2,
        actions: &mut Vec<Action>,
    ) {
        let Some(r) = self.renommage.as_mut() else {
            return;
        };
        let id = r.id;
        let edit = ui.put(
            zone,
            egui::TextEdit::singleline(&mut r.texte)
                .align(alignement)
                .font(FontId::new(theme::POLICE_LISTE, theme::gras())),
        );
        if r.premiere_frame {
            edit.request_focus();
            if let Some(mut etat) = egui::TextEdit::load_state(ui.ctx(), edit.id) {
                etat.cursor
                    .set_char_range(Some(egui::text::CCursorRange::select_all_str(&r.texte)));
                etat.store(ui.ctx(), edit.id);
            }
            r.premiere_frame = false;
        } else if edit.lost_focus() {
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                actions.push(Action::Renommer(id, r.texte.clone()));
            }
            self.renommage = None;
        }
    }

    pub(super) fn tuile(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        taille: Vec2,
        actions: &mut Vec<Action>,
    ) {
        let p = theme::p();
        let manquant = self.bib.manquants.contains(&id);
        let cote = taille.x - contenu::MARGE_TUILE.x;

        let (rect, reponse) = ui.allocate_exact_size(taille, Sense::click());
        if !ui.is_rect_visible(rect) {
            return; // Tuile hors écran : rien à dessiner ni à charger.
        }
        let Some(jeu) = self.bib.jeu(id).cloned() else {
            return;
        };
        let survol = reponse.hovered() || reponse.context_menu_opened();
        let peintre = ui.painter_at(rect.expand(2.0));

        let arrondi = CornerRadius::same(theme::RAYON_M);
        if self.selection == Some(id) {
            peintre.rect_filled(rect, arrondi, p.accent.gamma_multiply(0.14));
        } else {
            let survol_anime = ui.ctx().animate_bool_with_time(
                reponse.id.with("survol"),
                survol,
                theme::DUREE_RAPIDE,
            );
            if survol_anime > 0.0 {
                peintre.rect_filled(rect, arrondi, p.bg_tuile_hover.gamma_multiply(survol_anime));
            }
        }

        let zone_icone = egui::Rect::from_min_size(
            rect.min + Vec2::new(12.0, 10.0),
            Vec2::new(cote, taille.y - contenu::MARGE_TUILE.y),
        );
        if self.bib.config.affichage == Affichage::Jaquettes {
            self.dessiner_jaquette(ui, &jeu, zone_icone, manquant);
        } else {
            self.dessiner_icone(ui, &jeu, zone_icone, manquant);
        }
        marquer_statut(
            &peintre,
            zone_icone.left_top() + Vec2::splat(10.0),
            jeu.statut,
        );

        // Nom (ou champ de renommage)
        let zone_nom = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 4.0, zone_icone.bottom() + 6.0),
            egui::pos2(rect.right() - 4.0, rect.bottom()),
        );

        let en_renommage = self.renommage.as_ref().is_some_and(|r| r.id == id);
        if en_renommage {
            let zone = egui::Rect::from_min_size(zone_nom.min, Vec2::new(zone_nom.width(), 28.0));
            self.champ_renommage(ui, zone, Align2::CENTER_CENTER, actions);
        } else {
            let mut job = egui::text::LayoutJob::simple(
                jeu.nom.clone(),
                FontId::new(theme::POLICE_LISTE, theme::gras()),
                if manquant { p.fg_muted } else { p.fg },
                zone_nom.width(),
            );
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            job.wrap.break_anywhere = false;
            job.wrap.overflow_character = Some('…');
            let galley = ui.painter().layout_job(job);
            peintre.galley(
                egui::pos2(zone_nom.center().x, zone_nom.top()),
                galley,
                p.fg,
            );
        }

        interactions_jeu(reponse, &jeu, actions);
    }
}

/// « 12 h 30 de jeu · 23 lancements · joué hier »
pub(super) fn resume_jeu(jeu: &Jeu) -> String {
    let mut parties = vec![if jeu.temps_jeu > 0 {
        format!("{} de jeu", stats::duree(jeu.temps_jeu))
    } else {
        "Pas encore de temps de jeu".to_string()
    }];
    match jeu.nb_lancements {
        0 => {}
        1 => parties.push("1 lancement".into()),
        n => parties.push(format!("{n} lancements")),
    }
    if let Some(t) = jeu.dernier_lancement {
        parties.push(format!("joué {}", stats::il_y_a(t, maintenant())));
    }
    parties.join(" · ")
}

pub(super) fn couleur_statut(statut: Statut) -> Color32 {
    let p = theme::p();
    match statut {
        Statut::Aucun | Statut::AJouer => p.fg_muted,
        Statut::EnCours => p.accent,
        Statut::Termine => Color32::from_rgb(80, 190, 120),
        Statut::Abandonne => p.danger,
    }
}

/// Pastille de couleur sur une tuile, si le jeu a un statut.
pub(super) fn marquer_statut(peintre: &egui::Painter, centre: egui::Pos2, statut: Statut) {
    if statut != Statut::Aucun {
        let contour = Stroke::new(2.0, theme::p().bg_main);
        peintre.circle(centre, 6.0, couleur_statut(statut), contour);
    }
}

/// Couleur rendue partiellement transparente.
pub(super) fn voile(couleur: Color32, opacite: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(couleur.r(), couleur.g(), couleur.b(), opacite)
}

/// Les notes sur une seule ligne, coupées si elles sont longues.
pub(super) fn apercu_notes(notes: &str) -> String {
    let ligne = notes.split_whitespace().collect::<Vec<_>>().join(" ");
    if ligne.chars().count() <= APERCU_NOTES_MAX {
        return ligne;
    }
    let debut: String = ligne.chars().take(APERCU_NOTES_MAX).collect();
    format!("{}…", debut.trim_end())
}

pub(super) fn infobulle_jeu(ui: &mut egui::Ui, jeu: &Jeu) {
    let p = theme::p();
    ui.label(RichText::new(resume_jeu(jeu)).small());
    if jeu.statut != Statut::Aucun {
        ui.label(
            RichText::new(jeu.statut.libelle())
                .small()
                .color(couleur_statut(jeu.statut)),
        );
    }
    if !jeu.tags.is_empty() {
        ui.label(RichText::new(format!("🏷 {}", jeu.tags.join(", "))).small());
    }
    if !jeu.notes.is_empty() {
        ui.label(RichText::new(format!("📝 {}", apercu_notes(&jeu.notes))).small());
    }
    ui.label(
        RichText::new(jeu.exe.display().to_string())
            .small()
            .color(p.fg_muted),
    );
}

/// Entrées de modification d'un jeu, communes au menu et au panneau de détail.
pub(super) fn entrees_modifier(ui: &mut egui::Ui, jeu: &Jeu, actions: &mut Vec<Action>) {
    let id = jeu.id;
    let mut entree = |ui: &mut egui::Ui, libelle: &str, action: Action| {
        if ui.button(libelle).clicked() {
            actions.push(action);
            ui.close();
        }
    };
    entree(ui, "🏷  Tags…", Action::EditerTags(id));
    entree(ui, "📝  Statut et notes…", Action::EditerNotes(id));
    entree(ui, "✏  Renommer", Action::DebuterRenommage(id));
    entree(ui, "🖼  Modifier l'icône…", Action::ChangerIcone(id));
    if jeu.icone_perso.is_some() {
        entree(
            ui,
            "↺  Rétablir l'icône d'origine",
            Action::RetablirIcone(id),
        );
    }
    entree(ui, "🖼  Jaquette et bannière…", Action::EditerVisuels(id));
    entree(
        ui,
        "⚙  Arguments de lancement…",
        Action::EditerArguments(id),
    );
}

pub(super) fn menu_jeu(ui: &mut egui::Ui, jeu: &Jeu, actions: &mut Vec<Action>) {
    let p = theme::p();
    let id = jeu.id;
    ui.set_min_width(230.0);
    ui.label(RichText::new(&jeu.nom).strong().color(p.accent));
    ui.label(RichText::new(resume_jeu(jeu)).small().color(p.fg_muted));
    ui.separator();
    if ui.button("▶  Lancer").clicked() {
        actions.push(Action::Lancer(id));
        ui.close();
    }
    if ui.button("🗁  Ouvrir l'emplacement").clicked() {
        actions.push(Action::OuvrirEmplacement(id));
        ui.close();
    }
    ui.separator();
    let fav = if jeu.favori {
        "☆  Retirer des favoris"
    } else {
        "⭐  Ajouter aux favoris"
    };
    if ui.button(fav).clicked() {
        actions.push(Action::BasculerFavori(id));
        ui.close();
    }
    ui.separator();
    entrees_modifier(ui, jeu, actions);
    ui.separator();
    if ui.button("➖  Retirer du launcher").clicked() {
        actions.push(Action::DemanderRetrait(id));
        ui.close();
    }
    if ui
        .button(RichText::new("🗑  Supprimer le jeu du disque…").color(p.danger))
        .clicked()
    {
        actions.push(Action::DemanderSuppression(id));
        ui.close();
    }
}

/// Double-clic, infobulle et menu contextuel, communs à toutes les vues.
pub(super) fn interactions_jeu(reponse: egui::Response, jeu: &Jeu, actions: &mut Vec<Action>) {
    if reponse.double_clicked() {
        actions.push(Action::Lancer(jeu.id));
    } else if reponse.clicked() {
        actions.push(Action::Selectionner(jeu.id));
    }
    let survol = reponse.hovered() || reponse.context_menu_opened();
    let reponse = reponse.on_hover_cursor(egui::CursorIcon::PointingHand);
    let reponse = if survol && !reponse.context_menu_opened() {
        reponse.on_hover_ui_at_pointer(|ui| infobulle_jeu(ui, jeu))
    } else {
        reponse
    };
    reponse.context_menu(|ui| menu_jeu(ui, jeu, actions));
}
