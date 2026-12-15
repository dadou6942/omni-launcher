//! Interface principale : bibliothèque, recherche, scan, dialogues.
//! Les vues Paramètres, Statistiques et le mode plein écran sont dans les
//! sous-modules.

mod actions;
mod ajout;
mod barre;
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

use crate::bibliotheque::{Bibliotheque, ErreurLancement, Filtre, Intelligente, Section};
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
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, RichText, Sense, Stroke, Vec2,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
        let dossiers_repares = bib.reparer_dossiers_collections();
        let mut app = Self {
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
            manette,
            manette_connectee: None,
            commandes: Vec::new(),
            mode_tv: false,
            tv: tv::EtatTv::default(),
            xmb: xmb::EtatXmb::default(),
            cle_sgdb,
            edition_visuels: None,
            lot_visuels: None,
            maj: mises_a_jour::EtatMaj::Inconnu,
        };
        if dossiers_repares > 0 {
            app.sauver();
        }
        app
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

fn titre_section(ui: &mut egui::Ui, texte: &str) {
    ui.label(
        RichText::new(texte)
            .size(theme::POLICE_SECTION)
            .family(theme::gras()),
    );
    ui.add_space(theme::ESPACE_S);
}

/// Petite étiquette arrondie cliquable (filtres, tags).
fn puce(ui: &mut egui::Ui, texte: &str, actif: bool) -> egui::Response {
    let p = theme::p();
    let (fond, encre) = if actif {
        (p.accent, p.sur_accent())
    } else {
        (p.bg_btn, p.fg)
    };
    ui.add(
        egui::Button::new(RichText::new(texte).color(encre))
            .fill(fond)
            .min_size(Vec2::new(0.0, theme::HAUTEUR_PUCE))
            .corner_radius(CornerRadius::same((theme::HAUTEUR_PUCE / 2.0) as u8)),
    )
}

fn carte(ui: &mut egui::Ui, titre: &str, contenu: impl FnOnce(&mut egui::Ui)) {
    let p = theme::p();
    egui::Frame::new()
        .fill(p.bg_menu)
        .corner_radius(CornerRadius::same(theme::RAYON_L))
        .inner_margin(egui::Margin::same(theme::ESPACE_L as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(
                    RichText::new(titre)
                        .size(theme::POLICE_CARTE)
                        .family(theme::gras()),
                );
                ui.add_space(4.0);
                contenu(ui);
            });
        });
    ui.add_space(14.0);
}

