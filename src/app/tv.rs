//! Mode plein écran, pensé pour la manette (ou les flèches du clavier) :
//! grandes tuiles, une sélection, des filtres qu'on fait défiler avec LB/RB.

use super::xmb::Categorie;
use super::*;

const ECART: f32 = 22.0;
/// Marges du panneau de détails du jeu sélectionné.
const MARGES_DETAILS: Vec2 = Vec2::new(40.0, 18.0);

#[derive(Default)]
pub(super) struct EtatTv {
    selection: Option<u64>,
    /// Filtre actif, retenu par sa valeur : ajouter ou retirer un tag ne le
    /// décale pas vers un autre.
    filtre: FiltreTv,
    /// Nombre de colonnes de la dernière image, pour la navigation verticale.
    colonnes: usize,
    /// Faire défiler la grille jusqu'à la sélection à la prochaine image.
    defiler: bool,
    /// Hauteur du panneau de détails en bas, que la notification doit dépasser.
    pub(super) hauteur_bas: f32,
    /// Menu XMB ouvert par-dessus la grille, pour ce qu'elle ne propose pas :
    /// ajouter, scanner, régler.
    menu: bool,
}

impl EtatTv {
    pub(super) fn selection(&self) -> Option<u64> {
        self.selection
    }

    pub(super) fn entrer(&mut self) {
        self.defiler = true;
        self.menu = false;
    }

    /// Le menu XMB remplace la grille pour l'instant.
    pub(super) fn menu_ouvert(&self) -> bool {
        self.menu
    }

