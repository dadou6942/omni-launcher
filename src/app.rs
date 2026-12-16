//! Interface principale : bibliothèque, recherche, scan, dialogues.
//! Les vues Paramètres, Statistiques et le mode plein écran sont dans les
//! sous-modules.

mod actions;
mod ajout;
mod barre;
mod composants;
mod contenu;
mod detail;
mod dialogues;
mod donnees;
mod entrees;
mod liste;
mod mises_a_jour;
mod palette;
mod parametres;
mod statistiques;
mod tuile;
mod tv;
mod visuels;
mod xmb;

use crate::bibliotheque::{self, Bibliotheque, ErreurLancement, Filtre, Intelligente, Section};
use crate::config::{
    Affichage, Chargement, Config, Dossiers, Jeu, Statut, TAILLE_TUILE_MAX, TAILLE_TUILE_MIN, Tri,
    cle_chemin, maintenant,
};
use crate::icons::{self, ChargeurIcones, Genre};
use crate::journal;
use crate::maj;
use crate::manette::{self, Commande, MsgManette};
use crate::partie::{self, MsgPartie};
use crate::platform;
use crate::sauvegarde::{self, InfoSauvegarde};
use crate::scan::{self, Candidat};
use crate::stats;
use crate::steamgriddb;
use crate::theme;
use crate::verif_import;
use composants::{carte, ligne_tronquee, puce, titre_section};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, RichText, Sense, Stroke, Vec2,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use tuile::{
    apercu_notes, couleur_statut, entrees_modifier, interactions_jeu, marquer_statut, resume_jeu,
    voile,
};

const DUREE_NOTIF: Duration = Duration::from_secs(4);
/// Intervalle entre deux enregistrements du temps d'une partie en cours.
const POINT_DE_CONTROLE: Duration = Duration::from_secs(5 * 60);
/// Délai entre le lancement d'un jeu et la réduction du launcher, le temps
/// de lire la notification.
const DELAI_REDUCTION: Duration = Duration::from_millis(1200);
/// Proportions d'une jaquette : 600x900.
const RATIO_JAQUETTE: f32 = 1.5;
/// Longueur de l'aperçu des notes dans les infobulles.
const APERCU_NOTES_MAX: usize = 90;

/// Action différée exécutée après la fermeture d'une boîte de dialogue.
type ActionDialogue = Box<dyn FnOnce(&mut App, &egui::Context)>;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Vue {
    Bibliotheque,
    Parametres,
    Statistiques,
}

/// Interrupteurs des réglages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reglage {
    Recents,
    FermerFin,
    FondAnime,
    Sons,
    DemarrerPleinEcran,
    BasculeManette,
    VerifierMaj,
}

/// Un réglage et sa nouvelle valeur : le menu XMB et la palette le partagent.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Parametre {
    Basculer(Reglage),
    Accent(Option<[u8; 3]>),
    TailleTuile(f32),
    Style(crate::config::StylePleinEcran),
    Glyphes(crate::config::Glyphes),
}

#[derive(Clone, Debug)]
enum Action {
    Selectionner(u64),
    FermerDetail,
    AllerSection(Section),
    Ouvrir(Vue),
    Ajouter,
    Scanner,
    Rescanner,
    BasculerPleinEcran,
    BasculerBarre,
    Palette,
    Aide,
    ChangerAffichage(Affichage),
    ChangerTri(Tri),
    ChangerTheme(crate::config::Theme),
    ChangerEchelle(crate::config::Echelle),
    /// Réglage du plein écran ou de l'apparence, partagé avec le menu XMB.
    Regler(Parametre),
    DemanderRestauration(usize),
    RenommerTagPartout(String),
    SupprimerTagPartout(String),
    Exporter,
    Importer,
    VerifierIntrouvables,
    /// Lance un jeu choisi au hasard parmi ceux qu'on voit.
    JeuAuHasard,
    RetirerIntrouvables,
    RecupererImages,
    VerifierMaj,
    OuvrirDonnees,
    OuvrirJournal,
    CopierRapport,
    RejouerMessage,
    OuvrirSauvegardes,
    OuvrirPageCle,
    ViderCache,
    Quitter,
    Lancer(u64),
    BasculerFavori(u64),
    DebuterRenommage(u64),
    Renommer(u64, String),
    ChangerIcone(u64),
    RetablirIcone(u64),
    OuvrirEmplacement(u64),
    EditerArguments(u64),
    EditerTags(u64),
    EditerNotes(u64),
    EditerVisuels(u64),
    DemanderRetrait(u64),
    DemanderSuppression(u64),
}

