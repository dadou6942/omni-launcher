//! Clavier virtuel : toute saisie de texte reste possible à la manette.

use super::*;

const LIGNES: [&str; 5] = [
    "1234567890",
    "azertyuiop",
    "qsdfghjklm",
    "wxcvbn,.-'",
    "éèêàçùô!?:",
];
/// Page des chiffres et symboles, atteinte par la touche « 123 ».
const LIGNES_SYMBOLES: [&str; 5] = [
    "1234567890",
    "@#&_()=+*/",
    "\"'`;:!?,.-",
    r"[]{}<>\|^~",
    "$€£%°²§¿¡¤",
];
/// Dernière rangée : touches spéciales.
const SPECIALES: [Speciale; 5] = [
    Speciale::Majuscule,
    Speciale::Symboles,
    Speciale::Espace,
    Speciale::Effacer,
    Speciale::Valider,
];
const LONGUEUR_MAX: usize = 2000;
const COTE_TOUCHE: f32 = 58.0;
/// Nombre de caractères que le champ de saisie peut montrer.
const CARACTERES_VISIBLES: usize = 58;

/// Fin du texte tapé qui tient dans le champ. Un texte plus long est coupé au
/// début et préfixé de « … » : sans indice, on croirait avoir tout écrit.
fn fin_du_champ(texte: &str, max: usize) -> String {
    let n = texte.chars().count();
    if n <= max {
        return texte.to_string();
    }
    let fin: String = texte.chars().skip(n - max).collect();
    format!("…{fin}")
}
const ECART_TOUCHE: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Speciale {
    Majuscule,
    Symboles,
    Espace,
    Effacer,
    Valider,
}

impl Speciale {
    fn libelle(self, symboles: bool) -> &'static str {
        match self {
            Speciale::Majuscule => "Maj",
            Speciale::Symboles if symboles => "abc",
            Speciale::Symboles => "123",
            Speciale::Espace => "Espace",
            Speciale::Effacer => "Effacer",
            Speciale::Valider => "Valider",
        }
    }
}

/// Ce que le clavier demande au reste de l'application.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum IssueClavier {
    Continuer,
    Valider,
    Annuler,
}

pub(super) struct Clavier {
    pub(super) titre: String,
    pub(super) texte: String,
    pub(super) saisie: Saisie,
    /// Texte à l'ouverture : Retour ne demande rien tant qu'il n'a pas changé.
    initial: String,
    /// Retour a été pressé sur un texte modifié : un second Retour l'abandonne.
    pub(super) abandon_demande: bool,
    masque: bool,
    ligne: usize,
    colonne: usize,
    majuscule: bool,
    /// Page des symboles affichée à la place des lettres.
    symboles: bool,
}

impl Clavier {
    pub(super) fn nouveau(titre: impl Into<String>, texte: String, saisie: Saisie) -> Self {
        let masque = saisie == Saisie::CleApi;
        Self {
            titre: titre.into(),
            initial: texte.clone(),
            abandon_demande: false,
            texte,
            saisie,
            masque,
            ligne: 1,
            colonne: 0,
            majuscule: false,
            symboles: false,
        }
    }

