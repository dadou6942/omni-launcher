//! Contenu de la bibliothèque : sections, filtres et grille virtualisée.

use super::*;

const ECART_TUILES: f32 = 14.0;

/// Bannière « Reprendre » en tête de la bibliothèque.
const HAUTEUR_REPRENDRE: f32 = 190.0;
const MARGE_REPRENDRE: f32 = 26.0;
const LARGEUR_JOUER: f32 = 140.0;
const POLICE_REPRENDRE: f32 = 34.0;
/// Voile posé sur l'image pour que le texte blanc reste lisible.
const OPACITE_VOILE: u8 = 120;
/// Place autour de l'image d'une tuile : marges latérales, et titre dessous.
pub(super) const MARGE_TUILE: Vec2 = Vec2::new(24.0, 56.0);

/// Nombre de colonnes et taille des tuiles : autant de colonnes que la taille
/// choisie le permet, puis les tuiles s'élargissent pour occuper toute la
/// largeur, sans bande vide à droite.
fn dimensions_grille(largeur: f32, cote: f32, ratio: f32) -> (usize, Vec2) {
    let pas = cote + MARGE_TUILE.x + ECART_TUILES;
    let colonnes = (((largeur + ECART_TUILES) / pas).floor() as usize).max(1);
    let n = colonnes as f32;
    let largeur_tuile = ((largeur - ECART_TUILES * (n - 1.0)) / n).max(cote + MARGE_TUILE.x);
    let cote_reel = largeur_tuile - MARGE_TUILE.x;
    (
        colonnes,
        Vec2::new(largeur_tuile, cote_reel * ratio + MARGE_TUILE.y),
    )
}

/// Jeu voisin de `courant` quand on appuie sur une flèche. `sections` sont les
/// blocs de jeux affichés l'un sous l'autre (favoris, puis autres), chacun
/// rangé sur `colonnes` colonnes ; on passe de l'un à l'autre en montant ou en
/// descendant. Renvoie `courant` s'il n'y a nulle part où aller.
pub(super) fn voisin(
    sections: &[Vec<u64>],
    colonnes: usize,
    courant: u64,
    fleche: Commande,
) -> u64 {
    let colonnes = colonnes.max(1);
    let Some((s, i)) = sections
        .iter()
        .enumerate()
        .find_map(|(s, bloc)| bloc.iter().position(|&id| id == courant).map(|i| (s, i)))
    else {
        return courant;
    };
    let bloc = &sections[s];
    let precedent = || {
        s.checked_sub(1)
            .map(|p| &sections[p])
            .filter(|b| !b.is_empty())
    };
    let suivant = || sections.get(s + 1).filter(|b| !b.is_empty());
    let cible = match fleche {
        Commande::Gauche if i > 0 => Some(bloc[i - 1]),
        Commande::Gauche => precedent().and_then(|b| b.last().copied()),
        Commande::Droite if i + 1 < bloc.len() => Some(bloc[i + 1]),
        Commande::Droite => suivant().map(|b| b[0]),
        Commande::Haut if i >= colonnes => Some(bloc[i - colonnes]),
        Commande::Haut => precedent().map(|b| {
            let derniere_ligne = (b.len() - 1) / colonnes * colonnes;
            b[(derniere_ligne + i % colonnes).min(b.len() - 1)]
        }),
        Commande::Bas if i + colonnes < bloc.len() => Some(bloc[i + colonnes]),
        // Dernière ligne incomplète : on descend sur le dernier jeu.
        Commande::Bas if i / colonnes < (bloc.len() - 1) / colonnes => bloc.last().copied(),
        Commande::Bas => suivant().map(|b| b[(i % colonnes).min(b.len() - 1)]),
        _ => None,
    };
    cible.unwrap_or(courant)
}

impl App {
    /// Les blocs de jeux tels que la bibliothèque les affiche.
    fn sections_visibles(&self) -> Vec<Vec<u64>> {
        let ids = self.ids_visibles();
        if self.section == Section::Tout {
            let (favoris, autres) = self.bib.separer_favoris(&ids);
            vec![favoris, autres]
        } else {
            vec![ids]
        }
    }

