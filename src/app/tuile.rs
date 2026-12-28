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
        let arrondi = CornerRadius::same(theme::RAYON_TUILE);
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
        // Un identifiant fixe : pendant le défilement, le rang du champ parmi
        // les widgets voisins change, et avec lui l'identifiant automatique.
        let edit = ui.put(
            zone,
            egui::TextEdit::singleline(&mut r.texte)
                .id(egui::Id::unique(("renommage", id)))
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
            // Échap annule ; Entrée, Tab ou un clic ailleurs gardent le nom tapé.
            let annule = ui.input(|i| i.key_pressed(Key::Escape));
            let change = self.bib.jeu(id).is_some_and(|j| j.nom != r.texte);
            if !annule && change {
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

        let zone_icone = egui::Rect::from_min_size(
            rect.min + Vec2::new(12.0, 10.0),
            Vec2::new(cote, taille.y - contenu::MARGE_TUILE.y),
        );
        // Sélection et survol : un contour autour de l'image, qui ne déplace rien.
        let contour = zone_icone.expand(ECART_CONTOUR);
        let arrondi = CornerRadius::same(theme::RAYON_TUILE + ECART_CONTOUR as u8);
        if self.est_selectionne(id) {
            peintre.rect_stroke(
                contour,
                arrondi,
                Stroke::new(EPAISSEUR_CONTOUR, p.accent),
                egui::StrokeKind::Outside,
            );
        } else {
            let survol_anime = ui.ctx().animate_bool_with_time(
                reponse.id.with("survol"),
                survol,
                theme::DUREE_RAPIDE,
            );
            if survol_anime > 0.0 {
                peintre.rect_stroke(
                    contour,
                    arrondi,
                    Stroke::new(EPAISSEUR_CONTOUR, p.fg_muted.gamma_multiply(survol_anime)),
                    egui::StrokeKind::Outside,
                );
            }
        }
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

        // Nom (ou champ de renommage), puis une ligne d'informations.
        let zone_nom = egui::Rect::from_min_max(
            egui::pos2(
                zone_icone.left() + 2.0,
                zone_icone.bottom() + theme::ESPACE_S + 2.0,
            ),
            egui::pos2(zone_icone.right(), rect.bottom()),
        );

        let en_renommage = self.renommage.as_ref().is_some_and(|r| r.id == id);
        if en_renommage {
            let zone = egui::Rect::from_min_size(zone_nom.min, Vec2::new(zone_nom.width(), 28.0));
            self.champ_renommage(ui, zone, Align2::LEFT_CENTER, actions);
        } else {
            let nom = texte_tronque(
                ui,
                &jeu.nom,
                FontId::new(theme::POLICE_LISTE, theme::gras()),
                if manquant { p.fg_muted } else { p.fg },
                zone_nom.width(),
            );
            let hauteur_nom = nom.size().y;
            peintre.galley(zone_nom.left_top(), nom, p.fg);
            let (infos, couleur) = if manquant {
                ("Introuvable".to_string(), p.danger)
            } else if self.est_lance(id) {
                ("▶ Lancé".to_string(), p.accent)
            } else {
                (infos_tuile(&jeu), p.fg_muted)
            };
            let infos = texte_tronque(
                ui,
                &infos,
                FontId::proportional(theme::POLICE_PETITE),
                couleur,
                zone_nom.width(),
            );
            peintre.galley(
                zone_nom.left_top() + Vec2::new(0.0, hauteur_nom + 2.0),
                infos,
                couleur,
            );
        }

        interactions_jeu(reponse, &jeu, actions);
    }
}

/// Menu d'un jeu façon « Console » : entrées hautes, texte décollé des bords,
/// survol arrondi.
fn style_menu(ui: &mut egui::Ui) {
    let s = ui.spacing_mut();
    s.button_padding = Vec2::new(theme::ESPACE_M, PADDING_ENTREE_MENU);
    s.item_spacing.y = theme::ESPACE_XS / 2.0;
    let w = &mut ui.visuals_mut().widgets;
    for etat in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        etat.corner_radius = CornerRadius::same(theme::RAYON_M);
    }
}

/// Marge verticale d'une entrée de menu : environ 40 px de haut au total.
const PADDING_ENTREE_MENU: f32 = 10.0;

/// Écart et épaisseur du contour de sélection autour d'une jaquette.
const ECART_CONTOUR: f32 = 4.0;
const EPAISSEUR_CONTOUR: f32 = 3.0;

