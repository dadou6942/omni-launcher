//! Dessin du menu XMB : catégories, liste, carrousel de jaquettes, bannière, aide et en-tête.

use super::*;

impl App {
    pub(super) fn dessiner_visuel(
        &mut self,
        ui: &egui::Ui,
        peintre: &egui::Painter,
        e: &Element,
        zone: egui::Rect,
        proximite: f32,
    ) {
        let p = theme::p();
        match e.visuel {
            Visuel::Jeu(id) => {
                if let Some(jeu) = self.bib.jeu(id).cloned() {
                    self.dessiner_icone(ui, &jeu, zone, self.bib.manquants.contains(&id));
                    let marque = zone.left_top() + Vec2::splat(6.0);
                    marquer_statut(peintre, marque, jeu.statut);
                }
            }
            Visuel::Vignette(id) => {
                let edition = self.edition_visuels.as_ref();
                let vignette = edition.and_then(|e| e.vignette(id));
                vignettes::peindre_vignette(peintre, zone, vignette);
            }
            Visuel::Glyphe(g) => {
                peintre.text(
                    zone.center(),
                    Align2::CENTER_CENTER,
                    g,
                    FontId::proportional(melange(22.0, 34.0, proximite)),
                    if proximite > 0.5 {
                        p.accent
                    } else {
                        p.fg_muted
                    },
                );
            }
        }
    }

    pub(super) fn dessiner_categories(&self, peintre: &egui::Painter, zone: egui::Rect, pos: f32) {
        let p = theme::p();
        let y = zone.top() + 92.0;
        for (i, c) in CATEGORIES.iter().enumerate() {
            let distance = i as f32 - pos;
            let x = zone.center().x + distance * ECART_CATEGORIES;
            let proximite = (1.0 - distance.abs()).clamp(0.0, 1.0);
            let couleur = if proximite > 0.5 {
                p.accent
            } else {
                p.fg_muted
            };
            peintre.text(
                egui::pos2(x, y),
                Align2::CENTER_CENTER,
                c.icone(),
                FontId::proportional(melange(30.0, 54.0, proximite)),
                couleur,
            );
            let texte = if proximite > 0.05 {
                p.fg.gamma_multiply(proximite)
            } else {
                p.fg_muted
            };
            peintre.text(
                egui::pos2(x, y + 44.0),
                Align2::CENTER_CENTER,
                c.libelle(),
                FontId::new(
                    melange(theme::POLICE_CORPS, theme::POLICE_SECTION, proximite),
                    theme::gras(),
                ),
                texte,
            );
        }
    }