    /// Flèche au clavier : déplace la sélection (la première si rien n'est
    /// choisi) et fait défiler jusqu'à elle.
    pub(super) fn deplacer_selection(&mut self, fleche: Commande, actions: &mut Vec<Action>) {
        let sections = self.sections_visibles();
        let colonnes = self.colonnes_bureau;
        let id = match self.selection {
            Some(courant) if sections.iter().any(|b| b.contains(&courant)) => {
                voisin(&sections, colonnes, courant, fleche)
            }
            _ => match sections.iter().flatten().next() {
                Some(&premier) => premier,
                None => return,
            },
        };
        actions.push(Action::Selectionner(id));
        self.defiler_bureau = true;
    }

    /// Jeux affichés, favoris en tête comme à l'écran.
    pub(super) fn ids_visibles(&self) -> Vec<u64> {
        let ids = self.bib.lister(Filtre {
            section: &self.section,
            recherche: &self.recherche,
            statut: self.filtre_statut,
        });
        if self.section == Section::Tout {
            let (favoris, autres) = self.bib.separer_favoris(&ids);
            favoris.into_iter().chain(autres).collect()
        } else {
            ids
        }
    }

    fn titre_page(&self) -> String {
        match &self.section {
            Section::Tout => "Bibliothèque".to_string(),
            Section::Recents => "Récents".to_string(),
            Section::Favoris => "Favoris".to_string(),
            Section::Collection(t) => t.clone(),
            Section::Intelligente(i) => i.libelle().to_string(),
        }
    }

