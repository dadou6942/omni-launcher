//! Contenu des pages du menu XMB : chaque page est une liste d'éléments, et
//! chaque élément déclenche un effet. Tout passe par la même navigation.

mod jeu;
mod modales;
mod reglages;
mod selection;

pub(super) use modales::ACTIONS_REVUE;

use super::*;
use crate::config::{Glyphes, StylePleinEcran, Theme};
use crate::maj;

/// Fichiers de jeu proposés pour un émulateur : les formats usuels de ROM et
/// d'images disque.
const EXTENSIONS_DE_JEU: &[&str] = &[
    "sfc", "smc", "nes", "gb", "gbc", "gba", "nds", "3ds", "n64", "z64", "v64", "gen", "md", "smd",
    "sms", "gg", "pce", "iso", "cue", "chd", "bin", "img", "cso", "gcm", "rvz", "wbfs", "wad",
    "xci", "nsp", "pbp", "zip", "7z", "rom", "a26", "lnx", "ws", "wsc", "ngp", "ngc",
];

/// Où mène la sélection d'un fichier ou d'un dossier.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum But {
    Ajouter,
    Scanner,
    /// Programme (émulateur, lanceur) qui ouvrira des fichiers de jeu.
    Programme,
    /// Fichier de jeu qu'un programme déjà choisi ouvrira.
    FichierDuProgramme(PathBuf),
    Localiser(u64),
    /// Programme dont la présence dit que le jeu tourne.
    SuiviProgramme(u64),
    /// Dossier dont les programmes disent que le jeu tourne.
    SuiviDossier(u64),
    /// Dossier dans lequel le jeu démarre.
    DossierTravail(u64),
    Icone(u64),
    Image(u64, Genre),
    Exporter,
    Importer,
}