    fn lignes(&self) -> &'static [&'static str; 5] {
        if self.symboles {
            &LIGNES_SYMBOLES
        } else {
            &LIGNES
        }
    }

    fn colonnes(&self, ligne: usize) -> usize {
        if ligne < LIGNES.len() {
            self.lignes()[ligne].chars().count()
        } else {
            SPECIALES.len()
        }
    }

    fn deplacer(&mut self, c: Commande) {
        let lignes = LIGNES.len() + 1;
        match c {
            Commande::Haut => self.ligne = (self.ligne + lignes - 1) % lignes,
            Commande::Bas => self.ligne = (self.ligne + 1) % lignes,
            Commande::Gauche => {
                let n = self.colonnes(self.ligne);
                self.colonne = (self.colonne.min(n - 1) + n - 1) % n;
            }
            Commande::Droite => {
                let n = self.colonnes(self.ligne);
                self.colonne = (self.colonne.min(n - 1) + 1) % n;
            }
            _ => {}
        }
        self.colonne = self.colonne.min(self.colonnes(self.ligne) - 1);
    }

    fn ecrire(&mut self, c: char) {
        if self.texte.chars().count() >= LONGUEUR_MAX {
            return;
        }
        if self.majuscule && !self.symboles {
            self.texte.extend(c.to_uppercase());
            self.majuscule = false;
        } else {
            self.texte.push(c);
        }
    }

    fn appuyer(&mut self) -> IssueClavier {
        match self.lignes().get(self.ligne) {
            Some(rangee) => {
                if let Some(c) = rangee.chars().nth(self.colonne) {
                    self.ecrire(c);
                }
            }
            None => match SPECIALES[self.colonne] {
                Speciale::Majuscule => self.majuscule = !self.majuscule,
                Speciale::Symboles => self.symboles = !self.symboles,
                Speciale::Espace => self.ecrire(' '),
                Speciale::Effacer => {
                    self.texte.pop();
                }
                Speciale::Valider => return IssueClavier::Valider,
            },
        }
        IssueClavier::Continuer
    }

    pub(super) fn commande(&mut self, c: Commande) -> IssueClavier {
        let confirmait = std::mem::take(&mut self.abandon_demande);
        match c {
            Commande::Haut | Commande::Bas | Commande::Gauche | Commande::Droite => {
                self.deplacer(c)
            }
            Commande::Valider => return self.appuyer(),
            Commande::Retour if self.texte != self.initial && !confirmait => {
                self.abandon_demande = true;
            }
            Commande::Retour => return IssueClavier::Annuler,
            Commande::Recherche => {
                self.texte.pop();
            }
            Commande::Options => self.ecrire(' '),
            Commande::FiltrePrecedent | Commande::FiltreSuivant => {
                self.majuscule = !self.majuscule;
            }
            Commande::Parametres => return IssueClavier::Valider,
            Commande::SautPrecedent | Commande::SautSuivant | Commande::BasculerPleinEcran => {}
        }
        IssueClavier::Continuer
    }

    /// Texte tapé sur un clavier physique, s'il y en a un.
    pub(super) fn recevoir_texte(&mut self, texte: &str) {
        for c in texte.chars().filter(|c| !c.is_control()) {
            self.ecrire(c);
        }
    }

    pub(super) fn dessiner(&self, ui: &mut egui::Ui, zone: egui::Rect) {
        let p = theme::p();
        let peintre = ui.painter_at(zone);
        peintre.rect_filled(zone, CornerRadius::ZERO, voile(p.bg_main, 225));

        let largeur = 10.0 * COTE_TOUCHE + 9.0 * ECART_TOUCHE;
        let x0 = zone.center().x - largeur / 2.0;
        let mut y = zone.top() + zone.height() * 0.16;
        peintre.text(
            egui::pos2(x0, y),
            Align2::LEFT_BOTTOM,
            &self.titre,
            FontId::new(theme::POLICE_XMB, theme::gras()),
            p.fg,
        );
        y += theme::ESPACE_S;

        let champ = egui::Rect::from_min_size(egui::pos2(x0, y), Vec2::new(largeur, 56.0));
        peintre.rect_filled(champ, CornerRadius::same(theme::RAYON_M), p.bg_btn);
        let visible = if self.masque {
            "•".repeat(self.texte.chars().count())
        } else {
            self.texte.replace('\n', " ")
        };
        let fin = fin_du_champ(&visible, CARACTERES_VISIBLES);
        peintre.text(
            champ.left_center() + Vec2::new(theme::ESPACE_L, 0.0),
            Align2::LEFT_CENTER,
            format!("{fin}|"),
            FontId::proportional(theme::POLICE_XMB),
            p.fg,
        );
        if self.abandon_demande {
            peintre.text(
                champ.left_bottom() + Vec2::new(0.0, theme::ESPACE_S),
                Align2::LEFT_TOP,
                "Jeter le texte modifié\u{a0}? Retour de nouveau pour abandonner, un autre bouton pour continuer.",
                FontId::proportional(theme::POLICE_CORPS),
                p.danger,
            );
        }
        y = champ.bottom() + theme::ESPACE_L;

        for (l, rangee) in self.lignes().iter().enumerate() {
            for (c, touche) in rangee.chars().enumerate() {
                let x = x0 + c as f32 * (COTE_TOUCHE + ECART_TOUCHE);
                let r = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::splat(COTE_TOUCHE));
                let texte: String = if self.majuscule && !self.symboles {
                    touche.to_uppercase().collect()
                } else {
                    touche.to_string()
                };
                touche_clavier(&peintre, r, &texte, l == self.ligne && c == self.colonne);
            }
            y += COTE_TOUCHE + ECART_TOUCHE;
        }

        let l_speciale = (largeur - 4.0 * ECART_TOUCHE) / 5.0;
        for (c, s) in SPECIALES.iter().enumerate() {
            let x = x0 + c as f32 * (l_speciale + ECART_TOUCHE);
            let r = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(l_speciale, COTE_TOUCHE));
            let actif = self.ligne == LIGNES.len() && c == self.colonne;
            touche_clavier(&peintre, r, s.libelle(self.symboles), actif);
        }
    }
}

