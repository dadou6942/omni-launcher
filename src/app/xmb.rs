//! Menu plein écran façon XMB : une barre horizontale de catégories et une
//! liste verticale. Tout s'utilise à la manette, sans souris ni clavier.

mod clavier;
mod dessin;
mod effets;
mod fenetres;
mod fichiers;
mod fond;
mod glyphes_boutons;
mod mouvement;
mod pages;

use super::*;
use crate::config::{Glyphes, StylePleinEcran};
use crate::manette::FamilleManette;
use crate::sons::{self, Son};
use clavier::{Clavier, IssueClavier};
use fichiers::EntreeFichier;
use glyphes_boutons::{Bouton, glyphe};
use mouvement::*;
use pages::{ACTIONS_REVUE, But, Effet, Element, Interne, Page, Saisie, Visuel};
use std::collections::HashMap;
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

/// Éléments franchis par un saut dans une liste qui n'est pas triée par nom.
const ELEMENTS_PAR_SAUT: usize = 10;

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
    /// Dernier dossier utilisé pour chaque sorte de fichiers (leurs extensions),
    /// le temps de la session.
    derniers_dossiers: HashMap<&'static [&'static str], PathBuf>,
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

    #[cfg(test)]
    pub(super) fn page_ouverte(&self) -> bool {
        !self.pile.is_empty()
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

    /// Pages dont chaque ligne montre son détail, pas seulement celle visée :
    /// on les ouvre pour lire des valeurs.
    fn details_partout(&self) -> bool {
        matches!(
            self.pile.last().map(|n| &n.page),
            Some(Page::OptionsJeu(_) | Page::Historique(_) | Page::Revue | Page::Dialogue)
        )
    }

    /// Page affichée d'un bloc, sans masquer les lignes au-dessus du curseur.
    fn page_entiere(&self) -> bool {
        self.pile.last().map(|n| &n.page) == Some(&Page::Dialogue)
    }

    fn definir_focus(&mut self, focus: usize) {
        match self.pile.last_mut() {
            Some(n) => n.focus = focus,
            None => self.focus[self.categorie] = focus,
        }
    }

    /// Rapproche la position affichée d'une cible lointaine : parcourir tout le
    /// chemin chargerait les images de chaque jeu survolé.
    fn approcher(&mut self, cible: usize) {
        const TRAJET_MAX: f32 = 3.0;
        let ecart = self.pos_liste.pos - cible as f32;
        if ecart.abs() > TRAJET_MAX {
            self.pos_liste = Lisseur::a(cible as f32 + TRAJET_MAX * ecart.signum());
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

impl App {
    pub(super) fn style_xmb(&self) -> bool {
        self.bib.config.style_plein_ecran == StylePleinEcran::Xmb || self.tv.menu_ouvert()
    }

    fn son(&self, son: Son) {
        if self.bib.config.sons {
            sons::jouer(son);
        }
    }

    /// « Bouton Y sur un jeu, puis {suite} », avec le nom du bouton
    /// d'actions de la manette branchée, ou de sa touche au clavier.
    pub(super) fn sur_un_jeu(&self, suite: &str) -> String {
        let famille = self.famille_glyphes();
        let bouton = crate::manette::noms_boutons(famille).options;
        let genre = if famille.is_some() {
            "Bouton"
        } else {
            "Touche"
        };
        format!("{genre} {bouton} sur un jeu, puis {suite}")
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
        self.transposer_fenetres();
        let avant = self.xmb.pile.last().map(|n| n.page.clone());
        self.xmb
            .synchroniser(self.dialogue.is_some(), self.revue.is_some());
        let apres = self.xmb.pile.last().map(|n| n.page.clone());
        if apres != avant && matches!(apres, Some(Page::Dialogue | Page::Revue)) {
            let depart = focus_de_depart(&self.elements_courants());
            self.xmb.definir_focus(depart);
        }
        // Un jeu retiré emporte les pages qui le concernent.
        let jeux = &self.bib;
        self.xmb.pile.retain(|n| match n.page {
            Page::OptionsJeu(id)
            | Page::StatutJeu(id)
            | Page::TagsJeu(id)
            | Page::ImagesJeu(id)
            | Page::Historique(id) => jeux.jeu(id).is_some(),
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
                } else if self.tv.menu_ouvert() {
                    self.fermer_menu_grille();
                } else {
                    self.xmb.ouvrir(Page::Quitter);
                }
                self.son(Son::Retour);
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
            Commande::SautPrecedent | Commande::SautSuivant => {
                self.sauter(&elements, focus, c == Commande::SautSuivant);
            }
            Commande::Parametres => {
                self.sortir_pages();
                self.xmb.categorie = INDEX_PARAMETRES;
                self.son(Son::Validation);
            }
            Commande::BasculerPleinEcran => {}
        }
    }

    /// Jeu trouvé visé dans la revue d'un scan (son rang et son nom), si on
    /// peut le renommer.
    fn candidat_a_renommer(&self, focus: usize) -> Option<(usize, String)> {
        if self.xmb.pile.last().map(|n| &n.page) != Some(&Page::Revue) {
            return None;
        }
        let i = focus.checked_sub(ACTIONS_REVUE)?;
        let c = self.revue.as_ref()?.candidats.get(i)?;
        (!c.doublon).then(|| (i, c.nom.clone()))
    }

    /// Saute à une autre lettre dans des jeux triés par nom, sinon d'une page.
    fn sauter(&mut self, elements: &[Element], focus: usize, avant: bool) {
        let recents =
            self.xmb.pile.is_empty() && CATEGORIES[self.xmb.categorie] == Categorie::Recents;
        let par_nom = self.bib.config.tri == Tri::Nom && !recents && est_carrousel(elements);
        let cible = if par_nom {
            let noms: Vec<&str> = elements.iter().map(|e| e.titre.as_str()).collect();
            saut::par_lettre(&noms, focus, avant)
        } else {
            saut::par_page(focus, elements.len(), ELEMENTS_PAR_SAUT, avant)
        };
        if cible == focus {
            return;
        }
        self.xmb.definir_focus(cible);
        self.xmb.approcher(cible);
        self.son(Son::Deplacement);
    }

    fn ouvrir_options(&mut self, elements: &[Element], focus: usize) {
        let page = self.xmb.pile.last().map(|n| n.page.clone());
        if page == Some(Page::Revue) {
            if let Some((i, nom)) = self.candidat_a_renommer(focus) {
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

    /// Le clavier virtuel attend un texte.
    pub(super) fn saisie_xmb(&self) -> bool {
        self.xmb.clavier.is_some()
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

/// Où placer le curseur quand une confirmation s'ouvre : sur « Annuler », pour
/// qu'un appui de trop ne supprime rien. Sans « Annuler », sur la première ligne
/// actionnable, pas sur la ligne d'information qui pose la question. Un jeu
/// tiré au hasard, lui, s'ouvre sur « Jouer » : c'est ce qu'on est venu faire.
fn focus_de_depart(elements: &[Element]) -> usize {
    let jouer = |e: &Element| matches!(e.effet, Effet::Interne(Interne::JouerTirage(_)));
    let annuler = |e: &Element| matches!(e.effet, Effet::Interne(Interne::FermerDialogue));
    let actionnable = |e: &Element| !matches!(e.effet, Effet::Aucun);
    elements
        .iter()
        .position(jouer)
        .or_else(|| elements.iter().position(annuler))
        .or_else(|| elements.iter().position(actionnable))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