    pub(super) fn dessiner_liste(
        &mut self,
        ui: &egui::Ui,
        zone: egui::Rect,
        elements: &[Element],
        focus: usize,
    ) {
        let p = theme::p();
        let pos = self.xmb.pos_liste.pos;
        let peintre = ui.painter_at(zone);
        let x = zone.center().x - 80.0;
        // Une confirmation se lit en entier, question comprise, même quand le
        // curseur part sur « Annuler » plus bas.
        let entiere = self.xmb.page_entiere();
        let y_focus = if entiere {
            (zone.top() + HAUTEUR_ELEMENT * (0.6 + pos)).min(zone.bottom() - HAUTEUR_ELEMENT)
        } else {
            zone.top() + HAUTEUR_ELEMENT * 1.6
        };
        let largeur_texte = (zone.right() - x - 330.0).max(240.0);
        let details_partout = self.xmb.details_partout();

        // Liste virtualisée : seuls les éléments proches du focus sont dessinés.
        let avant = (zone.height() / HAUTEUR_ELEMENT).ceil() as isize;
        let debut = if entiere {
            0
        } else {
            (focus as isize - 3).max(0) as usize
        };
        let fin = ((focus as isize + avant + 2) as usize).min(elements.len());
        for (i, e) in elements.iter().enumerate().take(fin).skip(debut) {
            let distance = i as f32 - pos;
            let proximite = (1.0 - distance.abs()).clamp(0.0, 1.0);
            let y = y_focus + distance * HAUTEUR_ELEMENT;
            let opacite = if entiere {
                1.0
            } else if distance < -1.5 {
                0.0
            } else if distance < 0.0 {
                0.45
            } else {
                1.0
            };
            if opacite == 0.0 {
                continue;
            }
            let cote = melange(44.0, 66.0, proximite);
            let zone_visuel =
                egui::Rect::from_center_size(egui::pos2(x - 52.0, y), Vec2::splat(cote));
            if proximite > 0.02 {
                let surbrillance = egui::Rect::from_min_max(
                    egui::pos2(x - 100.0, y - 37.0),
                    egui::pos2(x + largeur_texte, y + 37.0),
                );
                peintre.rect_filled(
                    surbrillance,
                    CornerRadius::same(theme::RAYON_L),
                    p.accent.gamma_multiply(0.10 * proximite),
                );
            }
            self.dessiner_visuel(ui, &peintre, e, zone_visuel, proximite);

            let taille = melange(theme::POLICE_SECTION, theme::POLICE_XMB, proximite);
            let couleur = p.fg.gamma_multiply(opacite * melange(0.65, 1.0, proximite));
            let job = ligne_tronquee(
                e.titre.clone(),
                FontId::new(taille, theme::gras()),
                couleur,
                largeur_texte,
                true,
            );
            let galley = ui.painter().layout_job(job);
            let hauteur = galley.size().y;
            let detail = match e.visuel {
                Visuel::Jeu(id) if proximite > 0.3 => self.resume_xmb(id),
                _ => e.detail.clone(),
            };
            let visibilite = if details_partout {
                opacite
            } else if proximite > 0.3 {
                proximite
            } else {
                0.0
            };
            let a_detail = visibilite > 0.0 && !detail.is_empty();
            let y_titre = if a_detail {
                y - hauteur + 2.0
            } else {
                y - hauteur / 2.0
            };
            peintre.galley(egui::pos2(x, y_titre), galley, couleur);
            if a_detail {
                let job = ligne_tronquee(
                    detail,
                    FontId::proportional(theme::POLICE_CORPS),
                    p.fg_muted.gamma_multiply(visibilite),
                    largeur_texte,
                    true,
                );
                let galley = ui.painter().layout_job(job);
                peintre.galley(egui::pos2(x, y + 5.0), galley, p.fg_muted);
            }
        }
    }

    /// Bannière du jeu focalisé, en fond d'écran.
    pub(super) fn dessiner_banniere(
        &mut self,
        ui: &egui::Ui,
        peintre: &egui::Painter,
        zone: egui::Rect,
        e: Option<&Element>,
    ) {
        let Some(Visuel::Jeu(id)) = e.map(|e| e.visuel) else {
            return;
        };
        let fichier = self.bib.jeu(id).and_then(|j| j.banniere.clone());
        let texture = fichier.and_then(|f| self.icones.visuel(id, Genre::Banniere, &f));
        if let Some(t) = texture {
            let uv = icons::uv_couvrir(t.size_vec2(), zone.size());
            egui::Image::new(&t).uv(uv).paint_at(ui, zone);
            peintre.rect_filled(zone, CornerRadius::ZERO, voile(theme::p().bg_main, 215));
        }
    }

