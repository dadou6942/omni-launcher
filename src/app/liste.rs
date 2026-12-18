//! Vue liste de la bibliothèque.

use super::*;

const HAUTEUR_LIGNE: f32 = 54.0;
const TAILLE_ICONE_LIGNE: f32 = 40.0;
const LARGEUR_STATUT: f32 = 110.0;
const LARGEUR_TEMPS: f32 = 110.0;
const LARGEUR_DERNIER: f32 = 150.0;

/// Abscisses (depuis le bord gauche de la ligne) des colonnes affichées.
/// Les moins utiles disparaissent quand la fenêtre rétrécit.
#[derive(Debug, PartialEq)]
struct Colonnes {
    statut: Option<f32>,
    temps: Option<f32>,
    dernier: Option<f32>,
    /// Largeur laissée au nom.
    fin_nom: f32,
}

fn colonnes(largeur: f32) -> Colonnes {
    let mut droite = largeur;
    let mut placer = |seuil: f32, taille: f32| {
        (largeur >= seuil).then(|| {
            droite -= taille;
            droite
        })
    };
    let dernier = placer(760.0, LARGEUR_DERNIER);
    let temps = placer(600.0, LARGEUR_TEMPS);
    let statut = placer(460.0, LARGEUR_STATUT);
    Colonnes {
        statut,
        temps,
        dernier,
        fin_nom: droite,
    }
}

fn texte_coupe(
    ui: &egui::Ui,
    peintre: &egui::Painter,
    pos: egui::Pos2,
    texte: &str,
    largeur: f32,
    police: FontId,
    couleur: Color32,
) {
    let job = ligne_tronquee(texte.to_string(), police, couleur, largeur.max(10.0), true);
    let galley = ui.painter().layout_job(job);
    peintre.galley(pos, galley, couleur);
}

impl App {
    pub(super) fn liste(&mut self, ui: &mut egui::Ui, ids: &[u64], actions: &mut Vec<Action>) {
        let p = theme::p();
        let largeur = ui.available_width();
        let c = colonnes(largeur);

        // Titres des colonnes.
        let (rect, _) = ui.allocate_exact_size(Vec2::new(largeur, 20.0), Sense::hover());
        let peintre = ui.painter();
        let police = FontId::proportional(theme::POLICE_LEGENDE);
        let titre = |x: f32, texte: &str| {
            peintre.text(
                egui::pos2(rect.left() + x, rect.center().y),
                Align2::LEFT_CENTER,
                texte,
                police.clone(),
                p.fg_muted,
            );
        };
        titre(HAUTEUR_LIGNE + 8.0, "Nom");
        if let Some(x) = c.statut {
            titre(x, "Statut");
        }
        if let Some(x) = c.temps {
            titre(x, "Temps de jeu");
        }
        if let Some(x) = c.dernier {
            titre(x, "Dernier lancement");
        }
        ui.add_space(2.0);

        self.colonnes_bureau = 1;
        let espacement = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 2.0;
        for &id in ids {
            self.ligne(ui, id, largeur, &c, actions);
        }
        ui.spacing_mut().item_spacing.y = espacement;
        ui.add_space(14.0);
    }