impl But {
    pub(super) fn extensions(&self) -> &'static [&'static str] {
        match self {
            But::Ajouter => &["exe", "lnk"],
            But::Localiser(_) | But::SuiviProgramme(_) | But::Programme => &["exe"],
            But::FichierDuProgramme(_) => EXTENSIONS_DE_JEU,
            But::Icone(_) => &["png", "jpg", "jpeg", "ico", "bmp", "webp"],
            But::Image(..) => &["png", "jpg", "jpeg", "webp"],
            But::Importer => &["json"],
            But::Scanner | But::Exporter | But::SuiviDossier(_) | But::DossierTravail(_) => &[],
        }
    }

    /// Sorte de fichiers ou de dossier cherchés : le navigateur rouvre le
    /// dernier dossier utilisé pour la même sorte.
    pub(super) fn sorte(&self) -> &'static str {
        match self {
            But::Ajouter | But::Localiser(_) | But::SuiviProgramme(_) | But::Programme => "exe",
            But::FichierDuProgramme(_) => "jeu_de_programme",
            But::Icone(_) => "icone",
            But::Image(..) => "image",
            But::Importer => "bibliotheque",
            But::Scanner | But::SuiviDossier(_) | But::DossierTravail(_) => "jeux",
            But::Exporter => "export",
        }
    }

    pub(super) fn cherche_un_dossier(&self) -> bool {
        matches!(
            self,
            But::Scanner | But::Exporter | But::SuiviDossier(_) | But::DossierTravail(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Page {
    Collection(String),
    Intelligente(Intelligente),
    ParStatut(Statut),
    Recherche,
    OptionsJeu(u64),
    StatutJeu(u64),
    TagsJeu(u64),
    ImagesJeu(u64),
    /// Parties d'un jeu, la plus récente d'abord.
    Historique(u64),
    /// Jeux sélectionnés ensemble, et ce qu'on peut leur donner d'un coup.
    Selection,
    StatutSelection,
    TagsSelection,
    Tri,
    Bibliotheque,
    DossiersDeJeux,
    Apparence,
    Themes,
    Langues,
    Accents,
    TaillesTuile,
    PleinEcran,
    StyleEcran,
    ChoixGlyphes,
    TaillesInterface,
    Images,
    Tags,
    OptionsTag(String),
    Sauvegardes,
    Donnees,
    MisesAJour,
    Statistiques,
    Astuces,
    Fichiers(But, Option<PathBuf>),
    Revue,
    Dialogue,
    /// Ouverte par Retour à la racine du menu.
    Quitter,
}

/// Texte à saisir au clavier virtuel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Saisie {
    Recherche,
    Renommer(u64),
    Notes(u64),
    Arguments(u64),
    Info(u64, ChampInfo),
    TempsDeJeu(u64),
    NouveauTag(u64),
    NouveauTagSelection,
    RenommerTag(String),
    CleApi,
    RechercheImages(u64),
    NomCandidat(usize),
    Accent,
}

/// Effets propres au menu, sans équivalent dans [`Action`].
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Interne {
    Reglage(Reglage),
    Accent(Option<[u8; 3]>),
    Style(StylePleinEcran),
    Glyphes(Glyphes),
    Taille(f32),
    Statut(u64, Statut),
    BasculerTag(u64, String),
    BasculerTagSelection(String),
    SupprimerTag(String),
    ConfirmerSuppressionTag(String),
    RetirerImage(u64, Genre),
    Telecharger(u64),
    /// Télécharge ces images-là, la question du remplacement étant réglée.
    ConfirmerImages(u64, Vec<Genre>),
    OuvrirSauvegardes,
    OuvrirPageMaj(String),
    Restaurer(usize),
    Selection(But, PathBuf),
    Entrer(But, PathBuf),
    ToutCocher(bool),
    Principaux,
    BasculerCandidat(usize),
    ImporterRevue,
    AnnulerRevue,
    ConfirmerRetrait(u64),
    ConfirmerSuppression(u64, PathBuf),
    ConfirmerIntrouvables,
    ConfirmerRestauration(PathBuf),
    ImportFusion,
    ImportRemplacer,
    FermerDialogue,
    /// Lance le jeu tiré au hasard.
    JouerTirage(u64),
    /// Lance un jeu qui tourne déjà, après la question.
    LancerQuandMeme(u64),
    /// Répare les jeux voisins d'un jeu qui vient d'être localisé.
    ReparerVoisins,
    /// Ferme le jeu introuvable proposé et n'en propose plus d'autre.
    IntrouvablesPlusTard,
    ModeBureau,
}

#[derive(Clone)]
pub(super) enum Effet {
    Aucun,
    Action(Action),
    Ouvrir(Page),
    Saisir(String, String, Saisie),
    Interne(Interne),
}

/// Détail d'une ligne dont la suite échappe à la manette.
const FENETRE_WINDOWS: &str = "Ouvre une fenêtre Windows\u{a0}: il faudra la souris";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Visuel {
    Jeu(u64),
    /// Aperçu d'un résultat de SteamGridDB, désigné par son numéro là-bas.
    Vignette(u64),
    Glyphe(&'static str),
}

#[derive(Clone)]
pub(super) struct Element {
    pub(super) titre: String,
    pub(super) detail: String,
    pub(super) visuel: Visuel,
    pub(super) effet: Effet,
}

fn el(
    glyphe: &'static str,
    titre: impl Into<String>,
    detail: impl Into<String>,
    effet: Effet,
) -> Element {
    Element {
        titre: crate::langue::tr_chaine(titre.into()),
        detail: crate::langue::tr_chaine(detail.into()),
        visuel: Visuel::Glyphe(glyphe),
        effet,
    }
}

fn info(titre: impl Into<String>, detail: impl Into<String>) -> Element {
    el("•", titre, detail, Effet::Aucun)
}

/// Une page de jeux vide affiche une ligne d'information, pas seulement son titre.
fn ou_aucun_jeu(elements: Vec<Element>, message: &str) -> Vec<Element> {
    if elements.is_empty() {
        vec![info(message, "")]
    } else {
        elements
    }
}

fn page(glyphe: &'static str, titre: &str, detail: &str, p: Page) -> Element {
    el(glyphe, titre, detail, Effet::Ouvrir(p))
}

fn action(
    glyphe: &'static str,
    titre: impl Into<String>,
    detail: impl Into<String>,
    a: Action,
) -> Element {
    el(glyphe, titre, detail, Effet::Action(a))
}

fn interne(
    glyphe: &'static str,
    titre: impl Into<String>,
    detail: impl Into<String>,
    i: Interne,
) -> Element {
    el(glyphe, titre, detail, Effet::Interne(i))
}

fn saisir(
    glyphe: &'static str,
    titre: &str,
    detail: impl Into<String>,
    initial: String,
    s: Saisie,
) -> Element {
    el(
        glyphe,
        titre,
        detail,
        Effet::Saisir(crate::langue::tr(titre).into_owned(), initial, s),
    )
}

fn coche(actif: bool) -> &'static str {
    if actif { "●" } else { "○" }
}

fn etat(actif: bool) -> &'static str {
    if actif { "Activé" } else { "Désactivé" }
}

impl App {
    fn elements_jeux(
        &self,
        section: &Section,
        recherche: &str,
        statut: Option<Statut>,
    ) -> Vec<Element> {
        self.bib
            .lister_jeux(Filtre {
                section,
                recherche,
                statut,
            })
            .into_iter()
            .map(|j| Element {
                titre: j.nom.clone(),
                // Calculé au dessin, pour les seuls éléments visibles.
                detail: String::new(),
                visuel: Visuel::Jeu(j.id),
                effet: Effet::Action(Action::Lancer(j.id)),
            })
            .collect()
    }

    /// Bibliothèque vide. La première ligne est une action : le curseur y
    /// démarre, et la barre d'aide annonce « Valider ».
    fn sans_jeu(constat: &str) -> Vec<Element> {
        vec![
            page(
                "+",
                "Ajouter un jeu",
                &format!("{constat}\u{a0}: choisir un exécutable"),
                Page::Fichiers(But::Ajouter, None),
            ),
            page(
                "🗁",
                "Scanner un dossier",
                "Importer tous les jeux d'un dossier",
                Page::Fichiers(But::Scanner, None),
            ),
            interne(
                "↺",
                "Restaurer ma bibliothèque",
                "Depuis une sauvegarde ou un export",
                Interne::OuvrirSauvegardes,
            ),
        ]
    }

    /// Éléments d'une catégorie de la barre horizontale.
    pub(super) fn elements_categorie(&self, categorie: Categorie) -> Vec<Element> {
        // Les boutons d'ajout n'ont de sens que dans « Jeux » : Favoris et
        // Récents vides disent simplement pourquoi.
        let liste = |section: &Section, vide: &str, avec_ajout: bool| {
            let e = self.elements_jeux(section, "", None);
            match (e.is_empty(), avec_ajout) {
                (false, _) => e,
                (true, true) => Self::sans_jeu(vide),
                (true, false) => vec![info(vide, "")],
            }
        };
        match categorie {
            Categorie::Jeux => liste(&Section::Tout, "Aucun jeu dans la bibliothèque", true),
            Categorie::Recents => liste(&Section::Recents, "Aucun jeu lancé pour l'instant", false),
            Categorie::Favoris => liste(&Section::Favoris, "Aucun favori pour l'instant", false),
            Categorie::Collections => self.elements_collections(),
            Categorie::Parametres => vec![
                page(
                    "🏠",
                    "Bibliothèque",
                    "Ajouter, scanner, trier, vérifier",
                    Page::Bibliotheque,
                ),
                page(
                    "🖼",
                    "Apparence",
                    "Thème et couleur d'accent",
                    Page::Apparence,
                ),
                page(
                    "🎮",
                    "Plein écran et manette",
                    "Style, boutons, fond, sons, démarrage",
                    Page::PleinEcran,
                ),
                page(
                    "🖼",
                    "Jaquettes et bannières",
                    "Clé SteamGridDB, images manquantes",
                    Page::Images,
                ),
                page("🏷", "Collections", "Renommer ou supprimer", Page::Tags),
                el(
                    "🗁",
                    "Sauvegardes",
                    "Restaurer, exporter, importer",
                    Effet::Interne(Interne::OuvrirSauvegardes),
                ),
                page(
                    "⬆",
                    "Mises à jour",
                    format!("Version {}", maj::VERSION_ACTUELLE).as_str(),
                    Page::MisesAJour,
                ),
                page(
                    "🗁",
                    "Données",
                    "Dossier des données, cache d'icônes",
                    Page::Donnees,
                ),
                page(
                    "📊",
                    "Statistiques",
                    "Temps de jeu et classements",
                    Page::Statistiques,
                ),
                page("❓", "Astuces", "", Page::Astuces),
            ],
            Categorie::Quitter => vec![
                interne(
                    "🏠",
                    "Revenir au mode bureau",
                    "Quitte le plein écran",
                    Interne::ModeBureau,
                ),
                action("×", "Quitter Omni Launcher", "", Action::Quitter),
            ],
        }
    }

    fn elements_collections(&self) -> Vec<Element> {
        let mut e: Vec<Element> = self
            .bib
            .config
            .tags()
            .into_iter()
            .map(|(tag, n)| {
                el(
                    "🏷",
                    tag.clone(),
                    crate::texte::nb_jeux(n),
                    Effet::Ouvrir(Page::Collection(tag)),
                )
            })
            .collect();
        e.extend(self.bib.config.statuts().into_iter().map(|(s, n)| {
            el(
                "•",
                s.libelle(),
                crate::texte::nb_jeux(n),
                Effet::Ouvrir(Page::ParStatut(s)),
            )
        }));
        if e.is_empty() {
            e.push(info("Aucune collection", self.sur_un_jeu("Collections")));
        }
        // Sans aucun jeu, des collections vides n'apprennent rien. Celles qui
        // reprennent un statut doubleraient sa liste, juste au-dessus.
        if !self.bib.config.jeux.is_empty() {
            let utiles = Intelligente::TOUTES
                .into_iter()
                .filter(|i| i.statut().is_none());
            e.extend(utiles.map(|i| {
                el(
                    "✨",
                    i.libelle(),
                    crate::texte::nb_jeux(self.nombre_intelligente(i)),
                    Effet::Ouvrir(Page::Intelligente(i)),
                )
            }));
        }
        e
    }

    /// Éléments d'une sous-page.
    pub(super) fn elements_page(&mut self, page_courante: &Page) -> Vec<Element> {
        match page_courante {
            Page::Collection(t) => {
                let e = self.elements_jeux(&Section::Collection(t.clone()), "", None);
                ou_aucun_jeu(e, "Aucun jeu dans cette collection")
            }
            Page::Intelligente(i) => {
                let e = self.elements_jeux(&Section::Intelligente(*i), "", None);
                ou_aucun_jeu(e, "Aucun jeu dans cette collection")
            }
            Page::ParStatut(s) => {
                let e = self.elements_jeux(&Section::Tout, "", Some(*s));
                ou_aucun_jeu(e, "Aucun jeu avec ce statut")
            }
            Page::Recherche => {
                let e = self.elements_jeux(&Section::Tout, &self.recherche, None);
                if e.is_empty() {
                    vec![info(
                        format!("Aucun résultat pour «\u{a0}{}\u{a0}»", self.recherche),
                        "",
                    )]
                } else {
                    e
                }
            }
            Page::OptionsJeu(id) => self.elements_options_jeu(*id),
            Page::StatutJeu(id) => self.elements_statut(*id),
            Page::TagsJeu(id) => self.elements_tags_jeu(*id),
            Page::ImagesJeu(id) => self.elements_images_jeu(*id),
            Page::Historique(id) => self.elements_historique(*id),
            Page::Selection => self.elements_selection(),
            Page::StatutSelection => self.elements_statut_selection(),
            Page::TagsSelection => self.elements_tags_selection(),
            Page::Tri => [
                Tri::Nom,
                Tri::DernierLancement,
                Tri::DateAjout,
                Tri::TempsDeJeu,
                Tri::Annee,
            ]
            .into_iter()
            .map(|t| {
                let g = coche(self.bib.config.tri == t);
                action(g, barre::libelle_tri(t), "", Action::ChangerTri(t))
            })
            .collect(),
            Page::Bibliotheque => self.elements_bibliotheque(),
            Page::DossiersDeJeux => self.elements_dossiers_de_jeux(),
            Page::Apparence => vec![
                page(
                    "🖼",
                    "Thème",
                    theme::nom(self.bib.config.theme),
                    Page::Themes,
                ),
                page("●", "Couleur d'accent", "", Page::Accents),
                page("🌐", "Langue", self.bib.config.langue.nom(), Page::Langues),
                page(
                    "🔍",
                    "Taille de l'interface",
                    self.bib.config.echelle.libelle(),
                    Page::TaillesInterface,
                ),
            ],
            Page::TaillesInterface => crate::config::Echelle::TOUTES
                .into_iter()
                .map(|e| {
                    action(
                        coche(self.bib.config.echelle == e),
                        e.libelle(),
                        if e == crate::config::Echelle::Auto {
                            "En plein écran, plus grande pour être lue de loin"
                        } else {
                            ""
                        },
                        Action::ChangerEchelle(e),
                    )
                })
                .collect(),
            Page::Langues => crate::config::Langue::TOUTES
                .into_iter()
                .map(|l| {
                    action(
                        coche(self.bib.config.langue == l),
                        l.nom(),
                        "",
                        Action::ChangerLangue(l),
                    )
                })
                .collect(),
            Page::Themes => theme::TOUS
                .into_iter()
                .map(|t: Theme| {
                    action(
                        coche(self.bib.config.theme == t),
                        theme::nom(t),
                        "",
                        Action::ChangerTheme(t),
                    )
                })
                .collect(),
            Page::Accents => self.elements_accents(),
            Page::TaillesTuile => theme::TAILLES_TUILE
                .into_iter()
                .map(|t| {
                    let g = coche((self.bib.config.taille_tuile - t).abs() < 1.0);
                    interne(g, format!("{t:.0} px"), "", Interne::Taille(t))
                })
                .collect(),
            Page::PleinEcran => self.elements_plein_ecran(),
            Page::StyleEcran => [
                (
                    StylePleinEcran::Xmb,
                    "Menu XMB",
                    "Catégories et liste verticale",
                ),
                (StylePleinEcran::Grille, "Grille", "Grandes tuiles"),
            ]
            .into_iter()
            .map(|(s, t, d)| {
                interne(
                    coche(self.bib.config.style_plein_ecran == s),
                    t,
                    d,
                    Interne::Style(s),
                )
            })
            .collect(),
            Page::ChoixGlyphes => [
                (Glyphes::Auto, "Automatique", "Selon la manette branchée"),
                (Glyphes::Xbox, "Xbox", "A, B, X, Y"),
                (
                    Glyphes::PlayStation,
                    "PlayStation",
                    "Croix, rond, carré, triangle",
                ),
            ]
            .into_iter()
            .map(|(g, t, d)| {
                interne(
                    coche(self.bib.config.glyphes == g),
                    t,
                    d,
                    Interne::Glyphes(g),
                )
            })
            .collect(),
            Page::Images => self.elements_images(),
            Page::Tags => self.elements_tags(),
            Page::OptionsTag(t) => vec![
                saisir(
                    "✏",
                    "Renommer la collection",
                    "",
                    t.clone(),
                    Saisie::RenommerTag(t.clone()),
                ),
                interne(
                    "🗑",
                    "Supprimer la collection",
                    "Les jeux ne sont pas touchés",
                    Interne::SupprimerTag(t.clone()),
                ),
            ],
            Page::Sauvegardes => self.elements_sauvegardes(),
            Page::Donnees => vec![
                info(
                    "Emplacement",
                    self.bib.dossiers.racine.display().to_string(),
                ),
                action(
                    "🗁",
                    "Ouvrir le dossier des données",
                    FENETRE_WINDOWS,
                    Action::OuvrirDonnees,
                ),
                action(
                    "📄",
                    "Ouvrir le journal",
                    FENETRE_WINDOWS,
                    Action::OuvrirJournal,
                ),
                action(
                    "📋",
                    "Copier le rapport de diagnostic",
                    "Version et fin du journal, à joindre à un signalement",
                    Action::CopierRapport,
                ),
                action(
                    "🔁",
                    "Rejouer le dernier message",
                    "",
                    Action::RejouerMessage,
                ),
                action("🗑", "Vider le cache d'icônes", "", Action::ViderCache),
            ],
            Page::MisesAJour => self.elements_maj(),
            Page::Statistiques => self.elements_stats(),
            Page::Astuces => crate::astuces::ASTUCES
                .iter()
                .map(|(titre, detail)| info(*titre, *detail))
                .collect(),
            Page::Fichiers(but, dossier) => self.elements_fichiers(but, dossier.as_deref()),
            Page::Revue => self.elements_revue(),
            Page::Dialogue => self.elements_dialogue(),
            Page::Quitter => self.elements_categorie(Categorie::Quitter),
        }
    }

    /// « Bouton Y sur un jeu, puis {suite} », avec le nom du bouton
    /// d'actions de la manette branchée, ou de sa touche au clavier.
    fn sur_un_jeu(&self, suite: &str) -> String {
        let famille = self.famille_glyphes();
        let bouton = crate::manette::noms_boutons(famille).options;
        let genre = if famille.is_some() {
            "Bouton"
        } else {
            "Touche"
        };
        format!("{genre} {bouton} sur un jeu, puis {suite}")
    }

    /// Titre affiché au-dessus d'une sous-page.
    pub(super) fn titre_page_xmb(&self, p: &Page) -> String {
        crate::langue::tr_chaine(self.titre_page_francais(p))
    }

    fn titre_page_francais(&self, p: &Page) -> String {
        let nom = |id: &u64| self.bib.jeu(*id).map(|j| j.nom.clone()).unwrap_or_default();
        match p {
            Page::Collection(t) => t.clone(),
            Page::Intelligente(i) => i.libelle().to_string(),
            Page::ParStatut(s) => s.libelle().to_string(),
            Page::Recherche => format!("Recherche\u{a0}: {}", self.recherche),
            Page::OptionsJeu(id) => nom(id),
            Page::StatutJeu(id) => format!("{}\u{a0}: statut", nom(id)),
            Page::TagsJeu(id) => format!("{}\u{a0}: collections", nom(id)),
            Page::ImagesJeu(id) => format!("{}\u{a0}: images", nom(id)),
            Page::Historique(id) => format!("{}\u{a0}: historique", nom(id)),
            Page::Selection => "Sélection".to_string(),
            Page::StatutSelection => "Sélection\u{a0}: statut".to_string(),
            Page::TagsSelection => "Sélection\u{a0}: collections".to_string(),
            Page::Tri => "Trier par".to_string(),
            Page::Bibliotheque => "Bibliothèque".to_string(),
            Page::DossiersDeJeux => "Dossiers de jeux".to_string(),
            Page::Apparence => "Apparence".to_string(),
            Page::Themes => "Thème".to_string(),
            Page::Langues => "Langue".to_string(),
            Page::Accents => "Couleur d'accent".to_string(),
            Page::TaillesTuile => "Taille des tuiles".to_string(),
            Page::PleinEcran => "Plein écran et manette".to_string(),
            Page::StyleEcran => "Style du plein écran".to_string(),
            Page::ChoixGlyphes => "Boutons affichés".to_string(),
            Page::TaillesInterface => "Taille de l'interface".to_string(),
            Page::Images => "Jaquettes et bannières".to_string(),
            Page::Tags => "Collections".to_string(),
            Page::OptionsTag(t) => t.clone(),
            Page::Sauvegardes => "Sauvegardes".to_string(),
            Page::Donnees => "Données".to_string(),
            Page::MisesAJour => "Mises à jour".to_string(),
            Page::Statistiques => "Statistiques".to_string(),
            Page::Astuces => "Astuces".to_string(),
            Page::Fichiers(_, Some(d)) => d.display().to_string(),
            Page::Fichiers(_, None) => "Choisir un lecteur".to_string(),
            Page::Revue => "Jeux trouvés".to_string(),
            Page::Dialogue => "Confirmation".to_string(),
            Page::Quitter => "Quitter\u{a0}?".to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
