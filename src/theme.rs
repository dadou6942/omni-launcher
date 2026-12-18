//! Design tokens : couleurs, espacements, rayons, tailles de police et durées
//! d'animation. Tout le reste de l'interface s'appuie sur ce fichier.
//!
//! La palette active est globale : l'interface la relit à chaque image via
//! [`p`], ce qui permet de changer de thème à la volée.

use crate::config::{Statut, Theme};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use std::sync::{Arc, RwLock};
use std::time::Duration;

/// Espacements.
pub const ESPACE_XS: f32 = 4.0;
pub const ESPACE_S: f32 = 8.0;
pub const ESPACE_M: f32 = 12.0;
pub const ESPACE_L: f32 = 16.0;
pub const ESPACE_XL: f32 = 24.0;
pub const ESPACE_XXL: f32 = 32.0;

/// Marge intérieure des menus (clic droit, listes déroulantes) : 6 px par
/// défaut dans egui, ce qui colle le texte aux bords.
pub const MARGE_MENU: i8 = 10;
/// Marge intérieure des fenêtres et boîtes de dialogue.
pub const MARGE_FENETRE: i8 = 20;
/// Écart vertical entre deux entrées de menu.
pub const ECART_MENU: f32 = 4.0;
/// Largeur minimale du menu d'un jeu.
pub const LARGEUR_MENU_JEU: f32 = 250.0;

/// Rayons d'arrondi.
pub const RAYON_S: u8 = 6;
pub const RAYON_M: u8 = 10;
pub const RAYON_L: u8 = 14;
pub const RAYON_PILULE: u8 = 18;
/// Jaquettes de la grille.
pub const RAYON_TUILE: u8 = 16;
/// Grandes cartes : bannière « Reprendre ».
pub const RAYON_CARTE: u8 = 22;

/// Hauteur des commandes de la barre du haut (recherche, boutons).
pub const HAUTEUR_COMMANDE: f32 = 44.0;
/// Hauteur des boutons « Jouer ».
pub const HAUTEUR_JOUER: f32 = 52.0;
/// Hauteur des puces de filtre.
pub const HAUTEUR_PUCE: f32 = CIBLE_MIN;
/// Côté minimal d'une cible qu'on touche du doigt ou vise à la manette.
pub const CIBLE_MIN: f32 = 44.0;
/// Police des libellés du rail et des petites légendes.
pub const POLICE_MINUSCULE: f32 = 11.0;

/// Tailles de police.
pub const POLICE_PETITE: f32 = 12.5;
pub const POLICE_LEGENDE: f32 = 13.0;
pub const POLICE_CORPS: f32 = 15.0;
pub const POLICE_SECTION: f32 = 18.0;
pub const POLICE_TITRE: f32 = 28.0;
pub const POLICE_XMB: f32 = 22.0;
/// Légendes d'axe des graphiques.
pub const POLICE_AXE: f32 = 11.5;
/// Texte des listes, titre d'une tuile, libellés des graphiques.
pub const POLICE_LISTE: f32 = 14.0;
/// Titre d'une carte des Paramètres ou des Statistiques.
pub const POLICE_CARTE: f32 = 17.0;
/// Nom du jeu dans le panneau de détail.
pub const POLICE_NOM_JEU: f32 = 22.0;
/// Chiffres clés des statistiques.
pub const POLICE_CHIFFRE: f32 = 24.0;
/// Titre d'une vue, nom du jeu sélectionné en plein écran.
pub const POLICE_VUE: f32 = 26.0;

/// Taille de la fenêtre au premier lancement, en points.
pub const TAILLE_FENETRE: [f32; 2] = [1200.0, 800.0];
/// Taille minimale de la fenêtre, en points.
pub const TAILLE_MIN_FENETRE: [f32; 2] = [640.0, 420.0];