/// Une ligne de texte coupée par « … » si elle dépasse `largeur`.
fn texte_tronque(
    ui: &egui::Ui,
    texte: &str,
    police: FontId,
    couleur: Color32,
    largeur: f32,
) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_job(ligne_tronquee(
        texte.to_string(),
        police,
        couleur,
        largeur,
        true,
    ))
}

/// « 9 h · terminé », « jamais lancé » : sous le nom d'une jaquette.
pub(super) fn infos_tuile(jeu: &Jeu) -> String {
    let mut parties = Vec::new();
    if jeu.temps_jeu > 0 {
        parties.push(stats::duree(jeu.temps_jeu));
    }
    if jeu.statut != Statut::Aucun {
        parties.push(jeu.statut.libelle().to_lowercase());
    }
    if parties.is_empty() {
        return if jeu.nb_lancements == 0 {
            "jamais lancé".to_string()
        } else {
            "pas de temps mesuré".to_string()
        };
    }
    parties.join(" · ")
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
    theme::p().statut(statut)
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
    // La pastille de la tuile, avec son nom : elle sert de légende.
    let pastille = if jeu.statut == Statut::Aucun {
        "○"
    } else {
        "●"
    };
    ui.label(
        RichText::new(format!("{pastille} {}", jeu.statut.libelle()))
            .small()
            .color(couleur_statut(jeu.statut)),
    );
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
        if ui.button(crate::langue::tr(libelle)).clicked() {
            actions.push(action);
            ui.close();
        }
    };
    entree(ui, "🏷  Collections…", Action::EditerTags(id));
    entree(ui, "📝  Statut et notes…", Action::EditerNotes(id));
    entree(ui, "ℹ  Informations…", Action::EditerInfos(id));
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
    entree(ui, "🕒  Corriger le temps de jeu…", Action::EditerTemps(id));
    entree(ui, "🗁  Changer l'exécutable…", Action::ChangerExe(id));
    entree(ui, "⏱  Programme suivi…", Action::ChoisirSuivi(id));
    entree(ui, "⏱  Dossier suivi…", Action::ChoisirSuiviDossier(id));
    if jeu.suivi.is_some() {
        entree(ui, "↺  Suivi automatique", Action::OublierSuivi(id));
    }
    entree(
        ui,
        "🔗  Raccourci sur le Bureau",
        Action::CreerRaccourci(id),
    );
    entree(
        ui,
        "📂  Dossier de travail…",
        Action::ChoisirDossierTravail(id),
    );
    if jeu.dossier_travail.is_some() {
        entree(
            ui,
            "↺  Dossier de l'exécutable",
            Action::OublierDossierTravail(id),
        );
    }
    let administrateur = if jeu.administrateur {
        "🛡  Ne plus jouer en administrateur"
    } else {
        "🛡  Toujours jouer en administrateur"
    };
    entree(ui, administrateur, Action::BasculerAdministrateur(id));
}

