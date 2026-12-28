//! Panneau de détail du jeu sélectionné, à droite de la bibliothèque.

use super::*;

const LARGEUR_DETAIL: f32 = 340.0;
const HAUTEUR_BANNIERE: f32 = 170.0;
/// En deçà de cette largeur pour la grille, le panneau n'est montré qu'avec
/// un jeu sélectionné : sinon il écraserait la bibliothèque.
const LARGEUR_GRILLE_MIN: f32 = 420.0;
const TAILLE_ICONE_VIDE: f32 = 40.0;
const HAUTEUR_ACTION: f32 = theme::CIBLE_MIN;
const HAUTEUR_CHIFFRE: f32 = 58.0;
const MARGE_CHIFFRE: f32 = theme::ESPACE_S;

/// Part de la largeur de chaque tuile : « il y a 11 mois » demande plus de
/// place qu'un nombre de lancements.
const PARTS_CHIFFRES: [f32; 3] = [0.32, 0.27, 0.41];

/// Largeur des tuiles « temps de jeu », « lancements » et « dernière partie ».
fn largeurs_chiffres(total: f32) -> [f32; 3] {
    let place = total - 2.0 * theme::ESPACE_S;
    PARTS_CHIFFRES.map(|part| part * place)
}

/// Trois petites tuiles : temps de jeu, lancements, dernière partie.
fn chiffres_jeu(ui: &mut egui::Ui, jeu: &Jeu) {
    let p = theme::p();
    let temps = if jeu.temps_jeu > 0 {
        stats::duree(jeu.temps_jeu)
    } else {
        "—".to_string()
    };
    let derniere = jeu
        .dernier_lancement
        .map_or_else(|| "jamais".to_string(), |t| stats::il_y_a(t, maintenant()));
    let chiffres = [
        (temps, "temps de jeu"),
        (jeu.nb_lancements.to_string(), "lancements"),
        (derniere, "dernière partie"),
    ];
    let largeurs = largeurs_chiffres(ui.available_width());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::ESPACE_S;
        for ((valeur, legende), largeur) in chiffres.into_iter().zip(largeurs) {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(largeur, HAUTEUR_CHIFFRE), Sense::hover());
            let peintre = ui.painter_at(rect);
            peintre.rect_filled(rect, CornerRadius::same(theme::RAYON_L), p.bg_btn);
            let interieur = rect.shrink2(Vec2::new(MARGE_CHIFFRE, theme::ESPACE_M));
            let valeur = peintre.layout_job(ligne_tronquee(
                valeur,
                FontId::new(theme::POLICE_CORPS, theme::gras()),
                p.fg,
                interieur.width(),
                true,
            ));
            peintre.galley(interieur.left_top(), valeur, p.fg);
            peintre.text(
                interieur.left_bottom(),
                Align2::LEFT_BOTTOM,
                legende,
                FontId::proportional(theme::POLICE_MINUSCULE),
                p.fg_muted,
            );
        }
    });
}

