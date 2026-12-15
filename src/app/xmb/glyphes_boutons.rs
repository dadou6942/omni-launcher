//! Glyphes des boutons dessinés dans les barres d'aide du XMB (clavier, Xbox, PlayStation).

use super::*;

#[derive(Clone, Copy)]
pub(super) enum Bouton {
    A,
    B,
    X,
    Y,
    Gachettes,
    Start,
    Direction,
}

/// Dessine le glyphe d'un bouton et renvoie sa largeur.
pub(super) fn glyphe(
    peintre: &egui::Painter,
    centre: egui::Pos2,
    b: Bouton,
    famille: Option<FamilleManette>,
) -> f32 {
    let p = theme::p();
    let police = FontId::new(theme::POLICE_LEGENDE, theme::gras());
    let rayon = 13.0;
    let texte_pilule = |t: &str| {
        let galley = peintre.layout_no_wrap(t.to_string(), police.clone(), p.fg);
        let largeur = galley.size().x + 20.0;
        let r = egui::Rect::from_center_size(
            centre + Vec2::new(largeur / 2.0 - rayon, 0.0),
            Vec2::new(largeur, 26.0),
        );
        peintre.rect_filled(r, CornerRadius::same(theme::RAYON_S), p.bg_btn_hover);
        peintre.galley(r.center() - galley.size() / 2.0, galley, p.fg);
        largeur
    };
    match (famille, b) {
        (None, Bouton::Direction) => texte_pilule("Flèches"),
        (Some(_), Bouton::Direction) => texte_pilule("Stick"),
        (None, Bouton::A) => texte_pilule("Entrée"),
        (None, Bouton::B) => texte_pilule("Échap"),
        (None, Bouton::X) => texte_pilule("R"),
        (None, Bouton::Y) => texte_pilule("F"),
        (None, Bouton::Gachettes) => texte_pilule("Q / E"),
        (None, Bouton::Start) => texte_pilule("P"),
        (Some(FamilleManette::Xbox), Bouton::Gachettes) => texte_pilule("LB / RB"),
        (Some(FamilleManette::Xbox), Bouton::Start) => texte_pilule("Menu"),
        (Some(FamilleManette::PlayStation), Bouton::Gachettes) => texte_pilule("L1 / R1"),
        (Some(FamilleManette::PlayStation), Bouton::Start) => texte_pilule("Options"),
        (Some(FamilleManette::Xbox), lettre) => {
            let (t, couleur) = match lettre {
                Bouton::A => ("A", Color32::from_rgb(96, 176, 72)),
                Bouton::B => ("B", Color32::from_rgb(220, 70, 60)),
                Bouton::X => ("X", Color32::from_rgb(64, 130, 220)),
                _ => ("Y", Color32::from_rgb(230, 180, 40)),
            };
            peintre.circle_filled(centre, rayon, couleur);
            peintre.text(centre, Align2::CENTER_CENTER, t, police, Color32::WHITE);
            2.0 * rayon
        }
        (Some(FamilleManette::PlayStation), forme) => {
            peintre.circle_filled(centre, rayon, p.bg_btn_hover);
            let trait_ = |c: Color32| Stroke::new(2.0, c);
            let d = 6.0;
            match forme {
                Bouton::A => {
                    let s = trait_(Color32::from_rgb(120, 170, 240));
                    peintre.line_segment([centre + Vec2::splat(-d), centre + Vec2::splat(d)], s);
                    peintre.line_segment([centre + Vec2::new(-d, d), centre + Vec2::new(d, -d)], s);
                }
                Bouton::B => {
                    peintre.circle_stroke(centre, d, trait_(Color32::from_rgb(235, 90, 90)));
                }
                Bouton::X => {
                    let r = egui::Rect::from_center_size(centre, Vec2::splat(2.0 * d));
                    let s = trait_(Color32::from_rgb(220, 130, 200));
                    peintre.rect_stroke(r, CornerRadius::ZERO, s, egui::StrokeKind::Middle);
                }
                _ => {
                    let points = vec![
                        centre + Vec2::new(0.0, -d),
                        centre + Vec2::new(d, d * 0.8),
                        centre + Vec2::new(-d, d * 0.8),
                    ];
                    peintre.add(egui::Shape::closed_line(
                        points,
                        trait_(Color32::from_rgb(90, 200, 170)),
                    ));
                }
            }
            2.0 * rayon
        }
    }
}