pub(super) fn menu_jeu(ui: &mut egui::Ui, jeu: &Jeu, actions: &mut Vec<Action>) {
    let p = theme::p();
    let id = jeu.id;
    ui.set_min_width(theme::LARGEUR_MENU_JEU);
    style_menu(ui);
    ui.add_space(theme::ESPACE_XS);
    ui.label(RichText::new(&jeu.nom).strong().color(p.accent));
    ui.label(RichText::new(resume_jeu(jeu)).small().color(p.fg_muted));
    ui.separator();
    if ui
        .add(egui::Button::new("▶  Jouer").shortcut_text("Entrée"))
        .clicked()
    {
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
/// Clic sur un jeu : Ctrl l'ajoute à la sélection ou l'en retire, Maj prend
/// tous les jeux depuis le dernier cliqué.
/// Effet d'un clic, ou du second clic d'un double-clic, sur un jeu.
fn action_du_clic(id: u64, double: bool, modificateurs: egui::Modifiers) -> Action {
    if modificateurs.command {
        Action::BasculerSelection(id)
    } else if modificateurs.shift {
        Action::EtendreSelection(id)
    } else if double {
        Action::Lancer(id)
    } else {
        Action::Selectionner(id)
    }
}

pub(super) fn interactions_jeu(reponse: egui::Response, jeu: &Jeu, actions: &mut Vec<Action>) {
    let double = reponse.double_clicked();
    if double || reponse.clicked() {
        let modificateurs = reponse.ctx.input(|i| i.modifiers);
        actions.push(action_du_clic(jeu.id, double, modificateurs));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::essais::{app_de_test, config_de_reference};
    use crate::config::Jeu;
    use std::path::PathBuf;

    /// Une image du bureau, avec ces événements ; rend les actions demandées.
    fn image(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<Action> {
        let entree = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut actions = Vec::new();
        ctx.run_ui(entree, |ui| app.bibliotheque(ui, &mut actions))
            .textures_delta
            .clear();
        actions
    }

    fn clic(position: egui::Pos2) -> Vec<egui::Event> {
        let bouton = |pressed| egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        vec![
            egui::Event::PointerMoved(position),
            bouton(true),
            bouton(false),
        ]
    }

    fn app_avec_le_champ_ouvert(nom: &str) -> (App, egui::Context) {
        let ctx = egui::Context::default();
        theme::initialiser(&ctx);
        let mut app = app_de_test(nom, config_de_reference());
        app.executer(Action::DebuterRenommage(3), &ctx);
        for _ in 0..3 {
            image(&mut app, &ctx, Vec::new());
        }
        let texte = egui::Event::Text("Forêt Retrouvée".into());
        image(&mut app, &ctx, vec![texte]);
        (app, ctx)
    }

    #[test]
    fn renommer_se_valide_au_clic_ailleurs() {
        let (mut app, ctx) = app_avec_le_champ_ouvert("renommer_clic");
        let actions = image(&mut app, &ctx, clic(egui::pos2(1200.0, 20.0)));
        assert!(
            actions
                .iter()
                .any(|a| matches!(a, Action::Renommer(3, nom) if nom == "Forêt Retrouvée")),
            "{actions:?}"
        );
        assert!(app.renommage.is_none());
    }

    #[test]
    fn renommer_s_annule_avec_echap() {
        let (mut app, ctx) = app_avec_le_champ_ouvert("renommer_echap");
        let echap = egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let actions = image(&mut app, &ctx, vec![echap]);
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Renommer(..))),
            "{actions:?}"
        );
        assert!(app.renommage.is_none());
    }

    #[test]
    fn renommer_amene_le_jeu_a_l_ecran() {
        let ctx = egui::Context::default();
        theme::initialiser(&ctx);
        let mut config = config_de_reference();
        for i in 10..70 {
            let exe = PathBuf::from(format!("C:/absent/{i}.exe"));
            config
                .jeux
                .push(Jeu::nouveau(i, format!("Jeu {i}"), exe, None));
        }
        let mut app = app_de_test("renommer_loin", config);
        // Caché par la recherche, et bien plus bas que l'écran sans elle.
        app.recherche = "Cité".into();
        app.vue = Vue::Parametres;
        app.executer(Action::DebuterRenommage(69), &ctx);
        assert_eq!(app.vue, Vue::Bibliotheque);
        assert!(app.ids_visibles().contains(&69), "le jeu est dans la liste");
        // Le défilement est animé : une demi-seconde d'images.
        for _ in 0..30 {
            image(&mut app, &ctx, Vec::new());
        }
        let champ = app.renommage.as_ref().expect("renommage en cours");
        assert!(!champ.premiere_frame, "le champ a été dessiné");
        assert!(ctx.memory(|m| m.focused().is_some()), "et il a la main");
    }

    #[test]
    fn ctrl_et_maj_changent_ce_que_fait_un_clic() {
        let avec = |command, shift| egui::Modifiers {
            command,
            ctrl: command,
            shift,
            ..Default::default()
        };
        let clic = |m| action_du_clic(7, false, m);
        assert!(matches!(clic(avec(false, false)), Action::Selectionner(7)));
        assert!(matches!(
            clic(avec(true, false)),
            Action::BasculerSelection(7)
        ));
        assert!(matches!(
            clic(avec(false, true)),
            Action::EtendreSelection(7)
        ));
        // Un double-clic lance le jeu, sauf avec Ctrl ou Maj : deux Ctrl+clics
        // rapides l'ajoutent puis le retirent de la sélection.
        let double = |m| action_du_clic(7, true, m);
        assert!(matches!(double(avec(false, false)), Action::Lancer(7)));
        assert!(matches!(
            double(avec(true, false)),
            Action::BasculerSelection(7)
        ));
        assert!(matches!(
            double(avec(false, true)),
            Action::EtendreSelection(7)
        ));
    }

    #[test]
    fn le_menu_d_un_jeu_dit_jouer() {
        let app = app_de_test("menu_jouer", config_de_reference());
        let jeu = app.bib.jeu(1).cloned().expect("jeu 1");
        let textes = crate::app::essais::textes_dessines(|ui| menu_jeu(ui, &jeu, &mut Vec::new()));
        assert!(textes.iter().any(|t| t.contains("Jouer")), "{textes:?}");
        assert!(!textes.iter().any(|t| t.contains("Lancer")), "{textes:?}");
    }
}