/// Texte sur une seule ligne, terminé par « … » s'il dépasse `largeur`.
/// `couper_partout` autorise la coupure au milieu d'un mot.
fn ligne_tronquee(
    texte: String,
    police: FontId,
    couleur: Color32,
    largeur: f32,
    couper_partout: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple_singleline(texte, police, couleur);
    job.wrap.max_width = largeur;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = couper_partout;
    job.wrap.overflow_character = Some('…');
    job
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

/// Outils communs aux tests de l'interface : un état complet sur un dossier
/// temporaire, sans manette, sans réseau et sans toucher aux vraies données.
#[cfg(test)]
mod essais {
    use super::*;

    /// Bibliothèque de référence : dates anciennes et fixes, pour que rien ne
    /// dépende du jour où les tests tournent.
    const CONFIG_DE_REFERENCE: &str = r#"{"version":6,"prochain_id":5,"verifier_maj":false,"jeux":[
        {"id":1,"nom":"Cité Néon","exe":"C:/absent/cite.exe","favori":true,"ajoute_le":4000,
         "dernier_lancement":9000,"temps_jeu":7200,"nb_lancements":3,"statut":"EnCours",
         "tags":["Coop","Rétro"],"notes":"Reprendre au chapitre 3","arguments":"-fenetre",
         "sessions":[{"debut":8000,"duree":3600},{"debut":9000,"duree":3600}]},
        {"id":2,"nom":"aventure polaire","exe":"C:/absent/aventure.exe","ajoute_le":3000,
         "dernier_lancement":5000,"temps_jeu":600,"nb_lancements":1,"statut":"Termine",
         "tags":["Coop"],"sessions":[{"debut":5000,"duree":600}]},
        {"id":3,"nom":"Forêt Perdue","exe":"C:/absent/foret.exe","ajoute_le":2000,"statut":"AJouer"},
        {"id":4,"nom":"Dernier Train","exe":"C:/absent/train.exe","ajoute_le":1000,"favori":true}]}"#;

    pub(super) fn config_de_reference() -> Config {
        Config::depuis_json(CONFIG_DE_REFERENCE).expect("configuration de référence valide")
    }

    pub(super) fn app_de_test(nom: &str, config: Config) -> App {
        let racine = std::env::temp_dir().join(format!("omni_app_{nom}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        let (_envoi, manette) = channel();
        App::avec_donnees(
            &egui::Context::default(),
            Dossiers::depuis_racine(racine),
            config,
            manette,
        )
    }

    /// Compare un texte à sa référence enregistrée dans `src/`. Pour accepter
    /// un changement voulu : `OMNI_MAJ_REFERENCES=1 cargo test`.
    pub(super) fn verifier_reference(chemin_relatif: &str, obtenu: &str) {
        let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(chemin_relatif);
        if std::env::var_os("OMNI_MAJ_REFERENCES").is_some() {
            std::fs::write(&chemin, obtenu).expect("écriture de la référence");
            return;
        }
        let attendu = std::fs::read_to_string(&chemin)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            attendu == obtenu,
            "{chemin_relatif} ne correspond plus.\n--- obtenu ---\n{obtenu}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use essais::{app_de_test, config_de_reference};

    #[test]
    fn une_config_invalide_est_signalee_avec_le_moyen_de_la_restaurer() {
        let mut app = app_de_test("config_invalide", Config::default());
        app.signaler_config_invalide(Some("config.json.2026-12-15_101500.bak"));
        let n = app.notification.as_ref().unwrap();
        assert!(n.erreur);
        assert!(
            n.texte.contains("config.json.2026-12-15_101500.bak"),
            "{}",
            n.texte
        );
        assert!(n.texte.contains("Sauvegardes"), "{}", n.texte);
    }

    #[test]
    fn une_erreur_n_est_pas_recouverte_dans_la_meme_image() {
        let mut app = app_de_test("erreur_visible", config_de_reference());
        app.bib.ecriture_bloquee = Some("verrou".into());
        app.sauver();
        app.notifier("Jeu ajouté.");
        let n = app.notification.as_ref().unwrap();
        assert!(n.erreur, "{}", n.texte);
        assert!(
            n.texte
                .starts_with("Impossible d'enregistrer la configuration")
        );

        // À l'image suivante, les messages ordinaires reprennent leur place.
        app.erreur_du_tour = false;
        app.notifier("Jeu ajouté.");
        assert!(!app.notification.as_ref().unwrap().erreur);
    }

    #[test]
    fn une_suppression_ratee_garde_le_jeu_dans_la_bibliotheque() {
        let mut app = app_de_test("suppression_ratee", config_de_reference());
        let absent = app.bib.dossiers.racine.join("dossier_qui_n_existe_pas");
        app.supprimer(1, absent, &egui::Context::default());
        assert!(
            app.bib.jeu(1).is_some(),
            "le jeu attend la fin de l'opération"
        );

        let limite = Instant::now() + Duration::from_secs(20);
        while !app.suppressions.is_empty() && Instant::now() < limite {
            app.erreur_du_tour = false;
            app.suivre_suppressions();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(app.suppressions.is_empty(), "la corbeille n'a pas répondu");
        assert!(app.bib.jeu(1).is_some());
        let n = app.notification.as_ref().unwrap();
        assert!(
            n.erreur
                && n.texte
                    .starts_with("Échec de la suppression de «\u{a0}Cité Néon\u{a0}»")
        );
    }

    #[test]
    fn supprimer_le_tag_affiche_repasse_a_tout() {
        let mut app = app_de_test("section_tag_supprime", config_de_reference());
        app.section = Section::Collection("Rétro".into());
        app.supprimer_tag_partout("Rétro");
        assert_eq!(app.section, Section::Tout);
        // Une autre collection n'est pas touchée.
        app.section = Section::Collection("Coop".into());
        app.supprimer_tag_partout("Rétro");
        assert_eq!(app.section, Section::Collection("Coop".into()));
    }

    #[test]
    fn renommer_le_tag_affiche_suit_la_collection() {
        let mut app = app_de_test("section_tag_renomme", config_de_reference());
        app.section = Section::Collection("coop".into());
        app.renommer_tag_partout("Coop", " Duo ");
        assert_eq!(app.section, Section::Collection("Duo".into()));
        assert!(app.bib.config.jeux.iter().any(|j| j.a_tag("Duo")));
    }

    #[test]
    fn une_collection_vide_est_quittee() {
        let mut app = app_de_test("section_vide", config_de_reference());
        app.section = Section::Collection("Rétro".into());
        app.bib.config.jeux[0].retirer_tag("Rétro");
        app.corriger_section();
        assert_eq!(app.section, Section::Tout);
    }

    /// Une partie détectée il y a `joue` secondes, dont le dernier point date de
    /// `ancien_point`. L'émetteur reste ouvert : un canal fermé vaudrait « fin ».
    fn app_avec_partie(
        nom: &str,
        joue: u64,
        ancien_point: Duration,
    ) -> (App, std::sync::mpsc::Sender<MsgPartie>) {
        let mut app = app_de_test(nom, config_de_reference());
        let (tx, reception) = std::sync::mpsc::channel();
        app.parties.push(PartieEnCours {
            id: 1,
            nom: "Cité Néon".into(),
            debut: Some(maintenant() - joue),
            reception,
            dernier_point: Instant::now()
                .checked_sub(ancien_point)
                .expect("horloge assez avancée"),
        });
        (app, tx)
    }

    #[test]
    fn une_partie_longue_est_enregistree_avant_sa_fin() {
        let (mut app, _tx) = app_avec_partie("point_controle", 600, POINT_DE_CONTROLE * 2);
        let avant = app.bib.jeu(1).unwrap().temps_jeu;
        app.suivre_parties(&egui::Context::default());
        let jeu = app.bib.jeu(1).unwrap();
        assert!(
            jeu.temps_jeu >= avant + 600,
            "{} -> {}",
            avant,
            jeu.temps_jeu
        );
        let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
        assert!(ecrit.contains(&format!(
            "\"duree\": {}",
            jeu.sessions.last().unwrap().duree
        )));
        assert_eq!(app.parties.len(), 1, "la partie continue");
    }

    #[test]
    fn la_liste_des_sauvegardes_arrive_sans_bloquer_l_interface() {
        let mut app = app_de_test("sauvegardes_fil", config_de_reference());
        let dossier = app.bib.dossiers.sauvegardes.clone();
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("config_2026-02-01.json"), "{\"jeux\": []}").unwrap();
        app.rafraichir_sauvegardes();
        // L'appel rend la main ; la liste arrive ensuite, image après image.
        let debut = Instant::now();
        while app.sauvegardes_en_cours_de_lecture() && debut.elapsed() < Duration::from_secs(5) {
            app.suivre_sauvegardes(&egui::Context::default());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.sauvegardes_en_cours_de_lecture());
        assert_eq!(app.sauvegardes.len(), 1);
        assert_eq!(app.sauvegardes[0].nb_jeux, Some(0));
    }

    #[test]
    fn un_fil_de_surveillance_mort_libere_la_partie() {
        let (mut app, tx) = app_avec_partie("fil_mort", 600, Duration::from_secs(10));
        drop(tx);
        app.suivre_parties(&egui::Context::default());
        assert!(app.parties.is_empty(), "la partie ne reste pas en cours");
        let n = app.notification.as_ref().unwrap();
        assert!(n.texte.contains("n'a pas pu être mesuré"), "{}", n.texte);
    }

    #[test]
    fn une_fin_suivie_de_la_fermeture_du_canal_n_est_comptee_qu_une_fois() {
        let (mut app, tx) = app_avec_partie("fin_puis_ferme", 600, Duration::from_secs(10));
        let debut = app.parties[0].debut.unwrap();
        let avant = app.bib.jeu(1).unwrap().sessions.len();
        tx.send(MsgPartie::Fin {
            debut,
            fin: debut + 900,
        })
        .unwrap();
        drop(tx);
        app.suivre_parties(&egui::Context::default());
        assert_eq!(app.bib.jeu(1).unwrap().sessions.len(), avant + 1);
        assert!(
            app.notification
                .as_ref()
                .unwrap()
                .texte
                .contains("terminée")
        );
    }

    #[test]
    fn un_point_de_controle_recent_n_ecrit_rien() {
        let (mut app, _tx) = app_avec_partie("point_recent", 600, Duration::from_secs(10));
        let avant = app.bib.jeu(1).unwrap().sessions.len();
        app.suivre_parties(&egui::Context::default());
        assert_eq!(app.bib.jeu(1).unwrap().sessions.len(), avant);
    }

    #[test]
    fn la_fin_de_partie_remplace_le_point_de_controle() {
        let (mut app, tx) = app_avec_partie("point_puis_fin", 600, POINT_DE_CONTROLE * 2);
        let debut = app.parties[0].debut.unwrap();
        let avant = app.bib.jeu(1).unwrap().clone();
        app.suivre_parties(&egui::Context::default());
        tx.send(MsgPartie::Fin {
            debut,
            fin: debut + 1500,
        })
        .unwrap();
        app.suivre_parties(&egui::Context::default());
        let jeu = app.bib.jeu(1).unwrap();
        assert_eq!(
            jeu.sessions.len(),
            avant.sessions.len() + 1,
            "une seule session"
        );
        assert_eq!(jeu.temps_jeu, avant.temps_jeu + 1500);
        assert_eq!(jeu.sessions.last().unwrap().duree, 1500);
    }

    #[test]
    fn rejouer_le_dernier_message_le_remontre_sans_le_remplacer() {
        let mut app = app_de_test("rejouer", config_de_reference());
        app.rejouer_dernier_message();
        assert!(app.notification.is_none(), "rien à rejouer au départ");
        app.notifier_erreur("Impossible d'enregistrer.");
        app.notification = None;
        app.erreur_du_tour = false;
        app.notifier("Jeu ajouté.");
        app.notification = None;
        app.rejouer_dernier_message();
        let n = app.notification.as_ref().unwrap();
        assert_eq!(n.texte, "Jeu ajouté.");
        assert!(!n.erreur);
        assert_eq!(app.dernier_message.as_ref().unwrap().0, "Jeu ajouté.");
    }

    #[test]
    fn la_notification_se_pose_au_dessus_de_la_barre_d_aide_en_plein_ecran() {
        assert_eq!(marge_basse_notification(false, true, 0.0), 20.0);
        assert_eq!(marge_basse_notification(false, false, 90.0), 20.0);
        assert_eq!(
            marge_basse_notification(true, true, 0.0),
            20.0 + xmb::HAUTEUR_BARRE_AIDE
        );
        assert_eq!(marge_basse_notification(true, false, 90.0), 110.0);
    }

    #[test]
    fn l_echelle_choisie_prime_et_l_automatique_ne_change_rien_au_bureau() {
        use crate::config::Echelle;
        let ctx = egui::Context::default();
        let mut app = app_de_test("echelle", config_de_reference());
        assert_eq!(app.facteur_echelle(&ctx), 1.0);
        app.mode_tv = true;
        // Sans taille d'écran connue, « Automatique » reste à 100 %.
        assert_eq!(app.facteur_echelle(&ctx), 1.0);
        app.changer_echelle(Echelle::Pct150);
        assert_eq!(app.facteur_echelle(&ctx), 1.5);
        app.mode_tv = false;
        assert_eq!(app.facteur_echelle(&ctx), 1.5);
        // egui applique le nouveau zoom au début de la passe suivante.
        ctx.run_ui(Default::default(), |_| app.appliquer_echelle(&ctx))
            .textures_delta
            .clear();
        ctx.run_ui(Default::default(), |_| {})
            .textures_delta
            .clear();
        assert_eq!(ctx.zoom_factor(), 1.5);
        let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
        assert!(ecrit.contains("Pct150"), "le choix n'est pas enregistré");
    }

    #[test]
    fn fermer_une_boite_introuvable_vaut_plus_tard() {
        let mut app = app_de_test("introuvable_fermee", config_de_reference());
        app.dialogue = Some(Dialogue::Introuvable(1));
        app.introuvables_a_proposer = vec![2, 3];
        app.fermer_dialogue();
        assert!(app.dialogue.is_none());
        assert!(
            app.introuvables_a_proposer.is_empty(),
            "la file doit être vidée"
        );
    }

    #[test]
    fn fermer_une_autre_boite_garde_la_file_des_introuvables() {
        let mut app = app_de_test("autre_boite_fermee", config_de_reference());
        app.dialogue = Some(Dialogue::SupprimerTag("Coop".into()));
        app.introuvables_a_proposer = vec![2, 3];
        app.fermer_dialogue();
        assert!(app.dialogue.is_none());
        assert_eq!(app.introuvables_a_proposer, [2, 3]);
    }

    #[test]
    fn config_illisible_bloque_l_ecriture_et_previent() {
        let mut app = app_de_test("illisible", Config::default());
        std::fs::write(&app.bib.dossiers.config, "contenu d'origine").unwrap();
        app.bloquer_ecriture("accès refusé".into());
        assert!(
            app.notification
                .as_ref()
                .unwrap()
                .texte
                .contains("accès refusé")
        );
        app.sauver();
        assert_eq!(
            std::fs::read_to_string(&app.bib.dossiers.config).unwrap(),
            "contenu d'origine"
        );
    }

    #[test]
    fn une_erreur_qui_bloque_l_enregistrement_reste_affichee() {
        let mut app = app_de_test("erreur_persistante", Config::default());
        app.bloquer_ecriture("accès refusé".into());
        let n = app.notification.as_mut().unwrap();
        assert!(n.persistante);
        n.depuis = Instant::now()
            .checked_sub(DUREE_NOTIF * 20)
            .expect("horloge assez avancée");
        assert!(!n.expiree(), "une erreur bloquante ne s'efface pas seule");

        // Une notification ordinaire ou une autre erreur ne la recouvre pas.
        app.erreur_du_tour = false;
        app.notifier("Jeu ajouté.");
        app.notifier_erreur("Autre erreur.");
        assert!(texte_notification(&app).contains("accès refusé"));
    }

    #[test]
    fn une_notification_ordinaire_s_efface_apres_quelques_secondes() {
        let mut app = app_de_test("notif_ordinaire", Config::default());
        app.notifier("Jeu ajouté.");
        let n = app.notification.as_mut().unwrap();
        assert!(!n.persistante && !n.expiree());
        n.depuis = Instant::now()
            .checked_sub(DUREE_NOTIF * 2)
            .expect("horloge assez avancée");
        assert!(n.expiree());
    }

    #[test]
    fn la_config_invalide_est_aussi_persistante() {
        let mut app = app_de_test("invalide_persistante", Config::default());
        app.signaler_config_invalide(None);
        assert!(app.notification.as_ref().unwrap().persistante);
    }

    #[test]
    fn une_config_plus_recente_bloque_l_ecriture_et_previent() {
        let mut app = app_de_test("config_recente", config_de_reference());
        app.signaler_config_plus_recente(99);
        let n = app.notification.as_ref().unwrap();
        assert!(n.erreur && n.persistante);
        assert!(n.texte.contains("plus récente"), "{}", n.texte);
        assert!(app.bib.ecriture_bloquee.is_some());
        assert!(app.bib.sauver().is_err(), "aucune écriture sur le fichier");
    }

    #[test]
    fn le_repli_des_donnees_est_signale_a_l_utilisateur() {
        let mut app = app_de_test("repli_donnees", config_de_reference());
        app.signaler_repli(crate::config::Repli::AppData);
        let n = app.notification.as_ref().unwrap();
        assert!(!n.persistante && n.texte.contains("pas accessible en écriture"));
        // Dans %TEMP%, les données peuvent disparaître : le message reste.
        app.notification = None;
        app.signaler_repli(crate::config::Repli::Temp);
        let n = app.notification.as_ref().unwrap();
        assert!(n.erreur && n.persistante, "{}", n.texte);
        assert!(n.texte.contains("disparaître"));
    }

    fn texte_notification(app: &App) -> &str {
        app.notification.as_ref().map_or("", |n| n.texte.as_str())
    }

    #[test]
    fn actions_de_navigation_et_de_reglage() {
        let mut app = app_de_test("actions", config_de_reference());
        let ctx = egui::Context::default();
        app.filtre_statut = Some(Statut::EnCours);
        app.vue = Vue::Statistiques;
        app.executer(Action::AllerSection(Section::Favoris), &ctx);
        assert_eq!(app.vue, Vue::Bibliotheque);
        assert_eq!(app.section, Section::Favoris);
        assert_eq!(app.filtre_statut, None);

        app.executer(Action::ChangerTri(Tri::TempsDeJeu), &ctx);
        app.executer(Action::ChangerAffichage(Affichage::Liste), &ctx);
        app.executer(Action::BasculerBarre, &ctx);
        let relue = Config::charger(&app.bib.dossiers.config);
        assert_eq!(relue.tri, Tri::TempsDeJeu);
        assert_eq!(relue.affichage, Affichage::Liste);
        assert!(relue.barre_repliee);

        app.executer(Action::VerifierIntrouvables, &ctx);
        assert_eq!(texte_notification(&app), "4 jeux introuvables.");
        app.executer(Action::Rescanner, &ctx);
        assert_eq!(
            texte_notification(&app),
            "Aucun dossier scanné pour l'instant."
        );
        app.executer(Action::RecupererImages, &ctx);
        assert!(texte_notification(&app).starts_with("Ajoutez d'abord votre clé SteamGridDB"));
    }

    #[test]
    fn actions_sur_un_jeu() {
        let mut app = app_de_test("actions_jeu", config_de_reference());
        let ctx = egui::Context::default();
        app.executer(Action::BasculerFavori(3), &ctx);
        app.executer(Action::Renommer(3, "Forêt Retrouvée".into()), &ctx);
        app.executer(Action::Selectionner(3), &ctx);
        assert_eq!(app.selection, Some(3));
        let relue = Config::charger(&app.bib.dossiers.config);
        let jeu = relue.jeux.iter().find(|j| j.id == 3).unwrap();
        assert!(jeu.favori);
        assert_eq!(jeu.nom, "Forêt Retrouvée");

        app.executer(Action::EditerNotes(1), &ctx);
        assert!(matches!(
            &app.dialogue,
            Some(Dialogue::Notes { id: 1, statut: Statut::EnCours, texte }) if texte == "Reprendre au chapitre 3"
        ));
        app.executer(Action::EditerArguments(1), &ctx);
        assert!(matches!(
            &app.dialogue,
            Some(Dialogue::Arguments { id: 1, texte }) if texte == "-fenetre"
        ));
        app.executer(Action::DemanderRetrait(2), &ctx);
        assert!(matches!(app.dialogue, Some(Dialogue::Retirer(2))));
    }

    #[test]
    fn tags_ajoutes_retires_et_supprimes_partout() {
        let mut app = app_de_test("tags", config_de_reference());
        app.ajouter_tag(3, "Coop");
        app.retirer_tag(1, "Rétro");
        let tags = |app: &App| app.bib.config.tags();
        assert_eq!(tags(&app), vec![("Coop".to_string(), 3)]);
        app.supprimer_tag_partout("coop");
        assert!(tags(&app).is_empty());
        assert!(Config::charger(&app.bib.dossiers.config).tags().is_empty());
    }

    fn candidat(exe: &str, nom: &str) -> Candidat {
        Candidat {
            exe: PathBuf::from(exe),
            nom: nom.into(),
            cible_suppression: PathBuf::from(exe).parent().unwrap().to_path_buf(),
            coche: true,
            groupe: nom.into(),
            doublon: false,
        }
    }

    #[test]
    fn les_jeux_introuvables_sont_proposes_un_par_un() {
        let mut app = app_de_test("introuvables_file", config_de_reference());
        assert_eq!(app.bib.manquants.len(), 4);
        app.proposer_introuvables();

        // Rien ne s'ouvre par-dessus une autre fenêtre.
        app.aide_ouverte = true;
        app.proposer_introuvable_suivant();
        assert!(app.dialogue.is_none());
        app.aide_ouverte = false;

        app.proposer_introuvable_suivant();
        assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));
        // Le dialogue ouvert n'est pas remplacé.
        app.proposer_introuvable_suivant();
        assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(1))));

        app.retirer(1);
        app.dialogue = None;
        app.proposer_introuvable_suivant();
        assert!(matches!(app.dialogue, Some(Dialogue::Introuvable(2))));

        app.reporter_introuvables();
        app.proposer_introuvable_suivant();
        assert!(app.dialogue.is_none(), "« Plus tard » vide la file");
    }

    #[test]
    fn un_import_sans_cle_ne_lance_pas_la_recuperation_d_images() {
        let mut app = app_de_test("import_sans_cle", config_de_reference());
        app.cle_sgdb.clear();
        let ctx = egui::Context::default();
        app.importer_revue(vec![candidat("C:/absent/neuf/neuf.exe", "Neuf")], &ctx);
        assert!(app.lot_visuels.is_none());
        assert_eq!(app.notification.as_ref().unwrap().texte, "1 jeu importé.");
    }

    #[test]
    fn seuls_les_jeux_importes_sont_completes() {
        let mut app = app_de_test("import_cible", config_de_reference());
        let ids = app.bib.importer_candidats(vec![
            candidat("C:/absent/a/a.exe", "A"),
            candidat("C:/absent/b/b.exe", "B"),
        ]);
        assert_eq!(ids, vec![5, 6]);
        let vises: Vec<u64> = app
            .jeux_incomplets(Some(&ids))
            .iter()
            .map(|j| j.0)
            .collect();
        assert_eq!(vises, vec![5, 6]);
        assert_eq!(app.jeux_incomplets(None).len(), 6);
    }

    #[test]
    fn import_par_fusion_n_ajoute_que_les_jeux_absents() {
        let mut app = app_de_test("fusion", config_de_reference());
        let mut autre = Config::default();
        for exe in ["C:/ABSENT/cite.exe", "C:/ailleurs/nouveau.exe"] {
            let id = autre.nouvel_id();
            autre
                .jeux
                .push(Jeu::nouveau(id, "Importé".into(), PathBuf::from(exe), None));
        }
        app.importer_par_fusion(autre);
        assert_eq!(app.bib.config.jeux.len(), 5);
        assert_eq!(texte_notification(&app), "1 jeu importé.");
        assert!(app.bib.manquants.contains(&5));
        assert_eq!(Config::charger(&app.bib.dossiers.config).jeux.len(), 5);
    }

    #[test]
    fn fenetre_minuscule_detectee() {
        assert!(fenetre_trop_petite(egui::vec2(64.0, 64.0)));
        assert!(fenetre_trop_petite(egui::vec2(1200.0, 100.0)));
        assert!(!fenetre_trop_petite(egui::Vec2::from(
            theme::TAILLE_MIN_FENETRE
        )));
        assert!(!fenetre_trop_petite(egui::Vec2::from(
            theme::TAILLE_FENETRE
        )));
    }

    #[test]
    fn apercu_des_notes_sur_une_ligne() {
        assert_eq!(apercu_notes("  a\n\n b  c "), "a b c");
        assert_eq!(apercu_notes(""), "");
    }

    #[test]
    fn apercu_des_notes_coupe_les_longs_textes() {
        let long = "é".repeat(APERCU_NOTES_MAX + 10);
        let apercu = apercu_notes(&long);
        assert_eq!(apercu.chars().count(), APERCU_NOTES_MAX + 1);
        assert!(apercu.ends_with('…'));
        assert_eq!(
            apercu_notes(&"é".repeat(APERCU_NOTES_MAX)).chars().count(),
            APERCU_NOTES_MAX
        );
    }
}