    pub(super) fn dessiner_jaquette_carrousel(
        &mut self,
        ui: &egui::Ui,
        peintre: &egui::Painter,
        id: u64,
        cadre: egui::Rect,
        distance: f32,
    ) {
        let p = theme::p();
        let Some(jeu) = self.bib.jeu(id).cloned() else {
            return;
        };
        let manquant = self.bib.manquants.contains(&id);
        // La haute définition n'est demandée qu'à l'arrêt, sinon un défilement
        // rapide lancerait le décodage de toute la bibliothèque.
        let a_l_arret = distance.abs() < 0.02;
        let fichier = jeu.jaquette.as_deref();
        let grande = fichier
            .filter(|_| a_l_arret)
            .and_then(|f| self.icones.grande_jaquette(id, f));
        let texture =
            grande.or_else(|| fichier.and_then(|f| self.icones.visuel(id, Genre::Jaquette, f)));
        self.dessiner_couverture(ui, &jeu, cadre, manquant, texture);

        let proximite = (1.0 - distance.abs()).clamp(0.0, 1.0);
        let opacite = (150.0 * (1.0 - proximite)) as u8;
        if opacite > 0 {
            peintre.rect_filled(
                cadre,
                CornerRadius::same(theme::RAYON_M),
                voile(p.bg_main, opacite),
            );
        }
        marquer_statut(
            peintre,
            cadre.left_top() + Vec2::splat(theme::ESPACE_L),
            jeu.statut,
        );
        if jeu.favori {
            peintre.text(
                cadre.right_top() + Vec2::new(-theme::ESPACE_S, theme::ESPACE_S),
                Align2::RIGHT_TOP,
                "⭐",
                FontId::proportional(theme::POLICE_XMB),
                p.accent,
            );
        }
        if proximite > 0.05 {
            peintre.rect_stroke(
                cadre,
                CornerRadius::same(theme::RAYON_M),
                Stroke::new(3.0 * proximite, p.accent.gamma_multiply(proximite)),
                egui::StrokeKind::Outside,
            );
        }
    }

    /// Jaquettes en ligne : celle du jeu focalisé au centre, en grand.
    pub(super) fn dessiner_carrousel(
        &mut self,
        ui: &egui::Ui,
        zone: egui::Rect,
        elements: &[Element],
        focus: usize,
    ) {
        let p = theme::p();
        let pos = self.xmb.pos_liste.pos;
        let peintre = ui.painter_at(zone);
        // La marge du haut laisse la place au contour de la jaquette.
        let hauteur = (zone.height() - HAUTEUR_LEGENDE - theme::ESPACE_M).max(HAUTEUR_JAQUETTE_MIN);
        let largeur = hauteur / RATIO_JAQUETTE;
        let centre = egui::pos2(
            zone.center().x,
            zone.top() + theme::ESPACE_M + hauteur / 2.0,
        );

        // Seules les jaquettes à l'écran sont dessinées, les plus proches en dernier.
        let visibles = (zone.width() / 2.0 / (largeur * ECHELLE_VOISINE + ECART_JAQUETTES)).ceil()
            as isize
            + 2;
        let debut = (pos.round() as isize - visibles).max(0) as usize;
        let fin = ((pos.round() as isize + visibles + 1).max(0) as usize).min(elements.len());
        let mut ordre: Vec<usize> = (debut..fin).collect();
        ordre.sort_by(|a, b| {
            let d = |i: usize| (i as f32 - pos).abs();
            d(*b).total_cmp(&d(*a))
        });
        for i in ordre {
            let Visuel::Jeu(id) = elements[i].visuel else {
                continue;
            };
            let distance = i as f32 - pos;
            let (decalage, echelle) = place_carrousel(distance, largeur);
            let cadre = egui::Rect::from_center_size(
                centre + Vec2::new(decalage, 0.0),
                Vec2::new(largeur, hauteur) * echelle,
            );
            self.dessiner_jaquette_carrousel(ui, &peintre, id, cadre, distance);
        }

        let Some(Element {
            titre,
            visuel: Visuel::Jeu(id),
            ..
        }) = elements.get(focus)
        else {
            return;
        };
        let bas = centre.y + hauteur / 2.0 + theme::ESPACE_L;
        peintre.text(
            egui::pos2(centre.x, bas),
            Align2::CENTER_TOP,
            titre,
            FontId::new(theme::POLICE_TITRE, theme::gras()),
            p.fg,
        );
        peintre.text(
            egui::pos2(centre.x, bas + 40.0),
            Align2::CENTER_TOP,
            self.resume_xmb(*id),
            FontId::proportional(theme::POLICE_CORPS),
            p.fg_muted,
        );
    }