enum Dialogue {
    Retirer(u64),
    Supprimer {
        id: u64,
        cible: PathBuf,
    },
    SuppressionRefusee {
        id: u64,
        raison: String,
    },
    Introuvable(u64),
    /// Noms relevés à l'ouverture, pour ne pas interroger le disque à chaque image.
    RetirerIntrouvables {
        noms: Vec<String>,
    },
    Arguments {
        id: u64,
        texte: String,
    },
    Tags {
        id: u64,
        saisie: String,
    },
    Notes {
        id: u64,
        statut: Statut,
        texte: String,
    },
    RenommerTag {
        ancien: String,
        texte: String,
    },
    SupprimerTag(String),
    Restaurer(InfoSauvegarde),
    Importer {
        config: Box<Config>,
        fichier: String,
        /// Jeux du fichier absents de la bibliothèque, comptés à l'ouverture.
        nouveaux: usize,
    },
}

enum MsgScan {
    Progression {
        fait: usize,
        total: usize,
        nom: String,
    },
    Fini(Vec<Candidat>),
}

struct ScanEnCours {
    reception: Receiver<MsgScan>,
    annule: Arc<AtomicBool>,
    fait: usize,
    total: usize,
    nom: String,
}

struct Revue {
    candidats: Vec<Candidat>,
}

struct Renommage {
    id: u64,
    texte: String,
    premiere_frame: bool,
}

struct Notification {
    texte: String,
    erreur: bool,
    /// Reste affichée, avec un bouton pour la fermer : réservée aux erreurs
    /// après lesquelles l'utilisateur doit agir (bibliothèque non enregistrée).
    persistante: bool,
    depuis: Instant,
}

impl Notification {
    fn expiree(&self) -> bool {
        !self.persistante && self.depuis.elapsed() > DUREE_NOTIF
    }
}

/// Jeu lancé dont on mesure le temps de jeu.
struct PartieEnCours {
    id: u64,
    nom: String,
    /// Horodatage de détection du jeu, une fois qu'il tourne.
    debut: Option<u64>,
    reception: Receiver<MsgPartie>,
    /// Dernier instant où le jeu a été vu actif (0 : pas encore vu).
    dernier_vu: Arc<AtomicU64>,
    /// Dernier enregistrement du temps joué (point de contrôle).
    dernier_point: Instant,
}

