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
mod dialogues_fiche;
mod donnees;
mod entrees;
mod historique;
mod lancement;
mod liste;
mod mises_a_jour;
mod notifications;
mod palette;
mod parametres;
mod raccourci_jeu;
mod retraits;
mod revue;
mod saut;
mod selection;
mod statistiques;
mod tuile;
mod tv;
mod vignettes;
mod visuels;
mod xmb;

use crate::bibliotheque::{
    self, Bibliotheque, ChampInfo, ErreurLancement, Filtre, Intelligente, Section,
};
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
use composants::{carte, ligne_tronquee, nouvelle_collection, puce, titre_section};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, RichText, Sense, Stroke, Vec2,
};
use notifications::Notification;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use tuile::{
    apercu_notes, couleur_statut, entrees_modifier, interactions_jeu, marquer_statut, resume_jeu,
    voile,
};

/// Intervalle entre deux enregistrements du temps d'une partie en cours.
const POINT_DE_CONTROLE: Duration = Duration::from_secs(5 * 60);
/// Délai entre le lancement d'un jeu et la réduction du launcher, le temps
/// de lire la notification.
/// Temps laissé à la réparation des dossiers pour finir quand on ferme.
const ATTENTE_REPARATION: Duration = Duration::from_secs(3);
const DELAI_REDUCTION: Duration = Duration::from_millis(1200);
/// Depuis combien de temps un jeu n'est plus vu pour que la manette puisse
/// rappeler le launcher (Guide, ou Select et Start).
const ATTENTE_RAPPEL: Duration = Duration::from_secs(10);
/// Proportions d'une jaquette : 600x900.
const RATIO_JAQUETTE: f32 = 1.5;
/// Longueur de l'aperçu des notes dans les infobulles.
const APERCU_NOTES_MAX: usize = 90;
/// Ce qu'on peut taper comme temps de jeu, pour les aides et les messages.
const EXEMPLES_DUREE: &str = "«\u{a0}12 h 30\u{a0}» ou «\u{a0}45 min\u{a0}»";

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
    /// Ouvre la fiche d'un jeu dans la bibliothèque (clic dans les statistiques).
    AllerAuJeu(u64),
    AllerSection(Section),
    Ouvrir(Vue),
    Ajouter,
    /// Ajouter des fichiers qu'un programme (émulateur, lanceur) ouvre.
    AjouterAvecProgramme,
    Scanner,
    Rescanner,
    /// Ne plus parcourir ce dossier avec « Rescanner ».
    OublierDossier(PathBuf),
    /// Montre les exécutables que le dernier scan a écartés.
    VoirIgnores,
    /// Ouvre la revue des jeux trouvés au démarrage dans les dossiers retenus.
    VoirNouveaux,
    BasculerPleinEcran,
    BasculerBarre,
    Palette,
    Aide,
    ChangerAffichage(Affichage),
    ChangerTri(Tri),
    ChangerTheme(crate::config::Theme),
    /// Langue de l'interface.
    ChangerLangue(crate::config::Langue),
    ChangerEchelle(crate::config::Echelle),
    /// Réglage du plein écran ou de l'apparence, partagé avec le menu XMB.
    Regler(Parametre),
    DemanderRestauration(usize),
    RenommerTagPartout(String),
    SupprimerTagPartout(String),
    Exporter,
    Importer,
    VerifierIntrouvables,
    /// Propose un jeu tiré au hasard parmi ceux qu'on voit.
    JeuAuHasard,
    RetirerIntrouvables,
    RecupererImages,
    /// Arrête la récupération des images qui tourne en tâche de fond.
    AnnulerRecuperation,
    VerifierMaj,
    /// Télécharge et installe la version annoncée.
    InstallerMaj,
    /// Ferme le launcher et démarre la version installée.
    RedemarrerMaj,
    OuvrirDonnees,
    OuvrirJournal,
    CopierRapport,
    RejouerMessage,
    OuvrirSauvegardes,
    OuvrirPageCle,
    /// Mène au champ de la clé SteamGridDB.
    SaisirCle,
    ViderCache,
    Quitter,
    Lancer(u64),
    /// Après la question « déjà lancé ».
    LancerQuandMeme(u64),
    BasculerFavori(u64),
    DebuterRenommage(u64),
    /// Choisir un autre exécutable pour un jeu.
    ChangerExe(u64),
    /// Choisir le programme dont la présence compte comme « le jeu tourne ».
    ChoisirSuivi(u64),
    /// Choisir le dossier dont les programmes comptent comme « le jeu tourne ».
    ChoisirSuiviDossier(u64),
    /// Revenir à la détection automatique de la partie.
    OublierSuivi(u64),
    /// Créer sur le Bureau le raccourci qui lance ce jeu.
    CreerRaccourci(u64),
    /// Choisir le dossier dans lequel le jeu démarre.
    ChoisirDossierTravail(u64),
    /// Revenir au dossier de l'exécutable.
    OublierDossierTravail(u64),
    /// Lancer le jeu avec les droits administrateur, ou ne plus le faire.
    BasculerAdministrateur(u64),
    Renommer(u64, String),
    ChangerIcone(u64),
    RetablirIcone(u64),
    OuvrirEmplacement(u64),
    EditerArguments(u64),
    /// Année, genre, éditeur et description d'un jeu, saisis à la main.
    EditerInfos(u64),
    EditerTemps(u64),
    EditerTags(u64),
    /// Menu du jeu au clavier : la palette, réduite aux actions du jeu.
    MenuJeu(u64),
    /// Toutes les parties d'un jeu.
    Historique(u64),
    /// Ctrl+clic : ajoute le jeu à la sélection, ou l'en retire.
    BasculerSelection(u64),
    /// Maj+clic : ajoute tous les jeux depuis le dernier cliqué.
    EtendreSelection(u64),
    ViderSelection,
    /// Donne ce statut à tous les jeux sélectionnés.
    StatutSelection(Statut),
    /// Collections de tous les jeux sélectionnés.
    CollectionsSelection,
    EditerNotes(u64),
    EditerVisuels(u64),
    DemanderRetrait(u64),
    /// Remet les derniers jeux retirés.
    AnnulerRetrait,
    DemanderSuppression(u64),
}