    /// Rangée de filtres par statut.
    fn filtres(&mut self, ui: &mut egui::Ui) {
        let statuts = self.bib.config.statuts();
        if self
            .filtre_statut
            .is_some_and(|f| !statuts.iter().any(|(s, _)| *s == f))
        {
            self.filtre_statut = None;
        }
        if statuts.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::ESPACE_S, theme::ESPACE_S);
            if puce(ui, "Tous", self.filtre_statut.is_none()).clicked() {
                self.filtre_statut = None;
            }
            for (statut, n) in statuts {
                let actif = self.filtre_statut == Some(statut);
                if puce(ui, &format!("{}  {n}", statut.libelle()), actif).clicked() {
                    self.filtre_statut = if actif { None } else { Some(statut) };
                }
            }
        });
        ui.add_space(theme::ESPACE_L);
    }

    fn bibliotheque_vide(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = theme::p();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.25);
            ui.label(
                RichText::new("Aucun jeu dans votre bibliothèque")
                    .size(theme::POLICE_TITRE)
                    .color(p.fg),
            );
            ui.add_space(theme::ESPACE_S);
            ui.label(
                RichText::new("Ajoutez un exécutable, scannez votre dossier de jeux, ou glissez-déposez-les ici.")
                    .color(p.fg_muted),
            );
            ui.add_space(theme::ESPACE_L);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - 400.0) / 2.0).max(0.0));
                let ajouter = egui::Button::new(RichText::new("+  Ajouter un jeu").color(p.sur_accent()))
                    .fill(p.accent);
                if ui.add(ajouter).clicked() {
                    actions.push(Action::Ajouter);
                }
                let scan = egui::Button::new("🗁  Scanner un dossier");
                if ui.add_enabled(self.scan.is_none(), scan).clicked() {
                    actions.push(Action::Scanner);
                }
            });
            ui.add_space(theme::ESPACE_M);
            self.lien_restaurer(ui, actions);
        });
    }

    /// Après une réinstallation : reprendre une sauvegarde, ou un export.
    fn lien_restaurer(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let lien = ui.link("Restaurer ma bibliothèque");
        if lien.clicked() {
            self.rafraichir_sauvegardes();
        }
        let mut choisie = None;
        egui::Popup::menu(&lien).show(|ui| {
            ui.set_min_width(theme::LARGEUR_MENU_JEU);
            for s in self.sauvegardes_utiles() {
                let jeux = crate::texte::nb_jeux(s.nb_jeux.unwrap_or_default());
                let date = sauvegarde::libelle_date(s.date);
                if ui
                    .button(format!("Sauvegarde du {date} ({jeux})"))
                    .clicked()
                {
                    choisie = Some(s);
                }
            }
            if ui.button("Depuis un export…").clicked() {
                actions.push(Action::Importer);
            }
        });
        if let Some(s) = choisie {
            self.dialogue = Some(Dialogue::Restaurer(s));
        }
    }

    /// Sauvegardes qui rendraient au moins un jeu.
    pub(super) fn sauvegardes_utiles(&self) -> Vec<InfoSauvegarde> {
        self.sauvegardes
            .iter()
            .filter(|s| s.nb_jeux.is_some_and(|n| n > 0))
            .cloned()
            .collect()
    }

    pub(super) fn bibliotheque(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let p = theme::p();
        if self.bib.config.jeux.is_empty() {
            self.bibliotheque_vide(ui, actions);
            return;
        }

        let ids = self.ids_visibles();
        let recherche = !self.recherche.trim().is_empty();
        let filtre_actif = recherche || self.filtre_statut.is_some();
        let accueil = self.section == Section::Tout && !filtre_actif;

        self.suivre_vue_du_groupe();
        self.barre_selection(ui, actions);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let marge = egui::Margin::symmetric(theme::ESPACE_XL as i8, 0);
                egui::Frame::new().inner_margin(marge).show(ui, |ui| {
                    if accueil && self.bib.config.afficher_recents {
                        self.reprendre(ui, actions);
                    }
                    ui.horizontal(|ui| {
                        ui.heading(self.titre_page());
                        ui.label(RichText::new(crate::texte::nb_jeux(ids.len())).color(p.fg_muted));
                    });
                    ui.add_space(theme::ESPACE_M);
                    self.filtres(ui);

                    if ids.is_empty() {
                        ui.add_space(theme::ESPACE_XXL);
                        ui.vertical_centered(|ui| {
                            let texte = if recherche {
                                format!(
                                    "Aucun jeu ne correspond à «\u{a0}{}\u{a0}».",
                                    self.recherche.trim()
                                )
                            } else {
                                "Aucun jeu ici pour le moment.".to_string()
                            };
                            ui.label(RichText::new(texte).color(p.fg_muted));
                        });
                    } else if self.section == Section::Tout {
                        let (favoris, autres) = self.bib.separer_favoris(&ids);
                        self.sections_accueil(ui, &favoris, &autres, accueil, recherche, actions);
                    } else {
                        self.afficher_jeux(ui, &ids, actions);
                    }
                    ui.add_space(theme::ESPACE_XL);
                });
            });
    }

    /// Grande bannière du dernier jeu lancé, pour le relancer d'un clic.
    fn reprendre(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Some(jeu) = self
            .bib
            .config
            .recents(1)
            .first()
            .and_then(|&id| self.bib.jeu(id))
            .cloned()
        else {
            return;
        };
        let p = theme::p();
        let (rect, reponse) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), HAUTEUR_REPRENDRE),
            Sense::click(),
        );
        if ui.is_rect_visible(rect) {
            let arrondi = CornerRadius::same(theme::RAYON_CARTE);
            let image = jeu
                .banniere
                .as_deref()
                .and_then(|f| self.icones.visuel(jeu.id, Genre::Banniere, f))
                .or_else(|| {
                    jeu.jaquette
                        .as_deref()
                        .and_then(|f| self.icones.visuel(jeu.id, Genre::Jaquette, f))
                });
            // Sur une image, texte clair sur un voile sombre ; sans image,
            // les couleurs du thème, clair ou sombre.
            let (encre, encre_douce) = match &image {
                Some(t) => {
                    let uv = icons::uv_couvrir(t.size_vec2(), rect.size());
                    egui::Image::new(t)
                        .uv(uv)
                        .corner_radius(arrondi)
                        .paint_at(ui, rect);
                    ui.painter().rect_filled(
                        rect,
                        arrondi,
                        Color32::from_black_alpha(OPACITE_VOILE),
                    );
                    (Color32::WHITE, Color32::from_gray(225))
                }
                None => {
                    ui.painter().rect_filled(rect, arrondi, p.bg_menu);
                    (p.fg, p.fg_muted)
                }
            };
            let peintre = ui.painter_at(rect);
            let gauche = rect.left_bottom() + Vec2::new(MARGE_REPRENDRE, -MARGE_REPRENDRE);
            let meta = peintre.text(
                gauche,
                Align2::LEFT_BOTTOM,
                resume_jeu(&jeu),
                FontId::proportional(theme::POLICE_CORPS),
                encre_douce,
            );
            let nom = peintre.text(
                meta.left_top() - Vec2::new(0.0, theme::ESPACE_XS),
                Align2::LEFT_BOTTOM,
                &jeu.nom,
                FontId::new(POLICE_REPRENDRE, theme::gras()),
                encre,
            );
            peintre.text(
                nom.left_top() - Vec2::new(0.0, theme::ESPACE_XS),
                Align2::LEFT_BOTTOM,
                "REPRENDRE",
                FontId::new(theme::POLICE_PETITE, theme::gras()),
                encre_douce,
            );

            let bouton = egui::Rect::from_min_size(
                rect.right_bottom()
                    - Vec2::new(
                        MARGE_REPRENDRE + LARGEUR_JOUER,
                        MARGE_REPRENDRE + theme::HAUTEUR_JOUER,
                    ),
                Vec2::new(LARGEUR_JOUER, theme::HAUTEUR_JOUER),
            );
            let jouer = egui::Button::new(
                RichText::new("▶  Jouer")
                    .size(theme::POLICE_SECTION)
                    .strong()
                    .color(Color32::from_gray(20)),
            )
            .fill(Color32::WHITE)
            .corner_radius(CornerRadius::same((theme::HAUTEUR_JOUER / 2.0) as u8));
            if ui.put(bouton, jouer).clicked() {
                actions.push(Action::Lancer(jeu.id));
            }
        }
        interactions_jeu(reponse, &jeu, actions);
        ui.add_space(theme::ESPACE_XL);
    }

    fn sections_accueil(
        &mut self,
        ui: &mut egui::Ui,
        favoris: &[u64],
        autres: &[u64],
        accueil: bool,
        recherche: bool,
        actions: &mut Vec<Action>,
    ) {
        let p = theme::p();
        if accueil || !favoris.is_empty() {
            titre_section(ui, "Vos favoris ⭐");
            if favoris.is_empty() {
                ui.label(
                    RichText::new(
                        "Aucun favori pour le moment. Clic droit sur un jeu ➔ Ajouter aux favoris.",
                    )
                    .italics()
                    .color(p.fg_muted),
                );
                ui.add_space(theme::ESPACE_L);
            } else {
                self.afficher_jeux(ui, favoris, actions);
            }
        }
        if !autres.is_empty() {
            ui.add_space(theme::ESPACE_M);
            let titre = match self.filtre_statut {
                _ if recherche => "Résultats",
                Some(s) => s.libelle(),
                None => "Autres jeux",
            };
            titre_section(ui, titre);
            self.afficher_jeux(ui, autres, actions);
        }
    }

    fn afficher_jeux(&mut self, ui: &mut egui::Ui, ids: &[u64], actions: &mut Vec<Action>) {
        match self.bib.config.affichage {
            Affichage::Grille | Affichage::Jaquettes => self.grille(ui, ids, actions),
            Affichage::Liste => self.liste(ui, ids, actions),
        }
    }

    /// Seules les rangées visibles sont construites : la place des autres est
    /// réservée, ce qui garde un défilement fluide sur une grande bibliothèque.
    fn grille(&mut self, ui: &mut egui::Ui, ids: &[u64], actions: &mut Vec<Action>) {
        let ratio = match self.bib.config.affichage {
            Affichage::Jaquettes => RATIO_JAQUETTE,
            Affichage::Grille | Affichage::Liste => 1.0,
        };
        let largeur = ui.available_width();
        let (colonnes, taille) = dimensions_grille(largeur, self.bib.config.taille_tuile, ratio);
        self.colonnes_bureau = colonnes;

        for ligne in ids.chunks(colonnes) {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(largeur, taille.y), Sense::hover());
            if self.defiler_bureau && self.selection.is_some_and(|s| ligne.contains(&s)) {
                ui.scroll_to_rect(rect, None);
                self.defiler_bureau = false;
            }
            if ui.is_rect_visible(rect) {
                let cadre = egui::UiBuilder::new()
                    .id_salt(("rangee", ligne[0]))
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Min));
                let mut rangee = ui.new_child(cadre);
                rangee.spacing_mut().item_spacing.x = ECART_TUILES;
                for &id in ligne {
                    self.tuile(&mut rangee, id, taille, actions);
                }
            }
            ui.add_space(ECART_TUILES);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocs() -> Vec<Vec<u64>> {
        // 4 colonnes : favoris [1 2 3 4 / 5 6], autres [7 8 9 10 / 11].
        vec![vec![1, 2, 3, 4, 5, 6], vec![7, 8, 9, 10, 11]]
    }

    #[test]
    fn les_fleches_deplacent_dans_la_grille_et_d_un_bloc_a_l_autre() {
        let b = blocs();
        let v = |id, f| voisin(&b, 4, id, f);
        assert_eq!(v(1, Commande::Droite), 2);
        assert_eq!(v(1, Commande::Gauche), 1, "rien avant le premier jeu");
        assert_eq!(v(4, Commande::Droite), 5, "fin de ligne : ligne suivante");
        assert_eq!(v(5, Commande::Gauche), 4);
        assert_eq!(v(2, Commande::Bas), 6);
        assert_eq!(v(3, Commande::Bas), 6, "dernière ligne incomplète");
        assert_eq!(v(6, Commande::Haut), 2);
        // D'un bloc à l'autre, en gardant la colonne.
        assert_eq!(v(6, Commande::Bas), 8);
        assert_eq!(v(5, Commande::Bas), 7);
        assert_eq!(v(8, Commande::Haut), 6);
        assert_eq!(v(7, Commande::Haut), 5);
        assert_eq!(v(6, Commande::Droite), 7);
        assert_eq!(v(7, Commande::Gauche), 6);
        assert_eq!(v(11, Commande::Bas), 11, "rien sous le dernier jeu");
        assert_eq!(v(9, Commande::Bas), 11, "dernière ligne incomplète");
        assert_eq!(v(11, Commande::Haut), 7);
        assert_eq!(v(1, Commande::Haut), 1);
    }

    #[test]
    fn en_liste_une_seule_colonne() {
        let b = vec![vec![1, 2, 3]];
        assert_eq!(voisin(&b, 1, 1, Commande::Bas), 2);
        assert_eq!(voisin(&b, 1, 3, Commande::Haut), 2);
        assert_eq!(voisin(&b, 1, 3, Commande::Bas), 3);
        assert_eq!(voisin(&b, 1, 9, Commande::Bas), 9, "jeu inconnu");
    }

    #[test]
    fn une_fleche_sans_selection_choisit_le_premier_jeu_affiche() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("fleche_premier", config_de_reference());
        let mut actions = Vec::new();
        app.deplacer_selection(Commande::Bas, &mut actions);
        let attendu = app.ids_visibles()[0];
        assert!(matches!(actions[..], [Action::Selectionner(id)] if id == attendu));
        assert!(app.defiler_bureau);
    }

    #[test]
    fn tuiles_occupent_toute_la_largeur() {
        let largeur = 1100.0;
        let (colonnes, taille) = dimensions_grille(largeur, 140.0, 1.5);
        assert_eq!(colonnes, 6);
        let occupe = taille.x * colonnes as f32 + ECART_TUILES * (colonnes as f32 - 1.0);
        assert!((occupe - largeur).abs() < 0.01, "{occupe}");
        // L'image garde ses proportions en s'élargissant.
        let cote = taille.x - MARGE_TUILE.x;
        assert!(cote >= 140.0);
        assert!((taille.y - MARGE_TUILE.y - cote * 1.5).abs() < 0.01);
    }

    #[test]
    fn fenetre_etroite_garde_une_colonne() {
        let (colonnes, taille) = dimensions_grille(100.0, 140.0, 1.0);
        assert_eq!(colonnes, 1);
        assert_eq!(taille.x, 140.0 + MARGE_TUILE.x);
    }
}