pub struct App {
    bib: Bibliotheque,
    icones: ChargeurIcones,
    vue: Vue,
    recherche: String,
    focus_recherche: bool,
    section: Section,
    filtre_statut: Option<Statut>,
    /// Jeu sélectionné, montré dans le panneau de détail.
    selection: Option<u64>,
    /// Colonnes de la dernière image de la bibliothèque (1 en liste), pour
    /// déplacer la sélection aux flèches.
    colonnes_bureau: usize,
    /// Faire défiler la bibliothèque jusqu'à la sélection à la prochaine image.
    defiler_bureau: bool,
    /// Dernier message affiché (texte, erreur) : « Rejouer le dernier message »
    /// le remontre quand il a disparu avant d'être lu.
    dernier_message: Option<(String, bool)>,
    /// Dernier jeu montré, le temps que le panneau se referme.
    detail_affiche: Option<u64>,
    /// Jeux introuvables encore à proposer (relocaliser ou retirer), le
    /// prochain en fin de liste.
    introuvables_a_proposer: Vec<u64>,
    palette: Option<palette::EtatPalette>,
    aide_ouverte: bool,
    renommage: Option<Renommage>,
    dialogue: Option<Dialogue>,
    scan: Option<ScanEnCours>,
    revue: Option<Revue>,
    notification: Option<Notification>,
    /// Une erreur a été notifiée pendant l'image en cours.
    erreur_du_tour: bool,
    /// Mises à la corbeille en cours : (jeu, message de fin ou d'échec).
    suppressions: Vec<Receiver<(u64, Result<String, String>)>>,
    parties: Vec<PartieEnCours>,
    reduire_a: Option<Instant>,
    /// La taille de fenêtre mémorisée a été vérifiée au premier affichage.
    fenetre_verifiee: bool,
    /// Une modification attend la fin d'un glisser pour être enregistrée.
    sauvegarde_differee: bool,
    sauvegardes: Vec<InfoSauvegarde>,
    /// Lecture des sauvegardes en cours dans un fil : 10 configurations
    /// complètes à analyser prendraient près d'une seconde sur l'interface.
    sauvegardes_en_lecture: Option<Receiver<Vec<InfoSauvegarde>>>,
    /// Réparation des dossiers de collections en cours dans un fil (migration).
    reparation_en_cours: Option<Receiver<Vec<bibliotheque::Reparation>>>,
    manette: Receiver<MsgManette>,
    manette_connectee: Option<(String, crate::manette::FamilleManette)>,
    commandes: Vec<Commande>,
    mode_tv: bool,
    tv: tv::EtatTv,
    xmb: xmb::EtatXmb,
    cle_sgdb: String,
    edition_visuels: Option<visuels::EditionVisuels>,
    lot_visuels: Option<visuels::LotVisuels>,
    maj: mises_a_jour::EtatMaj,
    /// Zoom d'egui avec lequel la taille d'écran de l'image courante a été
    /// mesurée : celui de l'image précédente, `None` à la première.
    zoom_mesure: Option<f32>,
}