enum Dialogue {
    Retirer(u64),
    Supprimer {
        id: u64,
        cible: PathBuf,
        /// Dit pourquoi la corbeille ne gardera pas le dossier, s'il le faut.
        avertissement: Option<String>,
    },
    SuppressionRefusee {
        id: u64,
        raison: String,
    },
    Introuvable(u64),
    /// Le jeu tourne déjà : le lancer de nouveau en ouvrirait une seconde copie.
    DejaLance(u64),
    /// D'autres jeux introuvables ont leur exécutable au même endroit relatif
    /// que celui qui vient d'être localisé : proposer de les réparer aussi.
    VoisinsDeplaces {
        voisins: Vec<(u64, PathBuf)>,
    },
    /// Jeu tiré au hasard, proposé avant d'être lancé.
    Hasard(u64),
    Historique(u64),
    /// Noms relevés à l'ouverture, pour ne pas interroger le disque à chaque image.
    RetirerIntrouvables {
        noms: Vec<String>,
    },
    Arguments {
        id: u64,
        texte: String,
    },
    TempsDeJeu {
        id: u64,
        texte: String,
    },
    Tags {
        id: u64,
        saisie: String,
    },
    TagsSelection {
        saisie: String,
    },
    /// Un résultat de SteamGridDB est choisi pour un jeu qui a déjà des images.
    RemplacerImages {
        id_sgdb: u64,
        definies: Vec<Genre>,
        manquantes: Vec<Genre>,
    },
    Infos {
        id: u64,
        annee: String,
        genre: String,
        editeur: String,
        description: String,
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
        /// Dossier des images livrées avec le fichier.
        images: Option<PathBuf>,
    },
}

enum MsgScan {
    Progression {
        fait: usize,
        total: usize,
        nom: String,
    },
    Fini(scan::Bilan),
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
    /// Noms proposés par le scan, pour reconnaître ceux qui ont été corrigés.
    noms_proposes: Vec<String>,
    /// La fenêtre demande avant de perdre des noms corrigés.
    fermeture_demandee: bool,
}

impl Revue {
    fn nouvelle(candidats: Vec<Candidat>) -> Self {
        Self {
            noms_proposes: candidats.iter().map(|c| c.nom.clone()).collect(),
            candidats,
            fermeture_demandee: false,
        }
    }

    fn noms_corriges(&self) -> bool {
        let noms = self.candidats.iter().map(|c| &c.nom);
        noms.ne(&self.noms_proposes)
    }
}