/// Largeurs des fenêtres et des champs, en points.
pub const LARGEUR_DIALOGUE: f32 = 480.0;
/// Jaquettes proposées par SteamGridDB, et la carte qui porte chacune.
pub const LARGEUR_VIGNETTE: f32 = 72.0;
pub const LARGEUR_CARTE_RESULTAT: f32 = 118.0;
/// Part de la hauteur de la fenêtre laissée aux résultats avant de défiler.
pub const PART_RESULTATS: f32 = 0.35;
pub const HAUTEUR_MIN_RESULTATS: f32 = 120.0;
/// Fenêtres de progression (scan, récupération des images).
pub const LARGEUR_PROGRESSION: f32 = 420.0;
/// Carte discrète de la récupération des images, en bas à droite.
pub const LARGEUR_CARTE_LOT: f32 = 280.0;
/// Jeux nommés dans la proposition de réparer les voisins d'un jeu déplacé.
pub const VOISINS_AFFICHES: usize = 8;
/// Jeux nommés dans le bilan des images douteuses d'un lot.
pub const DOUTEUX_AFFICHES: usize = 4;
pub const LARGEUR_CHAMP_LONG: f32 = 440.0;
pub const LARGEUR_CHAMP_COURT: f32 = 300.0;
/// Champ « Nouvelle collection ».
pub const LARGEUR_CHAMP_COLLECTION: f32 = 280.0;
/// Fenêtre « Jeux trouvés » d'un scan : largeur, marge gardée autour, place
/// prise par l'en-tête et les boutons, hauteur minimale de la liste, champ du
/// nom, petit espace entre deux blocs.
pub const LARGEUR_REVUE: f32 = 720.0;
pub const MARGE_REVUE: f32 = 60.0;
pub const HAUTEUR_HORS_LISTE_REVUE: f32 = 260.0;
pub const HAUTEUR_MIN_LISTE_REVUE: f32 = 160.0;
pub const LARGEUR_NOM_REVUE: f32 = 220.0;
pub const ESPACE_REVUE: f32 = 6.0;
/// Messages au bas de la fenêtre : distance au bas, marges intérieures, rayon.
pub const MARGE_NOTIFICATION: f32 = 20.0;
pub const MARGE_INTERIEURE_NOTIFICATION: [i8; 2] = [16, 10];
pub const RAYON_NOTIFICATION: u8 = 8;
/// Colonne centrale des vues Paramètres et Statistiques.
pub const LARGEUR_PARAMETRES: f32 = 680.0;
pub const LARGEUR_STATISTIQUES: f32 = 820.0;

/// Durées d'animation, en secondes.
pub const DUREE_RAPIDE: f32 = 0.15;
pub const DUREE_NORMALE: f32 = 0.25;
/// Durée d'un message au bas de la fenêtre ; celui qui propose une action
/// reste le temps de la choisir.
pub const DUREE_NOTIFICATION: Duration = Duration::from_secs(4);
pub const DUREE_NOTIFICATION_ACTION: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg_main: Color32,
    pub bg_btn: Color32,
    pub bg_btn_hover: Color32,
    pub bg_tuile_hover: Color32,
    pub bg_menu: Color32,
    pub accent: Color32,
    pub fg: Color32,
    pub fg_muted: Color32,
    pub bordure: Color32,
    pub danger: Color32,
    /// Vert du statut « Terminé », lisible sur les fonds de ce thème.
    pub termine: Color32,
    pub clair: bool,
}

impl Palette {
    /// Couleur de texte lisible sur un fond de couleur d'accent.
    pub fn sur_accent(&self) -> Color32 {
        texte_sur(self.accent)
    }