impl App {
    /// `dossiers` vient de `main`, qui l'a déjà détecté : le test d'écriture
    /// dans `donnees\` n'est pas refait.
    pub fn nouveau(ctx: &egui::Context, dossiers: Dossiers) -> Self {
        journal::info(format_args!(
            "Démarrage {}, données dans {}",
            maj::VERSION_ACTUELLE,
            dossiers.racine.display()
        ));
        let repli = dossiers.repli;
        if let Some(repli) = repli {
            journal::info(format_args!(
                "Repli des données\u{a0}: {}",
                repli.message(&dossiers.racine)
            ));
        }
        let chargement = Config::lire_fichier(&dossiers.config);
        let copie_invalide = match &chargement {
            Chargement::Corrompue(copie) => Some(copie.clone()),
            _ => None,
        };
        let plus_recente = match &chargement {
            Chargement::PlusRecente(version) => Some(*version),
            _ => None,
        };
        let (config, illisible) = match chargement {
            Chargement::Lue(config) => (config, None),
            Chargement::Absente | Chargement::Corrompue(_) => (Config::default(), None),
            Chargement::PlusRecente(version) => {
                (Config::default(), Some(format!("format {version}")))
            }
            Chargement::Illisible(raison) => (Config::default(), Some(raison)),
        };
        theme::appliquer(ctx, config.theme, config.accent_perso);
        // Copie de la configuration telle qu'elle était au premier lancement du
        // jour. Un fichier inutilisable n'en prend pas la place : il chasserait
        // une bonne copie des plus anciennes.
        if copie_invalide.is_none() && illisible.is_none() {
            let copie = sauvegarde::sauvegarde_du_jour(&dossiers);
            let _ = journal::noter("Sauvegarde du jour", copie);
        }
        // La taille de fenêtre mémorisée ne doit pas rouvrir en plein écran.
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));

        let manette = manette::demarrer(ctx.clone());
        let mut app = Self::avec_donnees(ctx, dossiers, config, manette);
        if let Some(repli) = repli {
            app.signaler_repli(repli);
        }
        if let Some(version) = plus_recente {
            app.signaler_config_plus_recente(version);
        } else if let Some(raison) = illisible {
            app.bloquer_ecriture(raison);
        }
        if let Some(copie) = copie_invalide {
            app.signaler_config_invalide(copie.as_deref());
        }
        app.proposer_introuvables();
        if app.bib.config.verifier_maj {
            app.chercher_maj(ctx, false);
        }
        if app.bib.config.demarrer_plein_ecran {
            app.basculer_mode_tv(ctx);
        }
        app
    }

    /// Construit l'état à partir de données déjà lues, sans manette ni réseau :
    /// c'est aussi le point d'entrée des tests.
    fn avec_donnees(
        ctx: &egui::Context,
        dossiers: Dossiers,
        config: Config,
        manette: Receiver<MsgManette>,
    ) -> Self {
        let icones = ChargeurIcones::nouveau(ctx, &dossiers);
        let cle_sgdb = steamgriddb::lire_cle(&dossiers);
        let mut bib = Bibliotheque::nouvelle(dossiers, config);
        let reparation_en_cours = Self::lancer_reparation(&mut bib, ctx);
        Self {
            bib,
            icones,
            vue: Vue::Bibliotheque,
            recherche: String::new(),
            focus_recherche: false,
            section: Section::Tout,
            filtre_statut: None,
            selection: None,
            dernier_message: None,
            colonnes_bureau: 1,
            defiler_bureau: false,
            detail_affiche: None,
            introuvables_a_proposer: Vec::new(),
            palette: None,
            aide_ouverte: false,
            renommage: None,
            dialogue: None,
            scan: None,
            revue: None,
            notification: None,
            erreur_du_tour: false,
            suppressions: Vec::new(),
            parties: Vec::new(),
            reduire_a: None,
            fenetre_verifiee: false,
            sauvegarde_differee: false,
            sauvegardes: Vec::new(),
            sauvegardes_en_lecture: None,
            reparation_en_cours,
            manette,
            manette_connectee: None,
            commandes: Vec::new(),
            mode_tv: false,
            tv: tv::EtatTv::default(),
            xmb: xmb::EtatXmb::default(),
            cle_sgdb,
            edition_visuels: None,
            zoom_mesure: None,
            lot_visuels: None,
            maj: mises_a_jour::EtatMaj::Inconnu,
        }
    }

    // ------------------------------------------------------------------
    // Utilitaires
    // ------------------------------------------------------------------

    /// `config.json` existe mais n'a pas pu être lu : la session continue sur
    /// une bibliothèque vide, sans jamais remplacer le fichier.
    fn bloquer_ecriture(&mut self, raison: String) {
        self.notifier_erreur_persistante(format!(
            "config.json est illisible ({raison}). Rien ne sera enregistré : \
             fermez puis relancez Omni Launcher."
        ));
        self.bib.ecriture_bloquee = Some(raison);
    }

    /// `config.json` était invalide : il a été mis de côté en `.bak` et la
    /// session repart d'une bibliothèque vide. Sans ce message, l'utilisateur
    /// recommencerait sa bibliothèque pendant que les bonnes copies
    /// quotidiennes disparaissent une à une.
    fn signaler_config_invalide(&mut self, copie: Option<&str>) {
        let copie = copie.unwrap_or("config.json.<date>.bak");
        self.notifier_erreur_persistante(format!(
            "config.json était invalide : il a été mis de côté en {copie}. \
             Restaurez une copie depuis Paramètres, Sauvegardes."
        ));
    }

    /// `config.json` vient d'une version plus récente : il reste intact et rien
    /// n'est enregistré, sinon la première sauvegarde l'écraserait par une
    /// bibliothèque vide.
    fn signaler_config_plus_recente(&mut self, version: u32) {
        self.notifier_erreur_persistante(format!(
            "config.json a été écrit par une version plus récente d'Omni Launcher \
             (format {version}, celle-ci lit jusqu'au format {}). Il n'est pas modifié \
             et rien ne sera enregistré : relancez la version récente.",
            crate::config::VERSION_CONFIG
        ));
        self.bib.ecriture_bloquee = Some(format!("format {version} plus récent"));
    }

    /// Les données ne sont pas à côté de l'exe : on le dit, car l'utilisateur
    /// verrait sinon une bibliothèque vide. Dans %TEMP% elles peuvent même
    /// disparaître, ce qui garde le message à l'écran.
    fn signaler_repli(&mut self, repli: crate::config::Repli) {
        let texte = repli.message(&self.bib.dossiers.racine);
        match repli {
            crate::config::Repli::AppData => self.notifier(texte),
            crate::config::Repli::Temp => self.notifier_erreur_persistante(texte),
        }
    }

    fn sauver(&mut self) {
        self.sauvegarde_differee = false;
        if let Err(e) = self.bib.sauver() {
            self.notifier_erreur(format!(
                "Impossible d'enregistrer la configuration\u{a0}: {e}"
            ));
        }
    }

    fn notifier(&mut self, texte: impl Into<String>) {
        // Une erreur signalée pendant cette image reste visible : sans cela,
        // « Jeu ajouté » recouvrirait aussitôt « Impossible d'enregistrer ».
        if self.erreur_du_tour || self.notification_persistante() {
            return;
        }
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), false));
        self.notification = Some(Notification {
            texte,
            erreur: false,
            persistante: false,
            depuis: Instant::now(),
        });
    }

    fn notification_persistante(&self) -> bool {
        self.notification.as_ref().is_some_and(|n| n.persistante)
    }

    fn notifier_erreur(&mut self, texte: impl Into<String>) {
        self.erreur_du_tour = true;
        if self.notification_persistante() {
            return;
        }
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), true));
        self.notification = Some(Notification {
            texte,
            erreur: true,
            persistante: false,
            depuis: Instant::now(),
        });
    }

    /// Erreur qui doit rester à l'écran jusqu'à ce que l'utilisateur la ferme.
    fn notifier_erreur_persistante(&mut self, texte: impl Into<String>) {
        self.erreur_du_tour = true;
        let texte = texte.into();
        self.dernier_message = Some((texte.clone(), true));
        self.notification = Some(Notification {
            texte,
            erreur: true,
            persistante: true,
            depuis: Instant::now(),
        });
    }

    fn appliquer_theme(&self, ctx: &egui::Context) {
        theme::appliquer(ctx, self.bib.config.theme, self.bib.config.accent_perso);
    }

    /// Au premier affichage, rend une taille normale à une fenêtre minuscule.
    ///
    /// eframe mémorise la géométrie même quand la fenêtre est réduite (elle
    /// l'est pendant une partie) : Windows donne alors une taille nulle, que
    /// le lancement suivant restaure en 64 × 64 sans tenir compte du minimum.
    fn verifier_taille_fenetre(&mut self, ctx: &egui::Context) {
        if self.fenetre_verifiee {
            return;
        }
        self.fenetre_verifiee = true;
        let (interieur, ecran, reduite) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.monitor_size, v.minimized == Some(true))
        });
        let Some(interieur) = interieur else { return };
        if reduite || !fenetre_trop_petite(interieur.size()) {
            return;
        }
        let taille = egui::Vec2::from(theme::TAILLE_FENETRE);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(taille));
        if let Some(ecran) = ecran {
            let coin = ((ecran - taille) / 2.0).max(egui::Vec2::ZERO);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(coin.to_pos2()));
        }
    }

    fn fenetres(&mut self, ctx: &egui::Context) {
        self.fenetre_scan(ctx);
        self.fenetre_lot(ctx);
        // Le menu XMB présente ces fenêtres sous forme de pages.
        if !(self.mode_tv && self.style_xmb()) {
            self.fenetre_revue(ctx);
            self.fenetre_dialogue(ctx);
            self.fenetre_visuels(ctx);
        }
    }

    /// Annule le scan ou la récupération d'images en cours.
    fn annuler_taches(&self) {
        if let Some(scan) = &self.scan {
            scan.annule.store(true, Ordering::Relaxed);
        }
        self.annuler_lot();
    }

    fn afficher_notification(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.notification else { return };
        let p = theme::p();
        if n.expiree() {
            self.notification = None;
            return;
        }
        if !n.persistante {
            ctx.request_repaint_after(DUREE_NOTIF.saturating_sub(n.depuis.elapsed()));
        }
        let mut fermer = false;

        let panneau_bas = self.tv.hauteur_bas;
        let marge = marge_basse_notification(self.mode_tv, self.style_xmb(), panneau_bas);
        egui::Area::new(egui::Id::unique("notification"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -marge])
            .order(egui::Order::Foreground)
            .interactable(n.persistante)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.bg_menu)
                    .stroke(Stroke::new(
                        1.0,
                        if n.erreur {
                            p.danger
                        } else {
                            p.accent.linear_multiply(0.5)
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&n.texte).color(if n.erreur {
                            p.danger
                        } else {
                            p.fg
                        }));
                        if n.persistante {
                            fermer = ui.button("Fermer").clicked();
                        }
                    });
            });
        if fermer {
            self.notification = None;
        }
    }
}