struct Renommage {
    id: u64,
    texte: String,
    premiere_frame: bool,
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
    /// Jeux sélectionnés ensemble, dans l'ordre où on les a pris.
    selectionnes: Vec<u64>,
    /// Section, recherche et filtre du bureau quand la sélection a été vue :
    /// s'ils changent, les jeux choisis ne sont plus tous affichés.
    vue_du_groupe: Option<(Section, String, Option<Statut>)>,
    /// Un champ de texte avait le focus à la fin de l'image précédente.
    champ_actif: bool,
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
    /// Jeux à lancer demandés par une autre ouverture du launcher (raccourci).
    demandes: Option<Receiver<u64>>,
    /// Recherche de nouveaux jeux au démarrage : sans fenêtre, sans rien bloquer.
    scan_de_fond: Option<ScanEnCours>,
    /// Jeux trouvés au démarrage, en attendant que l'utilisateur les regarde.
    scan_nouveaux: Vec<Candidat>,
    revue: Option<Revue>,
    /// Fichiers écartés par le dernier scan, quand il n'a rien trouvé d'autre de neuf.
    scan_ignores: Vec<Candidat>,
    /// Dossier choisi pour un scan : « Rescanner » ne le retient qu'une fois
    /// qu'un import en est issu.
    dossier_a_retenir: Option<PathBuf>,
    notification: Option<Notification>,
    /// Une erreur a été notifiée pendant l'image en cours.
    erreur_du_tour: bool,
    /// Mises à la corbeille en cours : (jeu, message de fin ou d'échec).
    suppressions: Vec<Receiver<(u64, Result<String, String>)>>,
    /// Derniers jeux retirés, encore annulables : leurs images ne partent
    /// qu'au retrait suivant ou à la fermeture.
    retraits: Vec<bibliotheque::Retrait>,
    parties: Vec<PartieEnCours>,
    reduire_a: Option<Instant>,
    /// La taille de fenêtre mémorisée a été vérifiée au premier affichage.
    fenetre_verifiee: bool,
    /// Une modification attend la fin d'un glisser pour être enregistrée.
    sauvegarde_differee: bool,
    /// Écrit `config.json` hors du fil d'interface.
    ecrivain: crate::ecriture::Ecrivain,
    sauvegardes: Vec<InfoSauvegarde>,
    /// Lecture des sauvegardes en cours dans un fil : 10 configurations
    /// complètes à analyser prendraient près d'une seconde sur l'interface.
    sauvegardes_en_lecture: Option<Receiver<Vec<InfoSauvegarde>>>,
    /// Réparation des dossiers de collections en cours dans un fil (migration).
    reparation_en_cours: Option<Receiver<Vec<bibliotheque::Reparation>>>,
    /// Export ou import dont les images se copient dans un fil.
    transfert: Option<Receiver<donnees::FinTransfert>>,
    manette: Receiver<MsgManette>,
    manette_connectee: Option<(String, crate::manette::FamilleManette)>,
    commandes: Vec<Commande>,
    mode_tv: bool,
    tv: tv::EtatTv,
    xmb: xmb::EtatXmb,
    cle_sgdb: String,
    edition_visuels: Option<visuels::EditionVisuels>,
    lot_visuels: Option<visuels::LotVisuels>,
    /// Images choisies à la main, en cours de lecture dans un fil.
    imports_visuels: Vec<Receiver<visuels::ImportVisuel>>,
    maj: mises_a_jour::EtatMaj,
    /// Zoom d'egui avec lequel la taille d'écran de l'image courante a été
    /// mesurée : celui de l'image précédente, `None` à la première.
    zoom_mesure: Option<f32>,
}

