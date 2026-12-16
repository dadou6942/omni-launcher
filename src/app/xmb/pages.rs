//! Contenu des pages du menu XMB : chaque page est une liste d'éléments, et
//! chaque élément déclenche un effet. Tout passe par la même navigation.

mod jeu;
mod modales;
mod reglages;

pub(super) use modales::ACTIONS_REVUE;

use super::*;
use crate::config::{Glyphes, StylePleinEcran, Theme};
use crate::maj;

/// Où mène la sélection d'un fichier ou d'un dossier.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum But {
    Ajouter,
    Scanner,
    Localiser(u64),
    Icone(u64),
    Image(u64, Genre),
    Exporter,
    Importer,
}

impl But {
    pub(super) fn extensions(&self) -> &'static [&'static str] {
        match self {
            But::Ajouter | But::Localiser(_) => &["exe"],
            But::Icone(_) => &["png", "jpg", "jpeg", "ico", "bmp", "webp"],
            But::Image(..) => &["png", "jpg", "jpeg", "webp"],
            But::Importer => &["json"],
            But::Scanner | But::Exporter => &[],
        }
    }

    pub(super) fn cherche_un_dossier(&self) -> bool {
        matches!(self, But::Scanner | But::Exporter)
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
    Tri,
    Bibliotheque,
    DossiersDeJeux,
    Apparence,
    Themes,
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
    TempsDeJeu(u64),
    NouveauTag(u64),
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Visuel {
    Jeu(u64),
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
        titre: titre.into(),
        detail: detail.into(),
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
        Effet::Saisir(titre.to_string(), initial, s),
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
                page("🏷", "Tags", "Renommer ou supprimer", Page::Tags),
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
            e.push(info(
                "Aucune collection",
                "Bouton d'options sur un jeu, puis Tags",
            ));
        }
        // Sans aucun jeu, quatre collections vides n'apprennent rien.
        if !self.bib.config.jeux.is_empty() {
            e.extend(Intelligente::TOUTES.into_iter().map(|i| {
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
            Page::Tri => [
                Tri::Nom,
                Tri::DernierLancement,
                Tri::DateAjout,
                Tri::TempsDeJeu,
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
                            "Plus grande en plein écran sur un écran 4K"
                        } else {
                            ""
                        },
                        Action::ChangerEchelle(e),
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
                    "Renommer le tag",
                    "",
                    t.clone(),
                    Saisie::RenommerTag(t.clone()),
                ),
                interne(
                    "🗑",
                    "Supprimer le tag",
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
                    "",
                    Action::OuvrirDonnees,
                ),
                action("📄", "Ouvrir le journal", "", Action::OuvrirJournal),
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

    /// Titre affiché au-dessus d'une sous-page.
    pub(super) fn titre_page_xmb(&self, p: &Page) -> String {
        let nom = |id: &u64| self.bib.jeu(*id).map(|j| j.nom.clone()).unwrap_or_default();
        match p {
            Page::Collection(t) => t.clone(),
            Page::Intelligente(i) => i.libelle().to_string(),
            Page::ParStatut(s) => s.libelle().to_string(),
            Page::Recherche => format!("Recherche\u{a0}: {}", self.recherche),
            Page::OptionsJeu(id) => nom(id),
            Page::StatutJeu(id) => format!("{}\u{a0}: statut", nom(id)),
            Page::TagsJeu(id) => format!("{}\u{a0}: tags", nom(id)),
            Page::ImagesJeu(id) => format!("{}\u{a0}: images", nom(id)),
            Page::Tri => "Trier par".to_string(),
            Page::Bibliotheque => "Bibliothèque".to_string(),
            Page::DossiersDeJeux => "Dossiers de jeux".to_string(),
            Page::Apparence => "Apparence".to_string(),
            Page::Themes => "Thème".to_string(),
            Page::Accents => "Couleur d'accent".to_string(),
            Page::TaillesTuile => "Taille des tuiles".to_string(),
            Page::PleinEcran => "Plein écran et manette".to_string(),
            Page::StyleEcran => "Style du plein écran".to_string(),
            Page::ChoixGlyphes => "Boutons affichés".to_string(),
            Page::TaillesInterface => "Taille de l'interface".to_string(),
            Page::Images => "Jaquettes et bannières".to_string(),
            Page::Tags => "Tags".to_string(),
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
mod tests {
    use super::*;
    use crate::app::essais::{app_de_test, config_de_reference, verifier_reference};

    fn ligne(e: &Element) -> String {
        let visuel = match e.visuel {
            Visuel::Jeu(id) => format!("jeu {id}"),
            Visuel::Glyphe(g) => g.to_string(),
        };
        let effet = match &e.effet {
            Effet::Aucun => "-".to_string(),
            Effet::Action(a) => format!("{a:?}"),
            Effet::Ouvrir(p) => format!("Ouvrir({p:?})"),
            Effet::Saisir(titre, initial, s) => format!("Saisir({titre:?}, {initial:?}, {s:?})"),
            Effet::Interne(i) => format!("{i:?}"),
        };
        format!("  {visuel} | {} | {} | {effet}", e.titre, e.detail)
    }

    #[test]
    fn une_collection_ou_un_statut_vide_affiche_une_ligne_d_information() {
        let mut app = app_de_test("pages_vides", config_de_reference());
        let e = app.elements_page(&Page::Collection("Inexistant".into()));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].titre, "Aucun jeu dans cette collection");
        assert!(matches!(e[0].effet, Effet::Aucun));
        for j in &mut app.bib.config.jeux {
            j.statut = crate::config::Statut::Aucun;
        }
        let e = app.elements_page(&Page::ParStatut(crate::config::Statut::Termine));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].titre, "Aucun jeu avec ce statut");
    }

    fn bloc(titre: &str, elements: &[Element]) -> String {
        let lignes: Vec<String> = elements.iter().map(ligne).collect();
        format!("[{titre}]\n{}\n", lignes.join("\n"))
    }

    /// Tout le contenu du menu plein écran sur la bibliothèque de référence :
    /// titres, détails, glyphes, effets et ordre des éléments.
    #[test]
    fn contenu_des_pages_fige() {
        let mut app = app_de_test("pages", config_de_reference());
        app.recherche = "coop".into();
        let racine = app.bib.dossiers.racine.display().to_string();
        let mut texte = String::new();
        for categorie in [
            Categorie::Jeux,
            Categorie::Recents,
            Categorie::Favoris,
            Categorie::Collections,
            Categorie::Parametres,
            Categorie::Quitter,
        ] {
            texte += &bloc(
                &format!("{categorie:?}"),
                &app.elements_categorie(categorie),
            );
        }
        let pages = [
            Page::Collection("Coop".into()),
            Page::Intelligente(Intelligente::AFinir),
            Page::ParStatut(Statut::EnCours),
            Page::Recherche,
            Page::OptionsJeu(1),
            Page::OptionsJeu(3),
            Page::StatutJeu(1),
            Page::TagsJeu(1),
            Page::ImagesJeu(1),
            Page::Tri,
            Page::Bibliotheque,
            Page::DossiersDeJeux,
            Page::Apparence,
            Page::Themes,
            Page::Accents,
            Page::TaillesTuile,
            Page::PleinEcran,
            Page::StyleEcran,
            Page::ChoixGlyphes,
            Page::TaillesInterface,
            Page::Images,
            Page::Tags,
            Page::OptionsTag("Coop".into()),
            Page::Sauvegardes,
            Page::Donnees,
            Page::MisesAJour,
            Page::Statistiques,
            Page::Astuces,
            Page::Revue,
            Page::Dialogue,
            Page::Quitter,
        ];
        for p in &pages {
            let titre = format!("{p:?} : {}", app.titre_page_xmb(p));
            texte += &bloc(&titre, &app.elements_page(p));
        }
        let texte = texte
            .replace(&racine, "<donnees>")
            .replace(maj::VERSION_ACTUELLE, "<version>");
        verifier_reference("src/app/xmb/pages_reference.txt", &texte);
    }

    #[test]
    fn le_menu_d_un_jeu_dit_toutes_ses_valeurs_et_rien_d_autre() {
        let mut app = app_de_test("pages_valeurs", config_de_reference());
        for id in [1, 3] {
            for e in app.elements_page(&Page::OptionsJeu(id)) {
                let a_une_valeur = matches!(e.effet, Effet::Ouvrir(_) | Effet::Saisir(..));
                assert!(
                    !a_une_valeur || !e.detail.is_empty(),
                    "jeu {id}, « {} » ne dit pas sa valeur",
                    e.titre
                );
                assert_ne!(e.titre, "Trier la bibliothèque", "ne concerne pas ce jeu");
            }
        }
        // Le tri reste proposé avec les réglages de la bibliothèque.
        let reglages = app.elements_page(&Page::Bibliotheque);
        assert!(
            reglages
                .iter()
                .any(|e| matches!(&e.effet, Effet::Ouvrir(Page::Tri)))
        );
    }

    #[test]
    fn favoris_et_recents_vides_ne_proposent_pas_d_ajouter_un_jeu() {
        let app = app_de_test("pages_vide_sans_ajout", Config::default());
        let titres = |e: Vec<Element>| e.into_iter().map(|e| e.titre).collect::<Vec<_>>();
        assert_eq!(
            titres(app.elements_categorie(Categorie::Favoris)),
            ["Aucun favori pour l'instant"]
        );
        assert_eq!(
            titres(app.elements_categorie(Categorie::Recents)),
            ["Aucun jeu lancé pour l'instant"]
        );
        // La catégorie « Jeux » garde ses boutons d'ajout.
        let jeux = titres(app.elements_categorie(Categorie::Jeux));
        assert!(jeux.contains(&"Ajouter un jeu".to_string()), "{jeux:?}");

        // Une bibliothèque garnie mais sans favori : pas de boutons non plus.
        let garnie = app_de_test("pages_garnie_sans_favori", {
            let mut c = config_de_reference();
            c.jeux.iter_mut().for_each(|j| j.favori = false);
            c
        });
        let favoris = titres(garnie.elements_categorie(Categorie::Favoris));
        assert_eq!(favoris, ["Aucun favori pour l'instant"]);
    }

    #[test]
    fn bibliotheque_vide_et_recherche_sans_resultat() {
        let mut app = app_de_test("pages_vide", Config::default());
        let titres = |e: Vec<Element>| e.into_iter().map(|e| e.titre).collect::<Vec<_>>();
        let premiere = app.elements_categorie(Categorie::Jeux).remove(0);
        assert_eq!(premiere.titre, "Ajouter un jeu");
        assert!(
            premiere
                .detail
                .starts_with("Aucun jeu dans la bibliothèque")
        );
        assert!(
            matches!(premiere.effet, Effet::Ouvrir(_)),
            "le curseur démarre sur une ligne qui agit"
        );
        assert_eq!(
            titres(app.elements_categorie(Categorie::Collections)),
            ["Aucune collection"]
        );
        app.recherche = "zzz".into();
        assert_eq!(
            titres(app.elements_page(&Page::Recherche)),
            ["Aucun résultat pour «\u{a0}zzz\u{a0}»"]
        );
    }
}
