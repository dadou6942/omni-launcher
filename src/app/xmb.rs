//! Menu plein écran façon XMB : une barre horizontale de catégories et une
//! liste verticale. Tout s'utilise à la manette, sans souris ni clavier.

mod clavier;
mod dessin;
mod effets;
mod fichiers;
mod fond;
mod pages;

use super::*;
use crate::config::{Glyphes, StylePleinEcran};
use crate::manette::FamilleManette;
use crate::sons::{self, Son};
use clavier::{Clavier, IssueClavier};
use fichiers::EntreeFichier;
use pages::{ACTIONS_REVUE, But, Effet, Element, Interne, Page, Saisie, Visuel};
use std::path::Path;

const CATEGORIES: [Categorie; 6] = [
    Categorie::Jeux,
    Categorie::Recents,
    Categorie::Favoris,
    Categorie::Collections,
    Categorie::Parametres,
    Categorie::Quitter,
];
/// Position de la catégorie Paramètres, retrouvée dans `CATEGORIES` : réordonner
/// la liste ne casse rien, et la retirer ne compile plus.
const INDEX_PARAMETRES: usize = {
    let mut i = 0;
    while i < CATEGORIES.len() {
        if matches!(CATEGORIES[i], Categorie::Parametres) {
            break;
        }
        i += 1;
    }
    assert!(i < CATEGORIES.len(), "la catégorie Paramètres a disparu");
    i
};
/// Position de « Annuler » parmi les actions de la revue (la dernière).
const INDEX_ANNULER_REVUE: usize = ACTIONS_REVUE - 1;

const ECART_CATEGORIES: f32 = 170.0;
const HAUTEUR_ELEMENT: f32 = 76.0;
/// Raideur du défilement : un appui s'installe en un peu plus de 200 ms.
const RAIDEUR_DEFILEMENT: f32 = 18.0;
/// En deçà de ces écarts, le défilement est considéré comme arrivé.
const ECART_ARRIVE: f32 = 0.002;
const VITESSE_ARRIVEE: f32 = 0.02;
/// Taille des jaquettes voisines par rapport à celle mise en avant.
const ECHELLE_VOISINE: f32 = 0.58;
const ECART_JAQUETTES: f32 = 28.0;
/// Hauteur plancher d'une jaquette, sur une toute petite fenêtre.
const HAUTEUR_JAQUETTE_MIN: f32 = 240.0;
/// Place réservée sous la jaquette pour le nom et les détails du jeu.
const HAUTEUR_LEGENDE: f32 = 86.0;
pub(super) const HAUTEUR_BARRE_AIDE: f32 = 64.0;
/// Les vagues sont lentes : 30 images par seconde suffisent et ménagent le processeur.
const INTERVALLE_VAGUES: Duration = Duration::from_millis(33);
/// Sans aucune entrée pendant ce délai, le fond s'immobilise : plus d'image à
/// 30 par seconde pour un menu que personne ne regarde.
const DELAI_VEILLE_FOND: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Categorie {
    Jeux,
    Recents,
    Favoris,
    Collections,
    Parametres,
    Quitter,
}

impl Categorie {
    fn libelle(self) -> &'static str {
        match self {
            Categorie::Jeux => "Jeux",
            Categorie::Recents => "Récents",
            Categorie::Favoris => "Favoris",
            Categorie::Collections => "Collections",
            Categorie::Parametres => "Paramètres",
            Categorie::Quitter => "Quitter",
        }
    }

    fn icone(self) -> &'static str {
        match self {
            Categorie::Jeux => "🎮",
            Categorie::Recents => "🕑",
            Categorie::Favoris => "⭐",
            Categorie::Collections => "🏷",
            Categorie::Parametres => "⚙",
            Categorie::Quitter => "×",
        }
    }
}

struct Niveau {
    page: Page,
    focus: usize,
}

#[derive(Default)]
pub(super) struct EtatXmb {
    categorie: usize,
    /// Élément focalisé de chaque catégorie.
    focus: [usize; CATEGORIES.len()],
    /// Sous-pages ouvertes, la dernière étant affichée.
    pile: Vec<Niveau>,
    clavier: Option<Clavier>,
    /// Jeu à retrouver dès que possible (fin de partie).
    focus_voulu: Option<u64>,
    /// Dernier dossier lu, pour ne pas relire le disque à chaque image.
    fichiers: Option<(Option<PathBuf>, Arc<Vec<EntreeFichier>>)>,
    /// Lecture d'un dossier en cours dans un fil : un lecteur réseau absent
    /// ne doit pas geler l'interface.
    lecture_fichiers: Option<(Option<PathBuf>, Receiver<Vec<EntreeFichier>>)>,
    /// Position affichée de la liste, qui rejoint le focus en continu.
    pos_liste: Lisseur,
    pos_categorie: Lisseur,
    /// Liste affichée : en changer replace la position sans animation.
    cle_liste: (usize, usize),
    /// Dernière entrée de l'utilisateur (temps d'egui) ; `None` depuis l'entrée
    /// en plein écran, la veille repart alors de zéro.
    derniere_activite: Option<f64>,
    /// Ce que l'utilisateur voyait à la dernière image : une manette qui
    /// change la sélection compte comme une entrée.
    signature_activite: (usize, usize, usize),
    /// Temps figé du fond pendant la veille.
    temps_fige: Option<f32>,
}