impl App {
    /// `dossiers` vient de `main`, qui l'a déjà détecté : le test d'écriture
    /// dans `donnees\` n'est pas refait.
    pub fn nouveau(
        ctx: &egui::Context,
        dossiers: Dossiers,
        demande: Option<crate::ligne_de_commande::Demande>,
    ) -> Self {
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
        app.chercher_nouveautes(ctx);
        app.demandes = Some(crate::instance::surveiller_demandes(
            app.bib.dossiers.racine.clone(),
            ctx.clone(),
        ));
        if let Some(crate::ligne_de_commande::Demande::Lancer(id)) = demande {
            app.lancer_demande(id, ctx);
        }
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
        crate::langue::definir(config.langue);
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
            selectionnes: Vec::new(),
            vue_du_groupe: None,
            champ_actif: false,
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
            demandes: None,
            scan_de_fond: None,
            scan_nouveaux: Vec::new(),
            revue: None,
            scan_ignores: Vec::new(),
            dossier_a_retenir: None,
            notification: None,
            erreur_du_tour: false,
            suppressions: Vec::new(),
            retraits: Vec::new(),
            parties: Vec::new(),
            reduire_a: None,
            fenetre_verifiee: false,
            sauvegarde_differee: false,
            ecrivain: crate::ecriture::Ecrivain::nouveau(),
            sauvegardes: Vec::new(),
            sauvegardes_en_lecture: None,
            reparation_en_cours,
            transfert: None,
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
            imports_visuels: Vec::new(),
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

    /// Enregistre la bibliothèque et les paramètres. L'écriture se fait dans un
    /// fil : un échec arrive plus tard, par [`Self::suivre_ecriture`].
    fn sauver(&mut self) {
        self.sauvegarde_differee = false;
        match self.bib.autoriser_ecriture() {
            Ok(()) => self
                .ecrivain
                .proposer(self.bib.config.clone(), self.bib.dossiers.config.clone()),
            Err(e) => self.dire_echec_d_enregistrement(&e.to_string()),
        }
    }

    fn dire_echec_d_enregistrement(&mut self, raison: &str) {
        self.notifier_erreur(format!(
            "Impossible d'enregistrer la bibliothèque et les paramètres\u{a0}: {raison}"
        ));
    }

    /// Rapporte l'échec d'une écriture faite en arrière-plan.
    fn suivre_ecriture(&mut self) {
        if let Some(raison) = self.ecrivain.prendre_erreur() {
            self.dire_echec_d_enregistrement(&raison);
        }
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
            // Une question sur les images passe devant leur fenêtre.
            if self.dialogue.is_none() {
                self.fenetre_visuels(ctx);
            }
        }
    }

    /// Annule le scan ou la récupération d'images en cours.
    fn annuler_taches(&self) {
        if let Some(scan) = &self.scan {
            scan.annule.store(true, Ordering::Relaxed);
        }
        self.annuler_lot();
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
        self.suivre_transfert(ctx);
        self.suivre_manette(ctx);
        if self.sauvegarde_differee && !ctx.input(|i| i.pointer.any_down()) {
            self.sauver();
        }
    }

    /// Couleur d'effacement avant le dessin. Celle d'eframe est un voile
    /// sombre : présentée par Windows avant le dessin, elle faisait clignoter
    /// la fenêtre quand la souris la faisait redessiner.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = theme::p();

        self.verifier_taille_fenetre(&ctx);
        self.appliquer_echelle(&ctx);
        self.icones.recevoir(&ctx);
        self.suivre_scan();
        self.suivre_scan_de_fond();
        self.suivre_demandes(&ctx);
        self.suivre_suppressions();
        self.suivre_visuels(&ctx);
        self.suivre_imports_visuels();
        self.suivre_lot();
        // Une restauration de sauvegarde peut avoir changé la langue.
        crate::langue::definir(self.bib.config.langue);
        self.suivre_ecriture();
        self.suivre_maj();
        self.proposer_introuvable_suivant();
        self.corriger_section();
        let mut actions = Vec::new();
        self.raccourcis_clavier(&ctx, &mut actions);
        self.suivre_fenetres_grille();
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
                    Vue::Statistiques => self.statistiques(ui, &mut actions),
                });
        }

        self.fenetres(&ctx);
        self.fenetre_palette(&ctx, &mut actions);
        self.fenetre_aide(&ctx);
        self.retenir_champ_actif(&ctx);

        for a in actions {
            self.executer(a, &ctx);
        }
        self.afficher_notification(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Ce qui s'écrit encore doit être sur le disque avant les écritures directes.
        self.ecrivain.vider();
        self.fermer_dialogue(); // Des notes en cours de saisie sont gardées.
        self.enregistrer_parties_en_cours();
        self.oublier_retraits();
        self.attendre_transfert();
        self.terminer_reparation();
        if self.lot_visuels.is_some() {
            // Un lot en cours a déjà modifié des jeux : ne pas les perdre.
            self.annuler_lot();
            self.sauver();
        }
        self.ecrivain.vider();
    }
}

#[cfg(test)]
mod essais;

#[cfg(test)]
mod tests;