fn touche_clavier(peintre: &egui::Painter, r: egui::Rect, texte: &str, actif: bool) {
    let p = theme::p();
    let (fond, encre) = if actif {
        (p.accent, p.sur_accent())
    } else {
        (p.bg_btn, p.fg)
    };
    peintre.rect_filled(r, CornerRadius::same(theme::RAYON_M), fond);
    peintre.text(
        r.center(),
        Align2::CENTER_CENTER,
        texte,
        FontId::proportional(theme::POLICE_SECTION),
        encre,
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn un_texte_trop_long_est_prefixe_de_points_de_suspension() {
        use super::fin_du_champ;
        assert_eq!(fin_du_champ("court", 10), "court");
        assert_eq!(
            fin_du_champ("0123456789", 10),
            "0123456789",
            "pile au maximum"
        );
        assert_eq!(fin_du_champ("0123456789A", 10), "…123456789A");
        assert_eq!(
            fin_du_champ("éàü€€€", 3),
            "…€€€",
            "coupé aux caractères, pas aux octets"
        );
    }

    use super::*;

    fn clavier() -> Clavier {
        Clavier::nouveau("Test", String::new(), Saisie::Recherche)
    }

    #[test]
    fn taper_une_lettre_et_effacer() {
        let mut c = clavier();
        assert_eq!(c.commande(Commande::Valider), IssueClavier::Continuer);
        assert_eq!(c.texte, "a");
        c.commande(Commande::Droite);
        c.commande(Commande::Valider);
        assert_eq!(c.texte, "az");
        c.commande(Commande::Recherche);
        assert_eq!(c.texte, "a");
        c.commande(Commande::Options);
        assert_eq!(c.texte, "a ");
    }

    #[test]
    fn la_majuscule_ne_vaut_que_pour_une_lettre() {
        let mut c = clavier();
        c.commande(Commande::FiltreSuivant);
        c.commande(Commande::Valider);
        c.commande(Commande::Valider);
        assert_eq!(c.texte, "Aa");
    }

    #[test]
    fn la_navigation_boucle_et_reste_dans_la_rangee() {
        let mut c = clavier();
        c.commande(Commande::Gauche);
        assert_eq!(c.colonne, 9);
        // La rangée spéciale n'a que 5 touches.
        for _ in 0..4 {
            c.commande(Commande::Bas);
        }
        assert_eq!(c.ligne, LIGNES.len());
        assert_eq!(c.colonne, SPECIALES.len() - 1);
        assert_eq!(c.commande(Commande::Valider), IssueClavier::Valider);
        c.commande(Commande::Bas);
        assert_eq!(c.ligne, 0);
    }

    #[test]
    fn la_page_des_symboles_permet_de_taper_un_chemin_ou_une_cle() {
        let mut c = clavier();
        // Rangée des touches spéciales, deuxième touche : « 123 ».
        c.ligne = LIGNES.len();
        c.colonne = 1;
        assert_eq!(SPECIALES[c.colonne].libelle(false), "123");
        c.commande(Commande::Valider);
        assert!(c.symboles);
        assert_eq!(SPECIALES[c.colonne].libelle(true), "abc");
        // « @ » : rangée 1, colonne 0.
        c.ligne = 1;
        c.colonne = 0;
        c.majuscule = true;
        c.commande(Commande::Valider);
        c.ligne = 2;
        c.colonne = 9;
        c.commande(Commande::Valider);
        assert_eq!(c.texte, "@-", "la majuscule ne change pas un symbole");
        // Retour aux lettres.
        c.ligne = LIGNES.len();
        c.colonne = 1;
        c.commande(Commande::Valider);
        assert!(!c.symboles);
        c.ligne = 1;
        c.colonne = 0;
        c.commande(Commande::Valider);
        assert_eq!(c.texte, "@-A", "la majuscule en attente reste valable");
    }

    #[test]
    fn chaque_page_a_cinq_rangees_de_dix_touches() {
        for page in [&LIGNES, &LIGNES_SYMBOLES] {
            assert!(page.iter().all(|r| r.chars().count() == 10));
        }
    }

    #[test]
    fn retour_demande_avant_de_jeter_un_texte_modifie() {
        let mut c = Clavier::nouveau("Test", "Zelda".into(), Saisie::Recherche);
        // Rien n'a changé : Retour abandonne tout de suite.
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Annuler);

        let mut c = Clavier::nouveau("Test", "Zelda".into(), Saisie::Recherche);
        c.commande(Commande::Valider); // tape une lettre
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Continuer);
        assert!(c.abandon_demande);
        // Un autre bouton retire la question ; Retour la repose.
        c.commande(Commande::Droite);
        assert!(!c.abandon_demande);
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Continuer);
        // Un second Retour confirme.
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Annuler);

        // Revenir au texte de départ n'a rien à perdre.
        let mut c = Clavier::nouveau("Test", "ab".into(), Saisie::Recherche);
        c.commande(Commande::Recherche); // efface « b »
        c.commande(Commande::Valider); // retape « a » ou la touche visée
        c.texte = "ab".into();
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Annuler);
    }

    #[test]
    fn annuler_et_valider_depuis_les_boutons() {
        let mut c = clavier();
        assert_eq!(c.commande(Commande::Retour), IssueClavier::Annuler);
        assert_eq!(c.commande(Commande::Parametres), IssueClavier::Valider);
    }

    #[test]
    fn clavier_physique_sans_caracteres_de_controle() {
        let mut c = clavier();
        c.recevoir_texte("é\tb");
        assert_eq!(c.texte, "éb");
    }
}