impl App {
    /// Image du haut du panneau : bannière, sinon jaquette, sinon icône.
    fn entete_detail(&mut self, ui: &mut egui::Ui, jeu: &Jeu) {
        let p = theme::p();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(LARGEUR_DETAIL, HAUTEUR_BANNIERE), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, p.bg_btn);
        let banniere = jeu
            .banniere
            .as_deref()
            .and_then(|f| self.icones.visuel(jeu.id, Genre::Banniere, f));
        let jaquette = jeu
            .jaquette
            .as_deref()
            .and_then(|f| self.icones.visuel(jeu.id, Genre::Jaquette, f));
        match banniere.or(jaquette) {
            Some(t) => {
                let uv = icons::uv_couvrir(t.size_vec2(), rect.size());
                egui::Image::new(&t).uv(uv).paint_at(ui, rect);
            }
            None => {
                let zone = egui::Rect::from_center_size(rect.center(), Vec2::splat(112.0));
                self.dessiner_icone(ui, jeu, zone, self.bib.manquants.contains(&jeu.id));
            }
        }
    }

    pub(super) fn corps_detail(&mut self, ui: &mut egui::Ui, jeu: &Jeu, actions: &mut Vec<Action>) {
        let p = theme::p();
        let id = jeu.id;
        ui.add_space(theme::ESPACE_L);
        ui.label(
            RichText::new(&jeu.nom)
                .size(theme::POLICE_NOM_JEU)
                .family(theme::gras()),
        );
        // « Terminé · Coop · Rétro »
        let mut etiquettes: Vec<&str> = Vec::new();
        if jeu.statut != Statut::Aucun {
            etiquettes.push(jeu.statut.libelle());
        }
        etiquettes.extend(jeu.tags.iter().map(String::as_str));
        if !etiquettes.is_empty() {
            ui.label(RichText::new(etiquettes.join(" · ")).color(p.fg_muted));
        }
        if self.bib.manquants.contains(&id) {
            ui.label(RichText::new("Exécutable introuvable").color(p.danger));
        } else if self.est_lance(id) {
            ui.label(RichText::new("▶ Lancé").color(p.accent));
        }
        ui.add_space(theme::ESPACE_M);

        let largeur = ui.available_width();
        let jouer = egui::Button::new(
            RichText::new("▶  Jouer")
                .size(theme::POLICE_SECTION)
                .color(p.sur_accent())
                .strong(),
        )
        .fill(p.accent)
        .min_size(Vec2::new(largeur, theme::HAUTEUR_JOUER))
        .corner_radius(CornerRadius::same((theme::HAUTEUR_JOUER / 2.0) as u8));
        if ui.add(jouer).clicked() {
            actions.push(Action::Lancer(id));
        }
        ui.add_space(theme::ESPACE_S);
        chiffres_jeu(ui, jeu);
        ui.add_space(theme::ESPACE_S);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ESPACE_S;
            // Trois boutons sur la largeur du panneau, sans jamais la dépasser :
            // un panneau élargi décalerait toute la grille.
            ui.spacing_mut().button_padding.x = theme::ESPACE_S;
            let largeur_bouton = (largeur - 2.0 * theme::ESPACE_S) / 3.0;
            let taille = Vec2::new(largeur_bouton, HAUTEUR_ACTION);
            let arrondi = CornerRadius::same((HAUTEUR_ACTION / 2.0) as u8);
            let favori = if jeu.favori {
                RichText::new("⭐ Favori").color(p.accent)
            } else {
                RichText::new("☆ Favori")
            };
            let bouton = |texte: RichText| {
                egui::Button::new(texte)
                    .min_size(taille)
                    .corner_radius(arrondi)
            };
            if ui.add(bouton(favori)).clicked() {
                actions.push(Action::BasculerFavori(id));
            }
            if ui.add(bouton(RichText::new("Dossier"))).clicked() {
                actions.push(Action::OuvrirEmplacement(id));
            }
            let modifier = ui.add(bouton(RichText::new("Modifier")));
            egui::Popup::menu(&modifier).show(|ui| {
                ui.set_min_width(theme::LARGEUR_MENU_JEU);
                entrees_modifier(ui, jeu, actions);
            });
        });

        historique::parties_dans_la_fiche(ui, jeu, actions);

        let travail = jeu
            .dossier_travail
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let fichier = jeu
            .fichier
            .as_ref()
            .map(|f| f.display().to_string())
            .unwrap_or_default();
        let administrateur = if jeu.administrateur {
            "Démarre toujours avec les droits administrateur."
        } else {
            ""
        };
        for (titre, texte) in [
            ("Informations", &jeu.infos_en_ligne()),
            ("Description", &jeu.description),
            ("Notes", &jeu.notes),
            ("Arguments de lancement", &jeu.arguments),
            ("Fichier ouvert par le programme", &fichier),
            ("Dossier de travail", &travail),
            ("Droits", &administrateur.to_string()),
        ] {
            if !texte.is_empty() {
                ui.add_space(theme::ESPACE_S);
                ui.label(RichText::new(titre).strong());
                ui.add(egui::Label::new(RichText::new(texte).color(p.fg_muted)).wrap());
            }
        }
        ui.add_space(theme::ESPACE_S);
        ui.add(
            egui::Label::new(
                RichText::new(jeu.exe.display().to_string())
                    .small()
                    .color(p.fg_muted),
            )
            .wrap(),
        );

        ui.add_space(theme::ESPACE_L);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ESPACE_S;
            if ui.button("➖  Retirer").clicked() {
                actions.push(Action::DemanderRetrait(id));
            }
            if ui
                .button(RichText::new("🗑  Supprimer du disque").color(p.danger))
                .clicked()
            {
                actions.push(Action::DemanderSuppression(id));
            }
        });
    }

    pub(super) fn panneau_detail(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = theme::p();
        if self.selection.is_some_and(|id| self.bib.jeu(id).is_none()) {
            self.selection = None;
        }
        if self.selection.is_some() {
            self.detail_affiche = self.selection;
        }
        // Fenêtre assez large : le panneau reste en place, jeu sélectionné ou
        // non, pour que la grille ne se réorganise pas au premier clic.
        let fixe = ui.available_width() >= LARGEUR_DETAIL + LARGEUR_GRILLE_MIN;
        let ouverture = ui.ctx().animate_bool_with_time(
            egui::Id::unique("ouverture_detail"),
            self.selection.is_some() || fixe,
            theme::DUREE_NORMALE,
        );
        // Sans panneau fixe, le dernier jeu reste affiché pendant la fermeture.
        let jeu = match (self.selection, fixe) {
            (None, true) => None,
            _ => self.detail_affiche.and_then(|id| self.bib.jeu(id)).cloned(),
        };
        if ouverture <= 0.0 || (jeu.is_none() && !fixe) {
            return;
        }

        egui::Panel::right("panneau_detail")
            .exact_size(LARGEUR_DETAIL * ouverture)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.bg_menu))
            .show(ui, |ui| {
                ui.set_min_width(LARGEUR_DETAIL);
                let Some(jeu) = jeu else {
                    detail_vide(ui);
                    return;
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.entete_detail(ui, &jeu);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(theme::ESPACE_L as i8))
                            .show(ui, |ui| {
                                ui.set_max_width(LARGEUR_DETAIL - 2.0 * theme::ESPACE_L);
                                self.corps_detail(ui, &jeu, actions);
                            });
                    });
                let fermer = egui::Rect::from_min_size(
                    ui.max_rect().right_top()
                        + Vec2::new(-(theme::CIBLE_MIN + theme::ESPACE_S), theme::ESPACE_S),
                    Vec2::splat(theme::CIBLE_MIN),
                );
                if ui
                    .put(fermer, egui::Button::new("×"))
                    .on_hover_text("Désélectionner (Échap)")
                    .clicked()
                {
                    actions.push(Action::FermerDetail);
                }
            });
    }
}

