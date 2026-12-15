//! Mouvement et placement du XMB : ressort de défilement, carrousel, mélange de valeurs.

use super::*;

/// Nouvelle position après un déplacement, bloquée aux extrémités.
pub(super) fn deplacer_focus(focus: usize, n: usize, delta: isize) -> usize {
    if n == 0 {
        return 0;
    }
    (focus as isize + delta).clamp(0, n as isize - 1) as usize
}

/// Position qui rejoint sa cible comme un ressort à amortissement critique.
/// Quand une direction est maintenue, les répétitions de la manette deviennent
/// une vitesse régulière : une animation à durée fixe repartirait à chacune
/// d'elles, et un lissage simple garderait des à-coups.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Lisseur {
    pub(super) pos: f32,
    pub(super) vitesse: f32,
}

impl Lisseur {
    pub(super) fn a(pos: f32) -> Self {
        Self { pos, vitesse: 0.0 }
    }

    /// Solution exacte du ressort : stable quelle que soit la durée de l'image.
    pub(super) fn avancer(&mut self, cible: f32, dt: f32) {
        let amorti = (-RAIDEUR_DEFILEMENT * dt).exp();
        let ecart = self.pos - cible;
        let terme = (self.vitesse + RAIDEUR_DEFILEMENT * ecart) * dt;
        self.vitesse = (self.vitesse - RAIDEUR_DEFILEMENT * terme) * amorti;
        self.pos = cible + (ecart + terme) * amorti;
        if (cible - self.pos).abs() < ECART_ARRIVE && self.vitesse.abs() < VITESSE_ARRIVEE {
            *self = Self::a(cible);
        }
    }
}

/// Une liste de jeux défile à l'horizontale ; les menus restent verticaux.
pub(super) fn est_carrousel(elements: &[Element]) -> bool {
    !elements.is_empty() && elements.iter().all(|e| matches!(e.visuel, Visuel::Jeu(_)))
}

/// Décalage horizontal et échelle d'une jaquette, selon sa distance au focus.
pub(super) fn place_carrousel(distance: f32, largeur: f32) -> (f32, f32) {
    let proche = distance.abs().min(1.0);
    let echelle = melange(1.0, ECHELLE_VOISINE, proche);
    let voisine = largeur * ECHELLE_VOISINE;
    let premier_pas = (largeur + voisine) / 2.0 + ECART_JAQUETTES;
    let decalage = melange(0.0, premier_pas, proche)
        + (distance.abs() - 1.0).max(0.0) * (voisine + ECART_JAQUETTES);
    (decalage * distance.signum(), echelle)
}

/// Lit une couleur « ff8800 » ou « #FF8800 ».
pub(super) fn analyser_couleur(texte: &str) -> Option<[u8; 3]> {
    let t = texte.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let canal = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([canal(0)?, canal(2)?, canal(4)?])
}

pub(super) fn melange(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