    /// Couleur d'un statut. « Aucun » est le seul en gris : « À jouer », un vrai
    /// choix, ne doit pas se confondre avec lui.
    pub fn statut(&self, statut: Statut) -> Color32 {
        match statut {
            Statut::Aucun => self.fg_muted,
            Statut::AJouer => self.fg,
            Statut::EnCours => self.accent,
            Statut::Termine => self.termine,
            Statut::Abandonne => self.danger,
        }
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Thème d'origine, repris de la version Python.
const OMNI: Palette = Palette {
    bg_main: rgb(0x121212),
    bg_btn: rgb(0x2a2a2a),
    bg_btn_hover: rgb(0x3a3a3a),
    bg_tuile_hover: rgb(0x1e1e1e),
    bg_menu: rgb(0x1a1a1a),
    accent: rgb(0xdeff9a),
    fg: Color32::WHITE,
    fg_muted: rgb(0x929292),
    bordure: rgb(0x4a4a4a),
    danger: rgb(0xff7a7a),
    termine: rgb(0x50be78),
    clair: false,
};

const OLED_NOIR: Palette = Palette {
    bg_main: rgb(0x000000),
    bg_btn: rgb(0x1a1a1a),
    bg_btn_hover: rgb(0x2a2a2a),
    bg_tuile_hover: rgb(0x111111),
    bg_menu: rgb(0x0d0d0d),
    accent: rgb(0x4fc3f7),
    fg: rgb(0xf2f2f2),
    fg_muted: rgb(0x8a8a8a),
    bordure: rgb(0x333333),
    danger: rgb(0xff6b6b),
    termine: rgb(0x50be78),
    clair: false,
};

const NORD: Palette = Palette {
    bg_main: rgb(0x2e3440),
    bg_btn: rgb(0x434c5e),
    bg_btn_hover: rgb(0x4c566a),
    bg_tuile_hover: rgb(0x3b4252),
    bg_menu: rgb(0x3b4252),
    accent: rgb(0x88c0d0),
    fg: rgb(0xeceff4),
    fg_muted: rgb(0xb6bdcb),
    bordure: rgb(0x4c566a),
    danger: rgb(0xd57780),
    termine: rgb(0x5cc381),
    clair: false,
};

const DRACULA: Palette = Palette {
    bg_main: rgb(0x282a36),
    bg_btn: rgb(0x44475a),
    bg_btn_hover: rgb(0x565970),
    bg_tuile_hover: rgb(0x343746),
    bg_menu: rgb(0x21222c),
    accent: rgb(0xbd93f9),
    fg: rgb(0xf8f8f2),
    fg_muted: rgb(0xb1b6d4),
    bordure: rgb(0x5a5e78),
    danger: rgb(0xff5555),
    termine: rgb(0x50be78),
    clair: false,
};

const CATPPUCCIN: Palette = Palette {
    bg_main: rgb(0x1e1e2e),
    bg_btn: rgb(0x313244),
    bg_btn_hover: rgb(0x45475a),
    bg_tuile_hover: rgb(0x2a2b3c),
    bg_menu: rgb(0x181825),
    accent: rgb(0xf5c2e7),
    fg: rgb(0xcdd6f4),
    fg_muted: rgb(0x959bb4),
    bordure: rgb(0x45475a),
    danger: rgb(0xf38ba8),
    termine: rgb(0x50be78),
    clair: false,
};

const SYNTHWAVE: Palette = Palette {
    bg_main: rgb(0x1a1033),
    bg_btn: rgb(0x2d1f57),
    bg_btn_hover: rgb(0x3d2b73),
    bg_tuile_hover: rgb(0x26194a),
    bg_menu: rgb(0x211541),
    accent: rgb(0xff4fd8),
    fg: rgb(0xf4eaff),
    fg_muted: rgb(0xa592cc),
    bordure: rgb(0x4a3a80),
    danger: rgb(0xff6b6b),
    termine: rgb(0x50be78),
    clair: false,
};

const CLAIR: Palette = Palette {
    bg_main: rgb(0xf4f5f7),
    bg_btn: rgb(0xe3e5ea),
    bg_btn_hover: rgb(0xd3d6dd),
    bg_tuile_hover: rgb(0xe6e8ec),
    bg_menu: rgb(0xffffff),
    accent: rgb(0x2f6fed),
    fg: rgb(0x1b1d22),
    fg_muted: rgb(0x5f6470),
    bordure: rgb(0xc5c9d2),
    danger: rgb(0xd03030),
    termine: rgb(0x317449),
    clair: true,
};

/// Couleurs d'accent proposées dans le plein écran et la palette.
pub const ACCENTS: [(&str, [u8; 3]); 6] = [
    ("Vert tilleul", [0xde, 0xff, 0x9a]),
    ("Bleu", [0x5a, 0xa9, 0xff]),
    ("Violet", [0xb9, 0x8c, 0xff]),
    ("Rose", [0xff, 0x7e, 0xb6]),
    ("Orange", [0xff, 0xa8, 0x5a]),
    ("Rouge", [0xff, 0x6b, 0x6b]),
];

/// Tailles de tuile proposées dans le plein écran et la palette, en pixels.
pub const TAILLES_TUILE: [f32; 5] = [90.0, 120.0, 140.0, 180.0, 220.0];

pub const TOUS: [Theme; 7] = [
    Theme::Omni,
    Theme::OledNoir,
    Theme::Nord,
    Theme::Dracula,
    Theme::Catppuccin,
    Theme::Synthwave,
    Theme::Clair,
];

pub fn nom(theme: Theme) -> &'static str {
    match theme {
        Theme::Omni => "Omni",
        Theme::OledNoir => "OLED noir",
        Theme::Nord => "Nord",
        Theme::Dracula => "Dracula",
        Theme::Catppuccin => "Catppuccin",
        Theme::Synthwave => "Synthwave",
        Theme::Clair => "Clair",
    }
}

pub fn palette_de(theme: Theme) -> Palette {
    match theme {
        Theme::Omni => OMNI,
        Theme::OledNoir => OLED_NOIR,
        Theme::Nord => NORD,
        Theme::Dracula => DRACULA,
        Theme::Catppuccin => CATPPUCCIN,
        Theme::Synthwave => SYNTHWAVE,
        Theme::Clair => CLAIR,
    }
}

static PALETTE: RwLock<Palette> = RwLock::new(OMNI);

/// Palette active.
pub fn p() -> Palette {
    *PALETTE.read().unwrap_or_else(|e| e.into_inner())
}

/// Noir ou blanc selon la luminance du fond.
pub fn texte_sur(fond: Color32) -> Color32 {
    let lum = 0.2126 * fond.r() as f32 + 0.7152 * fond.g() as f32 + 0.0722 * fond.b() as f32;
    if lum > 140.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Luminance relative d'une couleur sRGB (WCAG 2.1).
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Rapport de contraste WCAG entre deux couleurs, de 1 à 21.
fn contraste(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Seuil WCAG AA pour du texte courant.
const CONTRASTE_MIN: f32 = 4.5;

/// Rapproche un accent choisi à la main du noir, ou du blanc sur un thème
/// sombre, jusqu'à ce qu'il se lise sur les fonds du thème.
pub fn accent_lisible(accent: Color32, palette: &Palette) -> Color32 {
    const PAS: u8 = 50;
    let cible = if palette.clair {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    (0..=PAS)
        .map(|i| accent.lerp_to_gamma(cible, f32::from(i) / f32::from(PAS)))
        .find(|&c| {
            [palette.bg_main, palette.bg_menu]
                .into_iter()
                .all(|fond| contraste(c, fond) >= CONTRASTE_MIN)
        })
        .unwrap_or(cible)
}

/// Famille de police grasse (Segoe UI Bold si disponible).
pub fn gras() -> FontFamily {
    FontFamily::Name("gras".into())
}

/// Polices et espacements : une seule fois au démarrage.
pub fn initialiser(ctx: &egui::Context) {
    charger_polices(ctx);
    ctx.global_style_mut(|s| {
        s.spacing.button_padding = egui::vec2(ESPACE_L, ESPACE_S);
        s.spacing.item_spacing = egui::vec2(ESPACE_M, ESPACE_S);
        s.spacing.menu_margin = egui::Margin::same(MARGE_MENU);
        s.spacing.window_margin = egui::Margin::same(MARGE_FENETRE);
        s.spacing.menu_spacing = ECART_MENU;
        s.animation_time = DUREE_RAPIDE;
        s.spacing.scroll.bar_width = 8.0;
        s.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(POLICE_CORPS),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::proportional(POLICE_CORPS),
        );
        s.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional(POLICE_PETITE),
        );
        s.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(POLICE_TITRE, gras()),
        );
    });
}

/// Applique un thème, avec éventuellement une couleur d'accent personnalisée.
pub fn appliquer(ctx: &egui::Context, theme: Theme, accent_perso: Option<[u8; 3]>) {
    let mut pal = palette_de(theme);
    if let Some([r, g, b]) = accent_perso {
        pal.accent = accent_lisible(Color32::from_rgb(r, g, b), &pal);
    }
    *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = pal;

    let mut v = if pal.clair {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = pal.bg_main;
    v.window_fill = pal.bg_menu;
    v.extreme_bg_color = pal.bg_btn;
    v.faint_bg_color = pal.bg_menu;
    // Peu de bordures : les surfaces se distinguent par leur fond.
    v.window_stroke = Stroke::NONE;
    v.window_corner_radius = CornerRadius::same(RAYON_CARTE);
    v.menu_corner_radius = CornerRadius::same(RAYON_TUILE);
    v.override_text_color = Some(pal.fg);
    v.selection.bg_fill = pal.accent.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, pal.accent);
    v.hyperlink_color = pal.accent;

    let w = &mut v.widgets;
    w.inactive.weak_bg_fill = pal.bg_btn;
    w.inactive.bg_fill = pal.bg_btn;
    w.inactive.bg_stroke = Stroke::NONE;
    w.hovered.weak_bg_fill = pal.bg_btn_hover;
    w.hovered.bg_fill = pal.bg_btn_hover;
    w.hovered.bg_stroke = Stroke::NONE;
    w.active.weak_bg_fill = pal.bg_btn_hover;
    w.active.bg_fill = pal.bg_btn_hover;
    w.active.bg_stroke = Stroke::new(1.0, pal.accent);
    for etat in [
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
        &mut w.noninteractive,
    ] {
        etat.corner_radius = CornerRadius::same(RAYON_M);
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, pal.bg_btn);

    ctx.set_visuals(v);
}

/// Utilise Segoe UI (police de Windows, comme la version Tkinter) si elle
/// existe, en gardant les polices d'egui en secours (émojis, symboles).
fn charger_polices(ctx: &egui::Context) {
    let mut polices = FontDefinitions::default();
    let dossier = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into())
        .join("Fonts");