    fn ligne(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        largeur: f32,
        c: &Colonnes,
        actions: &mut Vec<Action>,
    ) {
        let p = theme::p();
        let manquant = self.bib.manquants.contains(&id);
        let (rect, reponse) =
            ui.allocate_exact_size(Vec2::new(largeur, HAUTEUR_LIGNE), Sense::click());
        if self.defiler_bureau && self.selection == Some(id) {
            ui.scroll_to_rect(rect, None);
            self.defiler_bureau = false;
        }
        if !ui.is_rect_visible(rect) {
            return; // Ligne hors écran : rien à dessiner ni à charger.
        }
        let Some(jeu) = self.bib.jeu(id).cloned() else {
            return;
        };
        let peintre = ui.painter_at(rect);
        if self.est_selectionne(id) {
            peintre.rect_filled(
                rect,
                CornerRadius::same(theme::RAYON_S),
                p.accent.gamma_multiply(0.12),
            );
        } else if reponse.hovered() || reponse.context_menu_opened() {
            peintre.rect_filled(rect, CornerRadius::same(theme::RAYON_S), p.bg_tuile_hover);
        }

        let zone_icone = egui::Rect::from_center_size(
            egui::pos2(rect.left() + HAUTEUR_LIGNE / 2.0, rect.center().y),
            Vec2::splat(TAILLE_ICONE_LIGNE),
        );
        self.dessiner_icone(ui, &jeu, zone_icone, manquant);

        let x_nom = rect.left() + HAUTEUR_LIGNE + 8.0;
        let largeur_nom = rect.left() + c.fin_nom - x_nom - 12.0;
        if self.renommage.as_ref().is_some_and(|r| r.id == id) {
            let zone = egui::Rect::from_min_size(
                egui::pos2(x_nom, rect.top() + 12.0),
                Vec2::new(largeur_nom, 28.0),
            );
            self.champ_renommage(ui, zone, egui::Align2::LEFT_CENTER, actions);
        } else {
            let (y_nom, sous_titre) = if jeu.tags.is_empty() {
                (rect.center().y - 9.0, None)
            } else {
                (rect.top() + 9.0, Some(jeu.tags.join("  ·  ")))
            };
            let police = FontId::new(theme::POLICE_CORPS, theme::gras());
            let couleur = if manquant { p.fg_muted } else { p.fg };
            let pos = egui::pos2(x_nom, y_nom);
            texte_coupe(ui, &peintre, pos, &jeu.nom, largeur_nom, police, couleur);
            if let Some(tags) = sous_titre {
                let pos = egui::pos2(x_nom, y_nom + 20.0);
                let police = FontId::proportional(theme::POLICE_LEGENDE);
                texte_coupe(ui, &peintre, pos, &tags, largeur_nom, police, p.fg_muted);
            }
        }

        let colonne = |x: f32, texte: &str, couleur: Color32| {
            peintre.text(
                egui::pos2(rect.left() + x, rect.center().y),
                Align2::LEFT_CENTER,
                texte,
                FontId::proportional(theme::POLICE_LISTE),
                couleur,
            );
        };
        if let Some(x) = c.statut {
            if manquant {
                colonne(x, "Introuvable", p.danger);
            } else if self.est_lance(id) {
                colonne(x, "▶ Lancé", p.accent);
            } else if jeu.statut != Statut::Aucun {
                colonne(x, jeu.statut.libelle(), couleur_statut(jeu.statut));
            }
        }
        if let Some(x) = c.temps {
            if jeu.temps_jeu > 0 {
                colonne(x, &stats::duree(jeu.temps_jeu), p.fg);
            } else {
                colonne(x, "—", p.fg_muted);
            }
        }
        if let Some(x) = c.dernier {
            match jeu.dernier_lancement {
                Some(t) => colonne(x, &stats::il_y_a(t, maintenant()), p.fg_muted),
                None => colonne(x, "Jamais", p.fg_muted),
            }
        }

        interactions_jeu(reponse, &jeu, actions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toutes_les_colonnes_sur_une_fenetre_large() {
        let c = colonnes(1000.0);
        assert_eq!(c.dernier, Some(850.0));
        assert_eq!(c.temps, Some(740.0));
        assert_eq!(c.statut, Some(630.0));
        assert_eq!(c.fin_nom, 630.0);
    }

    #[test]
    fn les_colonnes_disparaissent_quand_la_fenetre_retrecit() {
        let c = colonnes(650.0);
        assert_eq!(c.dernier, None);
        assert_eq!(c.temps, Some(540.0));
        let c = colonnes(400.0);
        assert_eq!((c.statut, c.temps, c.dernier), (None, None, None));
        assert_eq!(c.fin_nom, 400.0);
    }
}