    /// Replace la sélection sur un jeu, à la fin d'une partie.
    pub(super) fn retrouver_jeu(&mut self, id: u64) {
        self.selection = Some(id);
        self.defiler = true;
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
enum FiltreTv {
    #[default]
    Tous,
    Favoris,
    Statut(Statut),
    Tag(String),
}

impl FiltreTv {
    fn libelle(&self) -> String {
        match self {
            FiltreTv::Tous => "Tous".into(),
            FiltreTv::Favoris => "⭐ Favoris".into(),
            FiltreTv::Statut(s) => s.libelle().into(),
            FiltreTv::Tag(t) => t.clone(),
        }
    }
}

/// Nouvel index après un déplacement dans une grille de `colonnes` colonnes.
fn deplacer(i: usize, n: usize, colonnes: usize, c: Commande) -> usize {
    if n == 0 {
        return 0;
    }
    let col = colonnes.max(1);
    let i = i.min(n - 1);
    match c {
        Commande::Gauche => i.saturating_sub(1),
        Commande::Droite => (i + 1).min(n - 1),
        Commande::Haut if i >= col => i - col,
        Commande::Bas if i + col < n => i + col,
        // Dernière ligne incomplète : on descend sur le dernier jeu.
        Commande::Bas if i / col < (n - 1) / col => n - 1,
        _ => i,
    }
}

#[cfg(test)]
thread_local! {
    /// Nombre de calculs de la liste des filtres, pour vérifier qu'une image
    /// n'en fait qu'un.
    static CALCULS_FILTRES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Rangées franchies par un saut quand la grille n'est pas triée par nom.
const RANGEES_PAR_SAUT: usize = 3;

impl App {
    fn filtres_tv(&self) -> Vec<FiltreTv> {
        #[cfg(test)]
        CALCULS_FILTRES.with(|c| c.set(c.get() + 1));
        let mut f = vec![FiltreTv::Tous, FiltreTv::Favoris];
        f.extend(
            self.bib
                .config
                .statuts()
                .into_iter()
                .map(|(s, _)| FiltreTv::Statut(s)),
        );
        f.extend(
            self.bib
                .config
                .tags()
                .into_iter()
                .map(|(t, _)| FiltreTv::Tag(t)),
        );
        f
    }

    /// Filtre actif ; « Tous » si son tag ou son statut n'existe plus.
    fn filtre_tv(&self) -> FiltreTv {
        self.filtre_parmi(&self.filtres_tv())
    }

    /// Comme [`Self::filtre_tv`], avec une liste de filtres déjà calculée.
    fn filtre_parmi(&self, filtres: &[FiltreTv]) -> FiltreTv {
        if filtres.contains(&self.tv.filtre) {
            self.tv.filtre.clone()
        } else {
            FiltreTv::Tous
        }
    }

    pub(super) fn ids_tv(&self) -> Vec<u64> {
        self.ids_du_filtre(self.filtre_tv())
    }

    fn ids_du_filtre(&self, filtre: FiltreTv) -> Vec<u64> {
        let (section, statut) = match filtre {
            FiltreTv::Tous => (Section::Tout, None),
            FiltreTv::Favoris => (Section::Favoris, None),
            FiltreTv::Statut(s) => (Section::Tout, Some(s)),
            FiltreTv::Tag(t) => (Section::Collection(t), None),
        };
        let ids = self.bib.lister(Filtre {
            section: &section,
            recherche: "",
            statut,
        });
        let (fav, autres) = self.bib.separer_favoris(&ids);
        fav.into_iter().chain(autres).collect()
    }

    /// Traduit le clavier en commandes de manette.
    pub(super) fn clavier_tv(&mut self, ctx: &egui::Context) {
        // La palette ouverte lit le texte tapé : les lettres ne pilotent plus le menu.
        if self.palette.is_some() {
            return;
        }
        if self.clavier_physique_xmb(ctx) {
            return;
        }
        let correspondances = [
            (Key::ArrowUp, Commande::Haut),
            (Key::ArrowDown, Commande::Bas),
            (Key::ArrowLeft, Commande::Gauche),
            (Key::ArrowRight, Commande::Droite),
            (Key::Enter, Commande::Valider),
            (Key::Space, Commande::Valider),
            (Key::Escape, Commande::Retour),
            (Key::Backspace, Commande::Retour),
            (Key::F, Commande::Options),
            (Key::R, Commande::Recherche),
            (Key::P, Commande::Parametres),
            (Key::Q, Commande::FiltrePrecedent),
            (Key::PageUp, Commande::SautPrecedent),
            (Key::E, Commande::FiltreSuivant),
            (Key::PageDown, Commande::SautSuivant),
        ];
        // Les touches tapées dans un champ (nom corrigé dans la revue du scan)
        // lui reviennent toutes, sauf Échap.
        let saisie = ctx.text_edit_focused();
        let commandes: Vec<Commande> = ctx.input(|i| {
            if i.modifiers.command || i.modifiers.alt {
                return Vec::new();
            }
            correspondances
                .iter()
                .filter(|(k, _)| !saisie || *k == Key::Escape)
                .filter(|(k, c)| {
                    // Valider ne se répète pas : maintenir Entrée rebasculerait un
                    // réglage à chaque image, plus vite qu'avec une manette (110 ms).
                    if *c == Commande::Valider {
                        Self::appui_sans_repetition(i, *k)
                    } else {
                        i.key_pressed(*k)
                    }
                })
                .map(|(_, c)| *c)
                .collect()
        });
        self.commandes.extend(commandes);
    }

    pub(super) fn commande_tv(
        &mut self,
        c: Commande,
        ctx: &egui::Context,
        actions: &mut Vec<Action>,
    ) {
        if self.style_xmb() {
            self.commande_xmb(c, ctx, actions);
            return;
        }
        // Les boîtes de dialogue, la revue et les tâches sont des fenêtres de
        // souris en Grille : derrière elles, seul Retour agit, pour les fermer.
        if !self.interface_libre() {
            if c == Commande::Retour {
                self.fermer_fenetre_grille();
            }
            return;
        }
        let ids = self.ids_tv();
        let i = self
            .tv
            .selection
            .and_then(|s| ids.iter().position(|&id| id == s))
            .unwrap_or(0);
        match c {
            Commande::Haut | Commande::Bas | Commande::Gauche | Commande::Droite => {
                if let Some(&id) = ids.get(deplacer(i, ids.len(), self.tv.colonnes, c)) {
                    self.tv.selection = Some(id);
                    self.tv.defiler = true;
                }
            }
            Commande::Valider => {
                if let Some(&id) = ids.get(i) {
                    actions.push(Action::Lancer(id));
                } else if self.bib.config.jeux.is_empty() {
                    self.ouvrir_menu_grille(Categorie::Jeux);
                }
            }
            Commande::Options => {
                if let Some(&id) = ids.get(i) {
                    actions.push(Action::BasculerFavori(id));
                    self.tv.defiler = true;
                }
            }
            Commande::FiltrePrecedent | Commande::FiltreSuivant => {
                let filtres = self.filtres_tv();
                let n = filtres.len();
                let actuel = filtres
                    .iter()
                    .position(|f| *f == self.tv.filtre)
                    .unwrap_or(0);
                let suivant = if c == Commande::FiltreSuivant {
                    (actuel + 1) % n
                } else {
                    (actuel + n - 1) % n
                };
                self.tv.filtre = filtres[suivant].clone();
                self.tv.selection = self.ids_tv().first().copied();
                self.tv.defiler = true;
            }
            Commande::SautPrecedent | Commande::SautSuivant => {
                let cible = self.saut_en_grille(&ids, i, c == Commande::SautSuivant);
                self.tv.selection = ids.get(cible).copied();
                self.tv.defiler = true;
            }
            Commande::Parametres => self.ouvrir_menu_grille(Categorie::Parametres),
            Commande::Retour => self.basculer_mode_tv(ctx),
            Commande::Recherche | Commande::BasculerPleinEcran => {}
        }
    }

    /// Jeu à viser après un saut, par lettre si la grille est triée par nom.
    fn saut_en_grille(&self, ids: &[u64], position: usize, avant: bool) -> usize {
        if self.bib.config.tri != Tri::Nom {
            let pas = self.tv.colonnes.max(1) * RANGEES_PAR_SAUT;
            return saut::par_page(position, ids.len(), pas, avant);
        }
        let noms: Vec<&str> = ids
            .iter()
            .map(|&id| self.bib.jeu(id).map_or("", |j| j.nom.as_str()))
            .collect();
        saut::par_lettre(&noms, position, avant)
    }

    /// Ouvre le menu XMB par-dessus la grille, sans toucher au style choisi.
    fn ouvrir_menu_grille(&mut self, categorie: Categorie) {
        self.tv.menu = true;
        self.xmb.reveiller();
        self.ouvrir_categorie(categorie);
    }

    /// Revient du menu XMB à la grille.
    pub(super) fn fermer_menu_grille(&mut self) {
        self.sortir_pages();
        self.tv.menu = false;
        self.tv.defiler = true;
    }

    /// Retour en Grille quand une fenêtre est ouverte : ferme la boîte de
    /// dialogue, la revue ou la fenêtre d'images, sinon annule le scan ou le lot.
    fn fermer_fenetre_grille(&mut self) {
        if self.dialogue.is_some() {
            self.fermer_dialogue();
        } else if self.revue.is_some() {
            self.quitter_revue();
        } else if self.edition_visuels.as_ref().is_some_and(|e| !e.occupe()) {
            self.edition_visuels = None;
        } else {
            self.annuler_taches();
        }
    }

    pub(super) fn vue_tv(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = theme::p();
        let ctx = ui.ctx().clone();
        // L'horloge de l'en-tête.
        ctx.request_repaint_after(Duration::from_secs(20));

        // Une seule liste de filtres par image, partagée avec l'en-tête.
        let filtres = self.filtres_tv();
        self.tv.filtre = self.filtre_parmi(&filtres);
        let ids = self.ids_du_filtre(self.tv.filtre.clone());
        if self.tv.selection.is_none_or(|s| !ids.contains(&s)) {
            self.tv.selection = ids.first().copied();
        }

        egui::Panel::top("tv_haut")
            .frame(
                egui::Frame::new()
                    .fill(p.bg_main)
                    .inner_margin(egui::Margin::symmetric(40, 24)),
            )
            .show(ui, |ui| self.tv_entete(ui, &filtres));

        let bas = egui::Panel::bottom("tv_bas")
            .frame(
                egui::Frame::new()
                    .fill(p.bg_menu)
                    .inner_margin(egui::Margin::symmetric(
                        MARGES_DETAILS.x as i8,
                        MARGES_DETAILS.y as i8,
                    )),
            )
            .show(ui, |ui| self.tv_details(ui));
        self.tv.hauteur_bas = bas.response.rect.height();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg_main))
            .show(ui, |ui| self.tv_grille(ui, &ids, actions));
    }

    fn tv_entete(&mut self, ui: &mut egui::Ui, filtres: &[FiltreTv]) {
        let p = theme::p();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Omni Launcher")
                    .size(30.0)
                    .family(theme::gras()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(chrono::Local::now().format("%H:%M").to_string())
                        .size(theme::POLICE_VUE)
                        .family(theme::gras()),
                );
                ui.add_space(16.0);
                let (icone, texte) = match &self.manette_connectee {
                    Some((nom, _)) => ("🎮", nom.clone()),
                    None => ("⌨", "Clavier".to_string()),
                };
                ui.label(RichText::new(format!("{icone}  {texte}")).color(p.fg_muted));
            });
        });
        ui.add_space(16.0);

        // Filtres : LB / RB pour passer de l'un à l'autre.
        let (gauche, droite) = crate::manette::noms_gachettes(self.famille_glyphes());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            badge(ui, gauche);
            for f in filtres {
                let actif = *f == self.tv.filtre;
                let r = ui.add(
                    egui::Button::new(RichText::new(f.libelle()).size(17.0).color(if actif {
                        p.sur_accent()
                    } else {
                        p.fg
                    }))
                    .fill(if actif { p.accent } else { p.bg_btn })
                    .corner_radius(CornerRadius::same(theme::RAYON_PILULE))
                    .min_size(Vec2::new(0.0, 36.0)),
                );
                if r.clicked() {
                    self.tv.filtre = f.clone();
                    self.tv.selection = None;
                    self.tv.defiler = true;
                }
            }
            badge(ui, droite);
        });
    }

    /// Ce qu'affiche une grille sans jeu : pourquoi, puis comment en sortir.
    fn textes_grille_vide(&self) -> (&'static str, String) {
        let famille = self.famille_glyphes();
        if self.bib.config.jeux.is_empty() {
            let valider = crate::manette::noms_boutons(famille).valider;
            let suite = format!("{valider} ouvre le menu pour ajouter des jeux.");
            return ("Aucun jeu dans la bibliothèque", suite);
        }
        let (gauche, droite) = crate::manette::noms_gachettes(famille);
        let suite = format!("{gauche} et {droite} changent de filtre.");
        ("Aucun jeu dans ce filtre", suite)
    }

    /// Boutons utiles en grille, de gauche à droite.
    fn aides_grille(&self) -> Vec<(&'static str, &'static str)> {
        let noms = crate::manette::noms_boutons(self.famille_glyphes());
        let mut aides = Vec::new();
        if self.tv.selection.is_some() {
            aides.extend([
                (noms.valider, "Jouer"),
                (noms.options, "Favori"),
                (noms.sauts, "Sauter"),
            ]);
        }
        aides.extend([(noms.menu, "Menu"), (noms.retour, "Quitter le plein écran")]);
        aides
    }

    fn tv_grille(&mut self, ui: &mut egui::Ui, ids: &[u64], actions: &mut Vec<Action>) {
        let p = theme::p();
        if ids.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                let (constat, suite) = self.textes_grille_vide();
                ui.label(RichText::new(constat).size(theme::POLICE_XMB).color(p.fg));
                ui.add_space(theme::ESPACE_S);
                ui.label(
                    RichText::new(suite)
                        .size(theme::POLICE_SECTION)
                        .color(p.fg_muted),
                );
            });
            return;
        }

        // Dès qu'un jeu a une jaquette, les tuiles passent au format portrait.
        let portrait = self.bib.config.jeux.iter().any(|j| j.jaquette.is_some());
        let (cote, hauteur) = if portrait {
            let cote = (ui.available_height() / 3.6).clamp(120.0, 200.0);
            (cote, cote * RATIO_JAQUETTE)
        } else {
            let cote = (ui.available_height() / 2.6).clamp(140.0, 240.0);
            (cote, cote)
        };
        let taille = Vec2::new(cote + 28.0, hauteur + 52.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(12.0);
                let largeur = ui.available_width() - 80.0;
                let colonnes = (((largeur + ECART) / (taille.x + ECART)).floor() as usize).max(1);
                self.tv.colonnes = colonnes;
                let occupe = colonnes as f32 * taille.x + (colonnes - 1) as f32 * ECART;
                let marge = ((ui.available_width() - occupe) / 2.0).max(0.0);

                for ligne in ids.chunks(colonnes) {
                    ui.horizontal(|ui| {
                        ui.add_space(marge);
                        ui.spacing_mut().item_spacing.x = ECART;
                        for &id in ligne {
                            self.tv_tuile(ui, id, taille, portrait, actions);
                        }
                    });
                    ui.add_space(ECART);
                }
                ui.add_space(12.0);
            });
        self.tv.defiler = false;
    }

    fn tv_tuile(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        taille: Vec2,
        portrait: bool,
        actions: &mut Vec<Action>,
    ) {
        let p = theme::p();
        let selectionne = self.tv.selection == Some(id);
        let (rect, reponse) = ui.allocate_exact_size(taille, Sense::click());
        if selectionne && self.tv.defiler {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        // Après le test de visibilité : seules les tuiles affichées copient leur jeu.
        let Some(jeu) = self.bib.jeu(id).cloned() else {
            return;
        };
        let peintre = ui.painter_at(rect.expand(4.0));
        if selectionne {
            peintre.rect_filled(rect, CornerRadius::same(theme::RAYON_L), p.bg_btn);
            peintre.rect_stroke(
                rect,
                CornerRadius::same(theme::RAYON_L),
                Stroke::new(3.0, p.accent),
                egui::StrokeKind::Outside,
            );
        } else if reponse.hovered() {
            peintre.rect_filled(rect, CornerRadius::same(theme::RAYON_L), p.bg_tuile_hover);
        }

        let zone_icone = egui::Rect::from_min_size(
            rect.min + Vec2::new(14.0, 12.0),
            Vec2::new(taille.x - 28.0, taille.y - 52.0),
        );
        let manquant = self.bib.manquants.contains(&id);
        if portrait {
            self.dessiner_jaquette(ui, &jeu, zone_icone, manquant);
        } else {
            self.dessiner_icone(ui, &jeu, zone_icone, manquant);
        }
        marquer_statut(
            &peintre,
            zone_icone.left_top() + Vec2::splat(12.0),
            jeu.statut,
        );

        if jeu.favori {
            peintre.text(
                rect.right_top() + Vec2::new(-10.0, 8.0),
                Align2::RIGHT_TOP,
                "⭐",
                FontId::proportional(20.0),
                p.accent,
            );
        }

        let mut job = ligne_tronquee(
            jeu.nom.clone(),
            FontId::new(17.0, theme::gras()),
            if selectionne { p.fg } else { p.fg_muted },
            rect.width() - 12.0,
            false,
        );
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        peintre.galley(
            egui::pos2(rect.center().x, zone_icone.bottom() + 10.0),
            galley,
            p.fg,
        );

        if reponse.clicked() {
            self.tv.selection = Some(id);
        }
        if reponse.double_clicked() {
            actions.push(Action::Lancer(id));
        }
    }

    fn tv_details(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        let jeu = self.tv.selection.and_then(|id| self.bib.jeu(id)).cloned();
        // La bannière passe sous le texte : sa taille dépend de celui-ci, on
        // réserve donc sa place dans la liste de dessin avant de le poser.
        let mut peintre = ui.painter().clone();
        peintre.set_clip_rect(ui.ctx().content_rect());
        let fond = peintre.add(egui::Shape::Noop);
        let voile_fond = peintre.add(egui::Shape::Noop);
        ui.horizontal(|ui| {
            ui.vertical(|ui| match &jeu {
                Some(j) => {
                    ui.label(
                        RichText::new(&j.nom)
                            .size(theme::POLICE_VUE)
                            .family(theme::gras()),
                    );
                    let resume = if self.est_lance(j.id) {
                        format!("Lancé\u{a0}· {}", resume_jeu(j))
                    } else {
                        resume_jeu(j)
                    };
                    ui.label(RichText::new(resume).size(16.0).color(p.fg_muted));
                    if j.statut != Statut::Aucun {
                        ui.label(RichText::new(j.statut.libelle()).color(couleur_statut(j.statut)));
                    }
                    if !j.tags.is_empty() {
                        ui.label(
                            RichText::new(format!("🏷 {}", j.tags.join("  ·  "))).color(p.fg_muted),
                        );
                    }
                    if !j.notes.is_empty() {
                        ui.label(
                            RichText::new(format!("📝 {}", apercu_notes(&j.notes)))
                                .color(p.fg_muted),
                        );
                    }
                    if self.bib.manquants.contains(&j.id) {
                        ui.label(RichText::new("Exécutable introuvable").color(p.danger));
                    }
                }
                None => {
                    ui.label(
                        RichText::new("Aucune sélection")
                            .size(theme::POLICE_XMB)
                            .color(p.fg_muted),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Dessinées de droite à gauche.
                for (touche, texte) in self.aides_grille().into_iter().rev() {
                    ui.label(RichText::new(texte).color(p.fg));
                    badge(ui, touche);
                    ui.add_space(14.0);
                }
            });
        });

        let texture = jeu.as_ref().and_then(|j| {
            let fichier = j.banniere.as_deref()?;
            self.icones.visuel(j.id, Genre::Banniere, fichier)
        });
        if let Some(t) = texture {
            let cadre = ui.min_rect().expand2(MARGES_DETAILS);
            let uv = icons::uv_couvrir(t.size_vec2(), cadre.size());
            peintre.set(fond, egui::Shape::image(t.id(), cadre, uv, Color32::WHITE));
            let opacite =
                egui::Shape::rect_filled(cadre, CornerRadius::ZERO, voile(p.bg_menu, 190));
            peintre.set(voile_fond, opacite);
        }
    }
}

/// Pastille de touche (« A », « LB », « Entrée »…).
fn badge(ui: &mut egui::Ui, texte: &str) {
    let p = theme::p();
    let galley = ui.painter().layout_no_wrap(
        texte.to_string(),
        FontId::new(theme::POLICE_LISTE, theme::gras()),
        p.fg,
    );
    let (rect, _) = ui.allocate_exact_size(galley.size() + Vec2::new(16.0, 6.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(theme::RAYON_S),
        p.bg_btn_hover,
        Stroke::new(1.0, p.bordure),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.fg);
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::app::essais::{app_de_test, config_de_reference};
    use crate::config::StylePleinEcran;

    #[test]
    fn filtres_et_ordre_des_jeux_en_grille() {
        let mut app = app_de_test("tv", config_de_reference());
        let filtres: Vec<String> = app.filtres_tv().iter().map(|f| format!("{f:?}")).collect();
        assert_eq!(
            filtres,
            [
                "Tous",
                "Favoris",
                "Statut(AJouer)",
                "Statut(EnCours)",
                "Statut(Termine)",
                "Tag(\"Coop\")",
                "Tag(\"Rétro\")",
            ]
        );
        // Favoris en tête, puis les autres, chacun trié par nom. Un filtre
        // hors limites retombe sur « Tous ».
        let attendus: [&[u64]; 8] = [
            &[1, 4, 2, 3],
            &[1, 4],
            &[3],
            &[1],
            &[2],
            &[1, 2],
            &[1],
            &[1, 4, 2, 3],
        ];
        let filtres = app.filtres_tv();
        for (i, attendu) in attendus.iter().enumerate() {
            app.tv.filtre = filtres
                .get(i)
                .cloned()
                .unwrap_or(FiltreTv::Tag("Disparu".into()));
            assert_eq!(app.ids_tv(), *attendu, "filtre {i}");
        }
    }

    #[test]
    fn le_jeu_au_hasard_se_tire_parmi_les_jeux_que_l_ecran_montre() {
        let mut app = app_de_test("tv_hasard", config_de_reference());
        let tous = app.ids_visibles();
        assert!(tous.len() > 2);
        // Bureau : la liste affichée, ici filtrée par la section Favoris.
        app.section = Section::Favoris;
        let favoris = app.ids_visibles();
        assert!(favoris.len() < tous.len());
        assert_eq!(app.ids_a_tirer(), favoris);
        // Menu XMB : toute la bibliothèque, sans les filtres du bureau.
        app.mode_tv = true;
        app.bib.config.style_plein_ecran = StylePleinEcran::Xmb;
        let mut vus = app.ids_a_tirer();
        vus.sort_unstable();
        let mut attendus = app.bib.config.jeux.iter().map(|j| j.id).collect::<Vec<_>>();
        attendus.sort_unstable();
        assert_eq!(vus, attendus);
        // Grille : le filtre de la grille.
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.tv.filtre = FiltreTv::Favoris;
        assert_eq!(app.ids_a_tirer(), app.ids_tv());
        assert!(app.ids_a_tirer().len() < attendus.len());
    }

    #[test]
    fn le_jeu_au_hasard_sans_jeu_previent_et_ne_lance_rien() {
        let mut app = app_de_test("tv_hasard_vide", crate::config::Config::default());
        app.executer(Action::JeuAuHasard, &egui::Context::default());
        assert_eq!(
            app.notification.as_ref().map(|n| n.texte.as_str()),
            Some("Aucun jeu à tirer au hasard.")
        );
        assert!(app.parties.is_empty());
    }

    #[test]
    fn une_image_de_la_grille_ne_calcule_les_filtres_qu_une_fois() {
        let mut app = app_de_test("tv_filtres_une_fois", config_de_reference());
        let ctx = egui::Context::default();
        let mut actions = Vec::new();
        CALCULS_FILTRES.with(|c| c.set(0));
        ctx.run_ui(egui::RawInput::default(), |ui| app.vue_tv(ui, &mut actions))
            .textures_delta
            .clear();
        assert_eq!(CALCULS_FILTRES.with(|c| c.get()), 1);
    }

    #[test]
    fn le_filtre_suit_son_tag_quand_la_liste_des_tags_change() {
        let mut app = app_de_test("tv_filtre_stable", config_de_reference());
        app.tv.filtre = FiltreTv::Tag("Rétro".into());
        assert_eq!(app.ids_tv(), [1]);
        // « Action » se classe avant « Coop » : tous les index suivants glissent.
        app.bib.config.jeux[1].ajouter_tag("Action");
        assert_eq!(app.filtre_tv(), FiltreTv::Tag("Rétro".into()));
        assert_eq!(app.ids_tv(), [1]);
    }

    #[test]
    fn un_filtre_disparu_retombe_sur_tous_et_le_cycle_reste_coherent() {
        let mut app = app_de_test("tv_filtre_disparu", config_de_reference());
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.mode_tv = true;
        app.tv.filtre = FiltreTv::Tag("Rétro".into());
        app.bib.config.supprimer_tag("Rétro");
        assert_eq!(app.filtre_tv(), FiltreTv::Tous);
        // Cycle : Tous -> Favoris, puis retour arrière.
        let ctx = egui::Context::default();
        app.tv.filtre = FiltreTv::Tous;
        app.commande_tv(Commande::FiltreSuivant, &ctx, &mut Vec::new());
        assert_eq!(app.tv.filtre, FiltreTv::Favoris);
        app.commande_tv(Commande::FiltrePrecedent, &ctx, &mut Vec::new());
        assert_eq!(app.tv.filtre, FiltreTv::Tous);
        app.commande_tv(Commande::FiltrePrecedent, &ctx, &mut Vec::new());
        assert_eq!(app.tv.filtre, FiltreTv::Tag("Coop".into()));
    }

    /// Une app en plein écran, style Grille, avec une boîte de dialogue ouverte.
    fn app_grille_avec_dialogue(nom: &str) -> App {
        let mut app = app_de_test(nom, config_de_reference());
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.mode_tv = true;
        app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
        app
    }

    #[test]
    fn grille_une_boite_ouverte_bloque_lancer_et_quitter() {
        let ctx = egui::Context::default();
        let mut app = app_grille_avec_dialogue("tv_dialogue_bloque");
        for commande in [Commande::Valider, Commande::Options, Commande::Parametres] {
            let mut actions = Vec::new();
            app.commande_tv(commande, &ctx, &mut actions);
            assert!(actions.is_empty(), "{commande:?} a produit une action");
            assert!(app.mode_tv, "{commande:?} a quitté le plein écran");
            assert!(app.dialogue.is_some(), "{commande:?} a fermé la boîte");
        }
    }

    #[test]
    fn grille_retour_ferme_la_boite_sans_quitter_le_plein_ecran() {
        let ctx = egui::Context::default();
        let mut app = app_grille_avec_dialogue("tv_dialogue_retour");
        let mut actions = Vec::new();
        app.commande_tv(Commande::Retour, &ctx, &mut actions);
        assert!(app.dialogue.is_none());
        assert!(app.mode_tv, "le premier Retour ne ferme que la boîte");
        assert!(actions.is_empty());

        // Interface libre : Retour quitte à nouveau le plein écran.
        app.commande_tv(Commande::Retour, &ctx, &mut actions);
        assert!(!app.mode_tv);
    }

    /// Une image où un champ de texte a le focus, comme un nom en cours de
    /// correction dans la revue du scan. Renvoie les commandes produites.
    fn commandes_pendant_une_saisie(app: &mut App, touche: Key) -> Vec<Commande> {
        let ctx = egui::Context::default();
        let mut texte = String::from("Neuf");
        let mut image = |app: &mut App, events: Vec<egui::Event>| {
            app.commandes.clear();
            let entree = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(entree, |ui| {
                app.clavier_tv(&ctx);
                ui.text_edit_singleline(&mut texte).request_focus();
            })
            .textures_delta
            .clear();
            std::mem::take(&mut app.commandes)
        };
        image(app, Vec::new());
        image(app, Vec::new());
        image(
            app,
            vec![egui::Event::Key {
                key: touche,
                physical_key: Some(touche),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )
    }

    #[test]
    fn les_touches_tapees_dans_un_champ_ne_pilotent_pas_la_grille() {
        let mut app = app_de_test("tv_saisie", config_de_reference());
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.mode_tv = true;
        for touche in [Key::Backspace, Key::F, Key::P, Key::Space, Key::ArrowLeft] {
            let commandes = commandes_pendant_une_saisie(&mut app, touche);
            assert!(commandes.is_empty(), "{touche:?} : {commandes:?}");
        }
        // Échap reste le moyen de sortir.
        let commandes = commandes_pendant_une_saisie(&mut app, Key::Escape);
        assert_eq!(commandes, [Commande::Retour]);
    }

    /// Une app en plein écran, style Grille.
    fn app_en_grille(nom: &str, config: Config) -> App {
        let mut app = app_de_test(nom, config);
        app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
        app.mode_tv = true;
        app
    }

    #[test]
    fn la_grille_ouvre_le_menu_puis_y_revient_sans_changer_de_style() {
        let ctx = egui::Context::default();
        let mut app = app_en_grille("tv_menu", config_de_reference());
        assert!(app.aides_grille().iter().any(|(_, t)| *t == "Menu"));

        app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
        assert!(app.mode_tv && app.style_xmb(), "le menu remplace la grille");
        assert_eq!(app.bib.config.style_plein_ecran, StylePleinEcran::Grille);

        app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
        assert!(app.mode_tv && !app.style_xmb(), "retour à la grille");
    }

    #[test]
    fn quitter_le_plein_ecran_ou_choisir_la_grille_ferme_le_menu() {
        let ctx = egui::Context::default();
        let mut app = app_en_grille("tv_menu_ferme", config_de_reference());
        app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
        app.basculer_mode_tv(&ctx);
        app.basculer_mode_tv(&ctx);
        assert!(!app.style_xmb(), "le plein écran rouvre sur la grille");

        app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
        app.appliquer_parametre(Parametre::Style(StylePleinEcran::Grille), &ctx);
        assert!(!app.style_xmb());
    }

    #[test]
    fn grille_vide_valider_mene_a_l_ajout_d_un_jeu() {
        let ctx = egui::Context::default();
        let mut app = app_en_grille("tv_vide", Config::default());
        let (_, suite) = app.textes_grille_vide();
        assert!(suite.contains("Entrée"), "{suite}");
        let aides: Vec<&str> = app.aides_grille().into_iter().map(|(_, t)| t).collect();
        assert!(!aides.contains(&"Favori"), "{aides:?}");

        app.commande_tv(Commande::Valider, &ctx, &mut Vec::new());
        assert!(app.style_xmb(), "le menu propose d'ajouter un jeu");
        assert_eq!(app.xmb.position().0, 0, "catégorie Jeux");
    }

    #[test]
    fn navigation_dans_la_grille() {
        // 7 jeux sur 3 colonnes :  0 1 2 / 3 4 5 / 6
        assert_eq!(deplacer(0, 7, 3, Commande::Gauche), 0);
        assert_eq!(deplacer(0, 7, 3, Commande::Droite), 1);
        assert_eq!(deplacer(6, 7, 3, Commande::Droite), 6);
        assert_eq!(deplacer(1, 7, 3, Commande::Bas), 4);
        assert_eq!(deplacer(4, 7, 3, Commande::Bas), 6, "ligne incomplète");
        assert_eq!(deplacer(6, 7, 3, Commande::Bas), 6);
        assert_eq!(deplacer(4, 7, 3, Commande::Haut), 1);
        assert_eq!(deplacer(1, 7, 3, Commande::Haut), 1);
        assert_eq!(deplacer(0, 0, 3, Commande::Bas), 0);
    }
}