/// Distance entre le bas de l'écran et la notification. En plein écran elle se
/// pose au-dessus de ce qui occupe le bas : la barre d'aide du XMB, ou le
/// panneau de détails de la Grille (`panneau_bas`).
fn marge_basse_notification(mode_tv: bool, xmb: bool, panneau_bas: f32) -> f32 {
    const MARGE: f32 = 20.0;
    match (mode_tv, xmb) {
        (false, _) => MARGE,
        (true, true) => MARGE + xmb::HAUTEUR_BARRE_AIDE,
        (true, false) => MARGE + panneau_bas,
    }
}

/// Fenêtre plus petite que le minimum autorisé, sur l'un des deux axes.
fn fenetre_trop_petite(taille: egui::Vec2) -> bool {
    let [largeur, hauteur] = theme::TAILLE_MIN_FENETRE;
    taille.x < largeur || taille.y < hauteur
}

impl eframe::App for App {
    /// Tourne aussi quand la fenêtre est réduite : c'est ici qu'on suit les
    /// parties en cours et qu'on fait revenir le launcher à la fin.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.erreur_du_tour = false;
        if let Some(t) = self.reduire_a {
            if Instant::now() >= t {
                self.reduire_a = None;
                if self.parties.is_empty() {
                    // Rien à suivre (lancement raté entre-temps) : comportement d'origine.
                    if self.bib.config.fermer_apres_lancement && !self.mode_tv {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            } else {
                ctx.request_repaint_after(t - Instant::now());
            }
        }
        self.suivre_parties(ctx);
        self.suivre_sauvegardes(ctx);
        self.suivre_reparation(ctx);
        self.suivre_manette(ctx);
        if self.sauvegarde_differee && !ctx.input(|i| i.pointer.any_down()) {
            self.sauver();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = theme::p();

        self.verifier_taille_fenetre(&ctx);
        self.appliquer_echelle(&ctx);
        self.icones.recevoir(&ctx);
        self.suivre_scan();
        self.suivre_suppressions();
        self.suivre_visuels();
        self.suivre_lot();
        self.suivre_maj();
        self.proposer_introuvable_suivant();
        self.corriger_section();
        let mut actions = Vec::new();
        self.raccourcis_clavier(&ctx, &mut actions);
        if self.mode_tv && (self.dialogue.is_none() || self.style_xmb()) {
            self.clavier_tv(&ctx);
        }
        self.traiter_commandes(&ctx, &mut actions);

        if self.mode_tv && self.style_xmb() {
            self.vue_xmb(ui);
        } else if self.mode_tv {
            self.vue_tv(ui, &mut actions);
        } else {
            self.barre_laterale(ui, &mut actions);
            egui::Panel::top("barre_haut")
                .frame(egui::Frame::new().fill(p.bg_main))
                .show_separator_line(false)
                .show(ui, |ui| self.barre_haut(ui, &mut actions));
            if self.vue == Vue::Bibliotheque {
                self.panneau_detail(ui, &mut actions);
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg_main))
                .show(ui, |ui| match self.vue {
                    Vue::Bibliotheque => self.bibliotheque(ui, &mut actions),
                    Vue::Parametres => self.parametres(ui),
                    Vue::Statistiques => self.statistiques(ui),
                });
        }

        self.fenetres(&ctx);
        self.fenetre_palette(&ctx, &mut actions);
        self.fenetre_aide(&ctx);

        for a in actions {
            self.executer(a, &ctx);
        }
        self.afficher_notification(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.enregistrer_parties_en_cours();
        if self.lot_visuels.is_some() {
            // Un lot en cours a déjà modifié des jeux : ne pas les perdre.
            self.annuler_lot();
            self.sauver();
        }
    }
}

#[cfg(test)]
mod essais;

#[cfg(test)]
mod tests;