impl EtatXmb {
    /// Catégorie et élément focalisé, pour vérifier qu'une commande n'a rien déplacé.
    #[cfg(test)]
    pub(super) fn position(&self) -> (usize, usize) {
        (self.categorie, self.focus_courant())
    }

    /// Repart d'un menu actif (entrée en plein écran).
    pub(super) fn reveiller(&mut self) {
        self.derniere_activite = None;
        self.temps_fige = None;
    }

    /// Note l'activité de cette image ; `true` si le fond doit rester immobile.
    fn fond_en_veille(
        &mut self,
        signature: (usize, usize, usize),
        entree: bool,
        maintenant: f64,
    ) -> bool {
        let derniere = self.derniere_activite.unwrap_or(maintenant);
        let derniere = if entree || signature != self.signature_activite {
            maintenant
        } else {
            derniere
        };
        self.signature_activite = signature;
        self.derniere_activite = Some(derniere);
        maintenant - derniere >= DELAI_VEILLE_FOND.as_secs_f64()
    }

    pub(super) fn retrouver_jeu(&mut self, id: u64) {
        self.focus_voulu = Some(id);
    }

    fn focus_courant(&self) -> usize {
        match self.pile.last() {
            Some(n) => n.focus,
            None => self.focus[self.categorie],
        }
    }

    fn definir_focus(&mut self, focus: usize) {
        match self.pile.last_mut() {
            Some(n) => n.focus = focus,
            None => self.focus[self.categorie] = focus,
        }
    }

    fn changer_categorie(&mut self, delta: isize) {
        let n = CATEGORIES.len() as isize;
        self.categorie = (self.categorie as isize + delta).rem_euclid(n) as usize;
        self.pile.clear();
    }

    fn ouvrir(&mut self, page: Page) {
        self.pile.push(Niveau { page, focus: 0 });
    }

    /// Les confirmations et la revue d'un scan restent dans la pile : une page
    /// peut s'ouvrir par-dessus (choisir un fichier pour localiser un jeu).
    fn synchroniser(&mut self, dialogue: bool, revue: bool) {
        self.pile.retain(|n| match n.page {
            Page::Dialogue => dialogue,
            Page::Revue => revue,
            _ => true,
        });
        let present = |e: &Self, page: Page| e.pile.iter().any(|n| n.page == page);
        if revue && !present(self, Page::Revue) {
            self.ouvrir(Page::Revue);
        }
        if dialogue && !present(self, Page::Dialogue) {
            self.ouvrir(Page::Dialogue);
        }
    }

    /// Une confirmation ou une revue attend une réponse explicite.
    fn page_bloquante(&self) -> bool {
        self.pile
            .iter()
            .any(|n| matches!(n.page, Page::Dialogue | Page::Revue))
    }

    fn cache_fichiers(&self, dossier: Option<&Path>) -> Option<Arc<Vec<EntreeFichier>>> {
        let (cle, entrees) = self.fichiers.as_ref()?;
        (cle.as_deref() == dossier).then(|| Arc::clone(entrees))
    }

    fn memoriser_fichiers(
        &mut self,
        dossier: Option<&Path>,
        entrees: Vec<EntreeFichier>,
    ) -> Arc<Vec<EntreeFichier>> {
        let entrees = Arc::new(entrees);
        self.fichiers = Some((dossier.map(Path::to_path_buf), Arc::clone(&entrees)));
        entrees
    }

    /// Oublie le dernier dossier lu et toute lecture en cours.
    fn oublier_fichiers(&mut self) {
        self.fichiers = None;
        self.lecture_fichiers = None;
    }

    /// Contenu d'un dossier (ou la liste des lecteurs si `dossier` est `None`).
    /// Le disque n'est lu que dans un fil : tant que la réponse n'est pas
    /// arrivée, renvoie `None` et l'appelant affiche une ligne d'attente.
    fn entrees_fichiers(
        &mut self,
        dossier: Option<&Path>,
        extensions: &'static [&'static str],
    ) -> Option<Arc<Vec<EntreeFichier>>> {
        if let Some(entrees) = self.cache_fichiers(dossier) {
            return Some(entrees);
        }
        if let Some((cle, reception)) = &self.lecture_fichiers
            && cle.as_deref() == dossier
        {
            return match reception.try_recv() {
                Ok(entrees) => {
                    self.lecture_fichiers = None;
                    Some(self.memoriser_fichiers(dossier, entrees))
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.lecture_fichiers = None;
                    Some(self.memoriser_fichiers(dossier, Vec::new()))
                }
            };
        }
        let (tx, reception) = std::sync::mpsc::channel();
        let a_lire = dossier.map(Path::to_path_buf);
        let lecture = a_lire.clone();
        let lancement = std::thread::Builder::new()
            .name("fichiers".into())
            .spawn(move || {
                let _ = tx.send(match lecture {
                    Some(d) => fichiers::lister(&d, extensions),
                    None => fichiers::lecteurs(),
                });
            });
        if journal::noter("Lecture d'un dossier", lancement).is_err() {
            // Sans fil, mieux vaut un gel qu'un navigateur vide.
            let entrees = match dossier {
                Some(d) => fichiers::lister(d, extensions),
                None => fichiers::lecteurs(),
            };
            return Some(self.memoriser_fichiers(dossier, entrees));
        }
        self.lecture_fichiers = Some((a_lire, reception));
        None
    }
}