/// Panneau sans jeu sélectionné : il garde sa place et dit à quoi il sert.
fn detail_vide(ui: &mut egui::Ui) {
    let p = theme::p();
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.38);
        ui.label(
            RichText::new("🎮")
                .size(TAILLE_ICONE_VIDE)
                .color(p.fg_muted),
        );
        ui.add_space(theme::ESPACE_S);
        ui.label(RichText::new("Aucun jeu sélectionné").strong());
        ui.add_space(theme::ESPACE_XS);
        ui.label(
            RichText::new("Cliquez sur un jeu pour afficher son détail ici.").color(p.fg_muted),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference, textes_dessines};
    use super::*;

    #[test]
    fn aucun_chiffre_de_la_fiche_n_est_coupe() {
        let ctx = egui::Context::default();
        theme::initialiser(&ctx);
        let maintenant = 400 * 86_400;
        let dates = [0, 1, 12, 30, 364, 399]
            .map(|jours: u64| stats::il_y_a(maintenant - jours * 86_400, maintenant));
        let colonnes = [
            vec![stats::duree(1234 * 3600 + 59 * 60)],
            vec!["12345".to_string()],
            dates.to_vec(),
        ];
        let largeurs = largeurs_chiffres(LARGEUR_DETAIL - 2.0 * theme::ESPACE_L);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for (valeurs, largeur) in colonnes.iter().zip(largeurs) {
                let place = largeur - 2.0 * MARGE_CHIFFRE;
                for valeur in valeurs {
                    let police = FontId::new(theme::POLICE_CORPS, theme::gras());
                    let peintre = ui.painter();
                    let texte = peintre.layout_no_wrap(valeur.clone(), police, Color32::WHITE);
                    let besoin = texte.size().x;
                    assert!(besoin <= place, "« {valeur} » : {besoin} pour {place}");
                }
            }
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn la_fiche_montre_les_arguments_seulement_s_il_y_en_a() {
        let mut app = app_de_test("fiche_arguments", config_de_reference());
        for (id, attendu) in [(1, true), (2, false)] {
            let jeu = app.bib.jeu(id).unwrap().clone();
            let textes = textes_dessines(|ui| app.corps_detail(ui, &jeu, &mut Vec::new()));
            assert!(textes.iter().any(|t| t == &jeu.nom), "{textes:?}");
            let trouve = textes.iter().any(|t| t.contains("-fenetre"));
            assert_eq!(trouve, attendu, "{textes:?}");
            let titre = textes.iter().any(|t| t == "Arguments de lancement");
            assert_eq!(titre, attendu, "{textes:?}");
        }
    }
}