    /// Ligne sous le nom d'un jeu : son résumé, précédé de « Sélectionné » s'il
    /// fait partie de la sélection.
    fn resume_xmb(&self, id: u64) -> String {
        let mut resume = self.bib.jeu(id).map(resume_jeu).unwrap_or_default();
        if self.est_lance(id) {
            resume = format!("Lancé\u{a0}· {resume}");
        }
        if self.selectionnes.contains(&id) {
            format!("Sélectionné\u{a0}· {resume}")
        } else {
            resume
        }
    }

    /// Boutons utiles à cet instant, avec ce qu'ils font.
    pub(super) fn aides(&self, e: Option<&Element>) -> Vec<(Bouton, &'static str)> {
        if self.xmb.clavier.is_some() {
            return vec![
                (Bouton::A, "Taper"),
                (Bouton::X, "Effacer"),
                (Bouton::Y, "Espace"),
                (Bouton::Gachettes, "Majuscule"),
                (Bouton::Start, "Valider"),
                (Bouton::B, "Annuler"),
            ];
        }
        if self.scan.is_some() || self.lot_en_cours() {
            return vec![(Bouton::B, "Annuler")];
        }
        let est_jeu = matches!(e.map(|e| e.visuel), Some(Visuel::Jeu(_)));
        let actif = e.is_some_and(|e| !matches!(e.effet, Effet::Aucun));
        let a_la_racine = self.xmb.pile.is_empty();
        let mut aides = Vec::new();
        if actif {
            aides.push((Bouton::A, if est_jeu { "Jouer" } else { "Valider" }));
        }
        if est_jeu {
            aides.push((Bouton::Y, "Actions"));
        } else if self.candidat_a_renommer(self.xmb.focus_courant()).is_some() {
            aides.push((Bouton::Y, "Renommer"));
        }
        aides.push((Bouton::X, "Recherche"));
        let retour = match a_la_racine {
            true if self.tv.menu_ouvert() => "Retour à la grille",
            true => "Quitter",
            false => "Retour",
        };
        aides.push((Bouton::B, retour));
        aides.push((Bouton::Gachettes, "Catégories"));
        if est_jeu {
            aides.push((Bouton::Sauts, "Sauter"));
        }
        aides.push((Bouton::Start, "Paramètres"));
        aides
    }

    pub(super) fn dessiner_aide(
        &self,
        peintre: &egui::Painter,
        zone: egui::Rect,
        e: Option<&Element>,
    ) {
        let p = theme::p();
        let famille = self.famille_glyphes();
        let y = zone.bottom() - HAUTEUR_BARRE_AIDE / 2.0;
        let mut x = zone.left() + theme::ESPACE_XXL + 13.0;
        for (b, texte) in self.aides(e) {
            let largeur = glyphe(peintre, egui::pos2(x, y), b, famille);
            let t = peintre.text(
                egui::pos2(x + largeur - 13.0 + theme::ESPACE_S, y),
                Align2::LEFT_CENTER,
                texte,
                FontId::proportional(theme::POLICE_CORPS),
                p.fg,
            );
            x = t.right() + theme::ESPACE_XL + 13.0;
        }
    }

    pub(super) fn dessiner_entete(&self, peintre: &egui::Painter, zone: egui::Rect) {
        let p = theme::p();
        let droite = zone.right() - theme::ESPACE_XXL;
        let heure = peintre.text(
            egui::pos2(droite, zone.top() + theme::ESPACE_XL),
            Align2::RIGHT_TOP,
            chrono::Local::now().format("%H:%M").to_string(),
            FontId::new(theme::POLICE_TITRE, theme::gras()),
            p.fg,
        );
        let manette = match &self.manette_connectee {
            Some((nom, _)) => format!("🎮  {nom}"),
            None => "⌨  Clavier".to_string(),
        };
        peintre.text(
            egui::pos2(heure.left() - theme::ESPACE_L, heure.center().y),
            Align2::RIGHT_CENTER,
            manette,
            FontId::proportional(theme::POLICE_LEGENDE),
            p.fg_muted,
        );
    }
}