/// Nouvelle position après un déplacement, bloquée aux extrémités.
fn deplacer_focus(focus: usize, n: usize, delta: isize) -> usize {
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
struct Lisseur {
    pos: f32,
    vitesse: f32,
}

impl Lisseur {
    fn a(pos: f32) -> Self {
        Self { pos, vitesse: 0.0 }
    }

    /// Solution exacte du ressort : stable quelle que soit la durée de l'image.
    fn avancer(&mut self, cible: f32, dt: f32) {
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
fn est_carrousel(elements: &[Element]) -> bool {
    !elements.is_empty() && elements.iter().all(|e| matches!(e.visuel, Visuel::Jeu(_)))
}

/// Décalage horizontal et échelle d'une jaquette, selon sa distance au focus.
fn place_carrousel(distance: f32, largeur: f32) -> (f32, f32) {
    let proche = distance.abs().min(1.0);
    let echelle = melange(1.0, ECHELLE_VOISINE, proche);
    let voisine = largeur * ECHELLE_VOISINE;
    let premier_pas = (largeur + voisine) / 2.0 + ECART_JAQUETTES;
    let decalage = melange(0.0, premier_pas, proche)
        + (distance.abs() - 1.0).max(0.0) * (voisine + ECART_JAQUETTES);
    (decalage * distance.signum(), echelle)
}

/// Lit une couleur « ff8800 » ou « #FF8800 ».
fn analyser_couleur(texte: &str) -> Option<[u8; 3]> {
    let t = texte.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let canal = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    Some([canal(0)?, canal(2)?, canal(4)?])
}

fn melange(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy)]
enum Bouton {
    A,
    B,
    X,
    Y,
    Gachettes,
    Start,
    Direction,
}

/// Dessine le glyphe d'un bouton et renvoie sa largeur.
fn glyphe(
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

impl App {
    pub(super) fn style_xmb(&self) -> bool {
        self.bib.config.style_plein_ecran == StylePleinEcran::Xmb
    }

    fn son(&self, son: Son) {
        if self.bib.config.sons {
            sons::jouer(son);
        }
    }

    pub(super) fn famille_glyphes(&self) -> Option<FamilleManette> {
        match self.bib.config.glyphes {
            Glyphes::Xbox => Some(FamilleManette::Xbox),
            Glyphes::PlayStation => Some(FamilleManette::PlayStation),
            Glyphes::Auto => self.manette_connectee.as_ref().map(|(_, f)| *f),
        }
    }

    fn elements_courants(&mut self) -> Vec<Element> {
        match self.xmb.pile.last().map(|n| n.page.clone()) {
            Some(page) => self.elements_page(&page),
            None => self.elements_categorie(CATEGORIES[self.xmb.categorie]),
        }
    }

    /// Les confirmations et la revue d'un scan deviennent des pages du menu.
    fn synchroniser_xmb(&mut self) {
        let avant = self.xmb.pile.last().map(|n| n.page.clone());
        self.xmb
            .synchroniser(self.dialogue.is_some(), self.revue.is_some());
        // Une confirmation qui vient de s'ouvrir démarre sur sa première ligne
        // actionnable, pas sur la ligne d'information qui pose la question.
        let apres = self.xmb.pile.last().map(|n| n.page.clone());
        if apres != avant && matches!(apres, Some(Page::Dialogue | Page::Revue)) {
            let premier = self
                .elements_courants()
                .iter()
                .position(|e| !matches!(e.effet, Effet::Aucun))
                .unwrap_or(0);
            self.xmb.definir_focus(premier);
        }
        // Un jeu retiré emporte les pages qui le concernent.
        let jeux = &self.bib;
        self.xmb.pile.retain(|n| match n.page {
            Page::OptionsJeu(id)
            | Page::StatutJeu(id)
            | Page::TagsJeu(id)
            | Page::ImagesJeu(id) => jeux.jeu(id).is_some(),
            _ => true,
        });
    }

    /// Quitte toutes les pages ouvertes : leur état ne doit pas survivre.
    pub(super) fn sortir_pages(&mut self) {
        let en_recherche = self.xmb.pile.iter().any(|n| n.page == Page::Recherche);
        if en_recherche {
            self.recherche.clear();
        }
        if !self.edition_visuels.as_ref().is_some_and(|e| e.occupe()) {
            self.edition_visuels = None;
        }
        self.xmb.pile.clear();
        self.xmb.clavier = None;
        self.xmb.oublier_fichiers();
    }

    /// Replace le focus sur un jeu après une partie.
    fn appliquer_focus_voulu(&mut self, elements: &[Element]) -> bool {
        let Some(id) = self.xmb.focus_voulu else {
            return false;
        };
        if let Some(i) = elements.iter().position(|e| e.visuel == Visuel::Jeu(id)) {
            self.xmb.definir_focus(i);
            self.xmb.focus_voulu = None;
            return false;
        }
        if self.dialogue.is_some() || self.revue.is_some() {
            return false;
        }
        // Le jeu n'est pas dans cette liste : retour à la liste complète.
        self.xmb.focus_voulu = None;
        if self.bib.jeu(id).is_none() {
            return false;
        }
        self.xmb.pile.clear();
        self.xmb.categorie = 0;
        self.xmb.focus_voulu = Some(id);
        true
    }

    fn fermer_page(&mut self) {
        match self.xmb.pile.last().map(|n| n.page.clone()) {
            Some(Page::Dialogue) => self.fermer_dialogue(),
            // B ne jette pas d'un coup les noms corrigés et les cases cochées :
            // il amène d'abord sur « Annuler », un second B annule.
            Some(Page::Revue) if self.xmb.focus_courant() != INDEX_ANNULER_REVUE => {
                self.xmb.definir_focus(INDEX_ANNULER_REVUE);
            }
            Some(Page::Revue) => self.revue = None,
            Some(Page::Recherche) => {
                self.recherche.clear();
                self.xmb.pile.pop();
            }
            Some(Page::ImagesJeu(_)) => {
                if !self.edition_visuels.as_ref().is_some_and(|e| e.occupe()) {
                    self.edition_visuels = None;
                }
                self.xmb.pile.pop();
            }
            Some(_) => {
                self.xmb.pile.pop();
            }
            None => {}
        }
    }

    /// Ferme les navigateurs de fichiers ouverts.
    fn fermer_fichiers(&mut self) {
        while matches!(
            self.xmb.pile.last(),
            Some(Niveau {
                page: Page::Fichiers(..),
                ..
            })
        ) {
            self.xmb.pile.pop();
        }
        self.xmb.oublier_fichiers();
    }

    pub(super) fn commande_xmb(
        &mut self,
        c: Commande,
        ctx: &egui::Context,
        actions: &mut Vec<Action>,
    ) {
        if let Some(clavier) = &mut self.xmb.clavier {
            let issue = clavier.commande(c);
            match issue {
                IssueClavier::Continuer => self.son(Son::Deplacement),
                IssueClavier::Annuler => {
                    self.xmb.clavier = None;
                    self.son(Son::Retour);
                }
                IssueClavier::Valider => {
                    if let Some(clavier) = self.xmb.clavier.take() {
                        self.son(Son::Validation);
                        self.appliquer_saisie(clavier.saisie, clavier.texte, ctx);
                    }
                }
            }
            return;
        }
        // Scan ou récupération en cours : seul Retour agit, pour annuler.
        if self.scan.is_some() || self.lot_en_cours() {
            if c == Commande::Retour {
                self.annuler_taches();
            }
            return;
        }

        self.synchroniser_xmb();
        let elements = self.elements_courants();
        let focus = self
            .xmb
            .focus_courant()
            .min(elements.len().saturating_sub(1));
        let a_pile = !self.xmb.pile.is_empty();
        let bloque = self.xmb.page_bloquante();
        let bouger = |etat: &mut EtatXmb, delta| {
            let nouveau = deplacer_focus(focus, elements.len(), delta);
            etat.definir_focus(nouveau);
            nouveau != focus
        };
        let carrousel = est_carrousel(&elements);
        match c {
            Commande::Gauche | Commande::Droite if carrousel => {
                let delta = if c == Commande::Gauche { -1 } else { 1 };
                if bouger(&mut self.xmb, delta) {
                    self.son(Son::Deplacement);
                }
            }
            Commande::Haut | Commande::Bas if carrousel => {
                if !a_pile {
                    self.xmb
                        .changer_categorie(if c == Commande::Haut { -1 } else { 1 });
                    self.son(Son::Deplacement);
                }
            }
            Commande::Haut | Commande::Bas => {
                let delta = if c == Commande::Haut { -1 } else { 1 };
                if bouger(&mut self.xmb, delta) {
                    self.son(Son::Deplacement);
                }
            }
            Commande::Gauche | Commande::Droite if !a_pile => {
                self.xmb
                    .changer_categorie(if c == Commande::Gauche { -1 } else { 1 });
                self.son(Son::Deplacement);
            }
            Commande::Gauche if !bloque => {
                self.fermer_page();
                self.son(Son::Retour);
            }
            Commande::Gauche | Commande::Droite => {}
            Commande::FiltrePrecedent | Commande::FiltreSuivant | Commande::Parametres
                if bloque => {}
            Commande::FiltrePrecedent | Commande::FiltreSuivant => {
                let delta = if c == Commande::FiltrePrecedent {
                    -1
                } else {
                    1
                };
                self.sortir_pages();
                self.xmb.changer_categorie(delta);
                self.son(Son::Deplacement);
            }
            Commande::Valider => {
                if let Some(e) = elements.get(focus).cloned() {
                    if !matches!(e.effet, Effet::Aucun) {
                        self.son(Son::Validation);
                    }
                    self.appliquer_effet(e.effet, ctx, actions);
                }
            }
            Commande::Retour => {
                if a_pile {
                    self.fermer_page();
                    self.son(Son::Retour);
                }
            }
            Commande::Options => self.ouvrir_options(&elements, focus),
            // Une recherche par-dessus une confirmation ou une revue serait
            // empilée sur la page qui attend une réponse.
            Commande::Recherche if bloque => {}
            Commande::Recherche => {
                self.xmb.clavier = Some(Clavier::nouveau(
                    "Rechercher un jeu",
                    self.recherche.clone(),
                    Saisie::Recherche,
                ));
                self.son(Son::Validation);
            }
            Commande::Parametres => {
                self.sortir_pages();
                self.xmb.categorie = INDEX_PARAMETRES;
                self.son(Son::Validation);
            }
            Commande::BasculerPleinEcran => {}
        }
    }

    fn ouvrir_options(&mut self, elements: &[Element], focus: usize) {
        let page = self.xmb.pile.last().map(|n| n.page.clone());
        if page == Some(Page::Revue) {
            if let Some(i) = focus.checked_sub(ACTIONS_REVUE)
                && let Some(c) = self.revue.as_ref().and_then(|r| r.candidats.get(i))
                && !c.doublon
            {
                let nom = c.nom.clone();
                self.xmb.clavier =
                    Some(Clavier::nouveau("Nom du jeu", nom, Saisie::NomCandidat(i)));
            }
            return;
        }
        if let Some(Element {
            visuel: Visuel::Jeu(id),
            ..
        }) = elements.get(focus)
            && !matches!(page, Some(Page::OptionsJeu(_)))
        {
            self.xmb.ouvrir(Page::OptionsJeu(*id));
            self.son(Son::Validation);
        }
    }

    /// Touches physiques pendant que le clavier virtuel est ouvert.
    pub(super) fn clavier_physique_xmb(&mut self, ctx: &egui::Context) -> bool {
        let Some(clavier) = &mut self.xmb.clavier else {
            return false;
        };
        let (texte, commandes) = ctx.input(|i| {
            let texte: String = i
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            let touches = [
                (Key::ArrowUp, Commande::Haut),
                (Key::ArrowDown, Commande::Bas),
                (Key::ArrowLeft, Commande::Gauche),
                (Key::ArrowRight, Commande::Droite),
                (Key::Enter, Commande::Parametres),
                (Key::Escape, Commande::Retour),
                (Key::Backspace, Commande::Recherche),
            ];
            let commandes: Vec<Commande> = touches
                .iter()
                .filter(|(k, _)| i.key_pressed(*k))
                .map(|(_, c)| *c)
                .collect();
            (texte, commandes)
        });
        clavier.recevoir_texte(&texte);
        self.commandes.extend(commandes);
        true
    }

    pub(super) fn vue_xmb(&mut self, ui: &mut egui::Ui) {
        let p = theme::p();
        let ctx = ui.ctx().clone();
        self.synchroniser_xmb();
        let mut elements = self.elements_courants();
        if self.appliquer_focus_voulu(&elements) {
            elements = self.elements_courants();
            self.appliquer_focus_voulu(&elements);
        }
        let focus = self
            .xmb
            .focus_courant()
            .min(elements.len().saturating_sub(1));
        self.xmb.definir_focus(focus);

        let anime = self.bib.config.fond_anime;
        let actif = ctx.input(|i| i.viewport().focused != Some(false));
        let (maintenant, entree) = ctx.input(|i| {
            let evenements = i.events.iter().any(|e| {
                !matches!(
                    e,
                    egui::Event::WindowFocused(_) | egui::Event::MouseMoved(_)
                ) || i.pointer.is_moving()
            });
            (i.time, evenements)
        });
        let signature = (self.xmb.categorie, self.xmb.pile.len(), focus);
        let veille = self.xmb.fond_en_veille(signature, entree, maintenant);
        if anime && actif && !veille {
            ctx.request_repaint_after(INTERVALLE_VAGUES);
        } else {
            ctx.request_repaint_after(Duration::from_secs(20)); // L'horloge.
        }
        if self.xmb.lecture_fichiers.is_some() {
            // Un dossier se lit dans un fil : on repasse pour afficher sa liste.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let temps = if !anime {
            0.0
        } else if veille {
            *self.xmb.temps_fige.get_or_insert(maintenant as f32)
        } else {
            self.xmb.temps_fige = None;
            maintenant as f32
        };

        let cle = (self.xmb.categorie, self.xmb.pile.len());
        if self.xmb.cle_liste != cle {
            self.xmb.cle_liste = cle;
            self.xmb.pos_liste = Lisseur::a(focus as f32);
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let cible_categorie = self.xmb.categorie as f32;
        self.xmb.pos_liste.avancer(focus as f32, dt);
        self.xmb.pos_categorie.avancer(cible_categorie, dt);
        if self.xmb.pos_liste.pos != focus as f32 || self.xmb.pos_categorie.pos != cible_categorie {
            ctx.request_repaint(); // Le défilement passe avant le plafond du fond animé.
        }
        let carrousel = est_carrousel(&elements);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg_main))
            .show(ui, |ui| {
                let zone = ui.max_rect();
                let peintre = ui.painter_at(zone);
                let courant = elements.get(focus);
                self.dessiner_banniere(ui, &peintre, zone, courant);
                fond::peindre(&peintre, zone, p.accent, temps);

                self.dessiner_categories(&peintre, zone, self.xmb.pos_categorie.pos);
                self.dessiner_entete(&peintre, zone);

                let mut haut = zone.top() + 170.0;
                if let Some(page) = self.xmb.pile.last().map(|n| n.page.clone()) {
                    peintre.text(
                        egui::pos2(zone.center().x - 180.0, haut),
                        Align2::LEFT_TOP,
                        self.titre_page_xmb(&page),
                        FontId::new(theme::POLICE_SECTION, theme::gras()),
                        p.accent,
                    );
                    haut += theme::ESPACE_XXL;
                }
                let liste = egui::Rect::from_min_max(
                    egui::pos2(zone.left(), haut),
                    egui::pos2(zone.right(), zone.bottom() - HAUTEUR_BARRE_AIDE),
                );
                if carrousel {
                    self.dessiner_carrousel(ui, liste, &elements, focus);
                } else {
                    self.dessiner_liste(ui, liste, &elements, focus);
                }

                self.dessiner_aide(&peintre, zone, courant);
                if let Some(clavier) = &self.xmb.clavier {
                    clavier.dessiner(ui, zone);
                    self.dessiner_aide(&ui.painter_at(zone), zone, courant);
                }
            });
    }
}

/// Nom d'export qui n'écrase aucun fichier du dossier.
fn chemin_export_libre(dossier: &Path, date: &str) -> PathBuf {
    let premier = dossier.join(format!("omni_launcher_{date}.json"));
    if !premier.exists() {
        return premier;
    }
    (2..)
        .map(|i| dossier.join(format!("omni_launcher_{date}_{i}.json")))
        .find(|p| !p.exists())
        .unwrap_or(premier)
}

/// Coche le premier exécutable de chaque jeu, hors doublons.
pub(super) fn cocher_principaux(candidats: &mut [Candidat]) {
    let mut vus = HashSet::new();
    for c in candidats {
        let principal = vus.insert(c.groupe.clone()) || c.groupe == "(fichiers isolés)";
        c.coche = principal && !c.doublon;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(visuel: Visuel) -> Element {
        Element {
            titre: String::new(),
            detail: String::new(),
            visuel,
            effet: Effet::Aucun,
        }
    }

    #[test]
    fn un_dossier_se_lit_dans_un_fil_puis_reste_en_memoire_sans_copie() {
        let dir =
            std::env::temp_dir().join(format!("omni_test_fil_fichiers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sous-dossier")).unwrap();
        std::fs::write(dir.join("jeu.exe"), "x").unwrap();

        let mut etat = EtatXmb::default();
        // Premier appel : le disque n'est pas lu ici, l'interface n'attend pas.
        assert!(etat.entrees_fichiers(Some(&dir), &["exe"]).is_none());
        let debut = std::time::Instant::now();
        let entrees = loop {
            if let Some(e) = etat.entrees_fichiers(Some(&dir), &["exe"]) {
                break e;
            }
            assert!(
                debut.elapsed() < std::time::Duration::from_secs(5),
                "lecture trop longue"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let noms: Vec<&str> = entrees.iter().map(|e| e.nom.as_str()).collect();
        assert_eq!(noms, ["Sous-dossier", "jeu.exe"]);
        // Ensuite, la même liste est partagée : pas de copie à chaque image.
        let encore = etat.entrees_fichiers(Some(&dir), &["exe"]).unwrap();
        assert!(Arc::ptr_eq(&entrees, &encore));
        // Changer de dossier relance une lecture.
        assert!(
            etat.entrees_fichiers(Some(&dir.join("Sous-dossier")), &["exe"])
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn le_fond_s_immobilise_apres_une_minute_sans_entree_et_repart_a_la_moindre() {
        let mut etat = EtatXmb::default();
        let sig = (0, 0, 0);
        assert!(!etat.fond_en_veille(sig, false, 1000.0), "premier appel");
        assert!(!etat.fond_en_veille(sig, false, 1059.0));
        assert!(
            etat.fond_en_veille(sig, false, 1061.0),
            "plus d'entrée depuis 61 s"
        );
        // Une entrée (clavier, souris) réveille aussitôt.
        assert!(!etat.fond_en_veille(sig, true, 1062.0));
        // Un changement de sélection, par la manette par exemple, aussi.
        assert!(etat.fond_en_veille(sig, false, 1125.0));
        assert!(!etat.fond_en_veille((0, 0, 3), false, 1126.0));
        // Entrer de nouveau en plein écran repart de zéro.
        assert!(etat.fond_en_veille((0, 0, 3), false, 1200.0));
        etat.reveiller();
        assert!(!etat.fond_en_veille((0, 0, 3), false, 1500.0));
    }

    #[test]
    fn le_menu_s_ouvre_sur_le_dernier_jeu_lance() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("xmb_ouverture_dernier", config_de_reference());
        let ctx = egui::Context::default();
        let dernier = app.bib.config.recents(1).first().copied();
        assert!(
            dernier.is_some(),
            "la configuration de référence a des parties"
        );
        app.basculer_mode_tv(&ctx);
        assert!(app.mode_tv);
        assert_eq!(app.xmb.focus_voulu, dernier);

        // Sans jeu lancé, rien n'est demandé.
        let mut vierge = app_de_test("xmb_ouverture_vierge", crate::config::Config::default());
        vierge.basculer_mode_tv(&ctx);
        assert_eq!(vierge.xmb.focus_voulu, None);
    }

    #[test]
    fn une_confirmation_demarre_sur_sa_premiere_ligne_actionnable() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("xmb_focus_confirmation", config_de_reference());
        app.mode_tv = true;
        app.dialogue = Some(Dialogue::Retirer(1));
        app.synchroniser_xmb();
        // Ligne 0 : « Retirer « Cité Néon » ? » (information). Ligne 1 : « Retirer ».
        assert_eq!(app.xmb.focus_courant(), 1);

        // Un déplacement du joueur n'est pas écrasé à l'image suivante.
        app.xmb.definir_focus(2);
        app.synchroniser_xmb();
        assert_eq!(app.xmb.focus_courant(), 2);
    }

    #[test]
    fn b_sur_la_revue_mene_d_abord_a_annuler_puis_annule() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("xmb_revue_retour", config_de_reference());
        app.mode_tv = true;
        app.revue = Some(Revue {
            candidats: vec![Candidat {
                exe: PathBuf::from("C:/absent/neuf/neuf.exe"),
                nom: "Neuf".into(),
                cible_suppression: PathBuf::from("C:/absent/neuf"),
                coche: true,
                groupe: "Neuf".into(),
                doublon: false,
            }],
        });
        let ctx = egui::Context::default();
        let mut actions = Vec::new();
        app.commande_xmb(Commande::Retour, &ctx, &mut actions);
        assert!(app.revue.is_some(), "un premier B ne doit pas annuler");
        assert_eq!(app.xmb.focus_courant(), INDEX_ANNULER_REVUE);
        app.commande_xmb(Commande::Retour, &ctx, &mut actions);
        assert!(app.revue.is_none(), "un second B annule la revue");
    }

    #[test]
    fn les_reperes_de_position_suivent_les_listes_qu_ils_decrivent() {
        use crate::app::essais::{app_de_test, config_de_reference};
        assert_eq!(CATEGORIES[INDEX_PARAMETRES], Categorie::Parametres);

        let mut app = app_de_test("xmb_reperes", config_de_reference());
        app.revue = Some(Revue {
            candidats: vec![Candidat {
                exe: PathBuf::from("C:/absent/neuf/neuf.exe"),
                nom: "Neuf".into(),
                cible_suppression: PathBuf::from("C:/absent/neuf"),
                coche: true,
                groupe: "Neuf".into(),
                doublon: false,
            }],
        });
        let elements = app.elements_revue();
        assert_eq!(elements.len(), ACTIONS_REVUE + 1);
        assert!(matches!(
            elements[INDEX_ANNULER_REVUE].effet,
            Effet::Interne(Interne::AnnulerRevue)
        ));
        assert_eq!(elements[ACTIONS_REVUE].titre, "Neuf");
    }

    #[test]
    fn la_recherche_est_ignoree_pendant_une_confirmation() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("xmb_recherche_bloquee", config_de_reference());
        app.mode_tv = true;
        app.dialogue = Some(Dialogue::Retirer(1));
        let ctx = egui::Context::default();
        app.commande_xmb(Commande::Recherche, &ctx, &mut Vec::new());
        assert!(app.xmb.clavier.is_none());
    }

    #[test]
    fn une_nouvelle_recherche_ne_double_pas_la_page() {
        use crate::app::essais::{app_de_test, config_de_reference};
        let mut app = app_de_test("xmb_recherche_unique", config_de_reference());
        app.mode_tv = true;
        let ctx = egui::Context::default();
        app.appliquer_saisie(Saisie::Recherche, "cité".into(), &ctx);
        app.xmb.ouvrir(Page::OptionsJeu(1));
        app.appliquer_saisie(Saisie::Recherche, "forêt".into(), &ctx);
        let n = app
            .xmb
            .pile
            .iter()
            .filter(|n| n.page == Page::Recherche)
            .count();
        assert_eq!(n, 1, "une seule page de résultats");
        app.appliquer_saisie(Saisie::Recherche, "".into(), &ctx);
        assert!(app.xmb.pile.iter().all(|n| n.page != Page::Recherche));
    }

    #[test]
    fn le_lissage_garde_une_vitesse_reguliere_sous_une_cible_qui_avance() {
        // Une répétition toutes les 110 ms, affichée à 60 images par seconde.
        let dt = 1.0 / 60.0;
        let (mut l, mut cible, mut vitesses) = (Lisseur::default(), 0.0, Vec::new());
        for image in 0..240 {
            if image % 7 == 0 {
                cible += 1.0;
            }
            let avant = l.pos;
            l.avancer(cible, dt);
            assert!(l.pos >= avant, "jamais de recul");
            vitesses.push(l.pos - avant);
        }
        // Une fois lancé, le défilement ne s'arrête jamais entre deux répétitions.
        let regime = &vitesses[60..];
        let lente = regime.iter().cloned().fold(f32::INFINITY, f32::min);
        let rapide = regime.iter().cloned().fold(0.0, f32::max);
        assert!(lente > rapide * 0.5, "{lente} contre {rapide}");
    }

    #[test]
    fn le_lissage_arrive_exactement_et_sans_depasser() {
        let (mut l, cible) = (Lisseur::default(), 3.0);
        let mut images = 0;
        while l.pos != cible {
            l.avancer(cible, 1.0 / 60.0);
            assert!(l.pos <= cible);
            images += 1;
            assert!(images < 120, "n'arrive jamais");
        }
    }

    #[test]
    fn le_lissage_reste_stable_sur_une_image_lente() {
        let mut l = Lisseur::a(0.0);
        l.avancer(5.0, 0.05);
        assert!(l.pos > 0.0 && l.pos < 5.0, "{}", l.pos);
    }

    #[test]
    fn seules_les_listes_de_jeux_sont_en_carrousel() {
        assert!(est_carrousel(&[
            element(Visuel::Jeu(1)),
            element(Visuel::Jeu(2))
        ]));
        assert!(!est_carrousel(&[
            element(Visuel::Jeu(1)),
            element(Visuel::Glyphe("x"))
        ]));
        assert!(!est_carrousel(&[]));
    }

    #[test]
    fn le_carrousel_garde_l_ordre_sans_chevauchement() {
        let largeur = 400.0;
        let (centre, echelle) = place_carrousel(0.0, largeur);
        assert_eq!((centre, echelle), (0.0, 1.0));
        let (droite, _) = place_carrousel(1.0, largeur);
        let (gauche, _) = place_carrousel(-1.0, largeur);
        assert_eq!(gauche, -droite);
        assert!(droite >= largeur * (1.0 + ECHELLE_VOISINE) / 2.0);

        // Le mouvement reste continu et monotone entre deux positions.
        let mut precedent = f32::NEG_INFINITY;
        for i in -300..=300 {
            let (x, _) = place_carrousel(i as f32 / 100.0, largeur);
            assert!(x > precedent);
            precedent = x;
        }
    }

    #[test]
    fn le_focus_reste_dans_la_liste() {
        assert_eq!(deplacer_focus(0, 5, -1), 0);
        assert_eq!(deplacer_focus(0, 5, 1), 1);
        assert_eq!(deplacer_focus(4, 5, 1), 4);
        assert_eq!(deplacer_focus(3, 0, 1), 0);
    }

    #[test]
    fn les_categories_bouclent_et_ferment_les_pages() {
        let mut x = EtatXmb::default();
        x.ouvrir(Page::Tri);
        x.changer_categorie(-1);
        assert_eq!(x.categorie, CATEGORIES.len() - 1);
        assert!(x.pile.is_empty());
        x.changer_categorie(1);
        assert_eq!(x.categorie, 0);
    }

    #[test]
    fn chaque_categorie_garde_son_focus() {
        let mut x = EtatXmb::default();
        x.definir_focus(3);
        x.changer_categorie(1);
        assert_eq!(x.focus_courant(), 0);
        x.changer_categorie(-1);
        assert_eq!(x.focus_courant(), 3);
    }

    #[test]
    fn une_sous_page_a_son_propre_focus() {
        let mut x = EtatXmb::default();
        x.definir_focus(2);
        x.ouvrir(Page::Tri);
        x.definir_focus(1);
        assert_eq!(x.focus_courant(), 1);
        x.pile.pop();
        assert_eq!(x.focus_courant(), 2);
    }

    #[test]
    fn une_page_s_ouvre_par_dessus_une_confirmation() {
        let mut x = EtatXmb::default();
        x.synchroniser(true, false);
        assert_eq!(x.pile.len(), 1);
        x.ouvrir(Page::Fichiers(But::Localiser(1), None));
        x.synchroniser(true, false);
        assert_eq!(x.pile.len(), 2, "la confirmation ne repasse pas devant");
        assert!(matches!(x.pile[1].page, Page::Fichiers(..)));
        x.synchroniser(false, false);
        assert_eq!(x.pile.len(), 1, "seule la confirmation disparaît");
        assert!(matches!(x.pile[0].page, Page::Fichiers(..)));
    }

    #[test]
    fn revue_et_confirmation_bloquent_le_changement_de_categorie() {
        let mut x = EtatXmb::default();
        assert!(!x.page_bloquante());
        x.synchroniser(false, true);
        assert!(x.page_bloquante());
        x.synchroniser(false, false);
        assert!(!x.page_bloquante());
    }

    #[test]
    fn l_export_n_ecrase_pas_un_fichier_existant() {
        let d = std::env::temp_dir().join(format!("omni_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let premier = chemin_export_libre(&d, "2026-11-06");
        assert!(premier.ends_with("omni_launcher_2026-11-06.json"));
        std::fs::write(&premier, "{}").unwrap();
        let second = chemin_export_libre(&d, "2026-11-06");
        assert!(second.ends_with("omni_launcher_2026-11-06_2.json"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn lecture_d_une_couleur() {
        assert_eq!(analyser_couleur("ff8800"), Some([255, 136, 0]));
        assert_eq!(analyser_couleur(" #FF8800 "), Some([255, 136, 0]));
        assert_eq!(analyser_couleur("ff88"), None);
        assert_eq!(analyser_couleur("gggggg"), None);
        assert_eq!(analyser_couleur("éééé"), None);
    }

    #[test]
    fn principaux_sans_doublons() {
        let candidat = |groupe: &str, doublon| Candidat {
            exe: PathBuf::from("C:/a.exe"),
            nom: "A".into(),
            cible_suppression: PathBuf::from("C:/"),
            coche: false,
            groupe: groupe.into(),
            doublon,
        };
        let mut c = vec![
            candidat("A", false),
            candidat("A", false),
            candidat("B", true),
        ];
        cocher_principaux(&mut c);
        assert_eq!(
            c.iter().map(|x| x.coche).collect::<Vec<_>>(),
            [true, false, false]
        );
    }
}