    let normal = std::fs::read(dossier.join("segoeui.ttf")).ok();
    let gras_data = std::fs::read(dossier.join("segoeuib.ttf")).ok();

    let secours: Vec<String> = polices
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(data) = normal {
        polices
            .font_data
            .insert("segoe".into(), Arc::new(FontData::from_owned(data)));
        if let Some(f) = polices.families.get_mut(&FontFamily::Proportional) {
            f.insert(0, "segoe".into());
        }
    }

    let mut famille_gras = secours.clone();
    if let Some(data) = gras_data {
        polices
            .font_data
            .insert("segoe_gras".into(), Arc::new(FontData::from_owned(data)));
        famille_gras.insert(0, "segoe_gras".into());
    } else if polices.font_data.contains_key("segoe") {
        famille_gras.insert(0, "segoe".into());
    }
    polices.families.insert(gras(), famille_gras);

    ctx.set_fonts(polices);
}

#[cfg(test)]
mod tests {
    /// Les puces de filtre ne repassent pas sous la cible minimale.
    const _: () = assert!(super::HAUTEUR_PUCE >= super::CIBLE_MIN);

    #[test]
    fn l_espace_insecable_a_la_largeur_d_une_espace() {
        // Les textes de l'interface s'en servent avant « : ? ! » et dans « ».
        let ctx = egui::Context::default();
        initialiser(&ctx);
        let mut largeurs = (0.0, 0.0);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mesure = |t: &str| {
                ui.painter()
                    .layout_no_wrap(
                        t.to_string(),
                        egui::FontId::proportional(16.0),
                        Color32::WHITE,
                    )
                    .size()
                    .x
            };
            largeurs = (mesure("a b"), mesure("a\u{a0}b"));
        })
        .textures_delta
        .clear();
        assert!(
            (largeurs.0 - largeurs.1).abs() < 0.5,
            "espace {} contre insécable {}",
            largeurs.0,
            largeurs.1
        );
    }

    #[test]
    fn la_cible_minimale_est_de_44_pixels() {
        assert_eq!(super::CIBLE_MIN, 44.0);
    }

    use super::*;

    #[test]
    fn le_texte_courant_et_attenue_est_lisible_sur_les_fonds_de_chaque_theme() {
        for t in TOUS {
            let p = palette_de(t);
            let fonds = [
                ("principal", p.bg_main),
                ("bouton", p.bg_btn),
                ("tuile survolée", p.bg_tuile_hover),
                ("menu", p.bg_menu),
            ];
            for (nom_fond, fond) in fonds {
                for (texte, couleur) in [("texte", p.fg), ("texte atténué", p.fg_muted)] {
                    let c = contraste(couleur, fond);
                    assert!(
                        c >= CONTRASTE_MIN,
                        "thème {} : {texte} sur {nom_fond} = {c:.2}",
                        nom(t)
                    );
                }
            }
        }
    }

    #[test]
    fn le_vert_termine_est_lisible_sur_chaque_theme() {
        for t in TOUS {
            let p = palette_de(t);
            for (nom_fond, fond) in [
                ("principal", p.bg_main),
                ("tuile survolée", p.bg_tuile_hover),
                ("menu", p.bg_menu),
            ] {
                let c = contraste(p.termine, fond);
                assert!(
                    c >= CONTRASTE_MIN,
                    "thème {} : « Terminé » sur {nom_fond} = {c:.2}",
                    nom(t)
                );
            }
        }
    }

    #[test]
    fn chaque_statut_a_sa_couleur() {
        for t in TOUS {
            let p = palette_de(t);
            for (i, a) in Statut::TOUS.into_iter().enumerate() {
                for b in Statut::TOUS.into_iter().skip(i + 1) {
                    assert_ne!(p.statut(a), p.statut(b), "{} : {a:?}, {b:?}", nom(t));
                }
            }
        }
    }

    #[test]
    fn un_accent_choisi_reste_lisible_sur_chaque_theme() {
        let choisis = ACCENTS.map(|(_, rgb)| rgb);
        let extremes = [[255, 255, 255], [0, 0, 0], [0, 0, 160], [255, 255, 0]];
        for t in TOUS {
            let p = palette_de(t);
            for [r, v, b] in choisis.into_iter().chain(extremes) {
                let accent = accent_lisible(Color32::from_rgb(r, v, b), &p);
                for fond in [p.bg_main, p.bg_menu] {
                    let c = contraste(accent, fond);
                    assert!(c >= CONTRASTE_MIN, "{} : {r} {v} {b} = {c:.2}", nom(t));
                }
            }
        }
    }

    #[test]
    fn un_accent_deja_lisible_ne_change_pas() {
        let tilleul = Color32::from_rgb(0xde, 0xff, 0x9a);
        assert_eq!(accent_lisible(tilleul, &OMNI), tilleul);
        let ajuste = accent_lisible(tilleul, &CLAIR);
        assert_ne!(ajuste, tilleul);
        // Assombri, mais toujours vert.
        assert!(
            ajuste.g() > ajuste.r() && ajuste.r() > ajuste.b(),
            "{ajuste:?}"
        );
    }

    #[test]
    fn texte_lisible_sur_accent() {
        for t in TOUS {
            let pal = palette_de(t);
            let fond = pal.accent;
            let texte = pal.sur_accent();
            assert_ne!(texte, fond, "thème {}", nom(t));
        }
        assert_eq!(
            texte_sur(Color32::from_rgb(0xde, 0xff, 0x9a)),
            Color32::BLACK
        );
        assert_eq!(
            texte_sur(Color32::from_rgb(0x2f, 0x6f, 0xed)),
            Color32::WHITE
        );
    }
}
