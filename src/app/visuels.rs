//! Jaquettes et bannières : boîte de dialogue d'un jeu, récupération groupée
//! depuis SteamGridDB et réglage de la clé d'API.

use super::notifications::marge_basse_notification;
use super::vignettes::{self, Vignettes};
use super::*;
use crate::steamgriddb::{self, ResultatJeu, Telecharges};

/// Le lot s'arrête après ce nombre d'échecs d'affilée (clé refusée, réseau…).
const ERREURS_MAX: u32 = 3;
/// Nombre de jeux dont les images sont trouvées entre deux enregistrements.
const ENREGISTRER_TOUS_LES: usize = 10;

/// Images qu'un jeu peut avoir, dans l'ordre où elles sont présentées.
pub(super) const IMAGES_D_UN_JEU: [Genre; 2] = [Genre::Jaquette, Genre::Banniere];

/// « la jaquette », « la bannière », ou les deux.
pub(super) fn nommer_images(genres: &[Genre]) -> &'static str {
    match genres {
        [Genre::Banniere] => "la bannière",
        [_] => "la jaquette",
        _ => "la jaquette et la bannière",
    }
}

/// Ce que deviennent les images remplacées.
pub(super) fn sort_des_images(definies: &[Genre]) -> &'static str {
    if definies.len() > 1 {
        "Les images actuelles seront supprimées"
    } else {
        "L'image actuelle sera supprimée"
    }
}

enum MsgEdition {
    Resultats(Result<Vec<ResultatJeu>, String>),
    Images(Result<Telecharges, String>),
}

/// État de la boîte de dialogue d'un jeu.
pub(super) struct EditionVisuels {
    id: u64,
    recherche: String,
    resultats: Vec<ResultatJeu>,
    vignettes: Vignettes,
    tache: Option<Receiver<MsgEdition>>,
    erreur: Option<String>,
}

enum MsgLot {
    Progression {
        fait: usize,
        total: usize,
        nom: String,
    },
    Images {
        id: u64,
        images: Telecharges,
    },
    Fini {
        erreur: Option<String>,
    },
}

/// Récupération des images manquantes de toute la bibliothèque.
pub(super) struct LotVisuels {
    reception: Receiver<MsgLot>,
    annule: Arc<AtomicBool>,
    fait: usize,
    total: usize,
    nom: String,
    trouves: usize,
}

/// Un lot sans fil derrière lui, pour les tests des autres modules.
#[cfg(test)]
pub(super) fn lot_factice() -> LotVisuels {
    let (tx, reception) = channel();
    std::mem::forget(tx);
    LotVisuels {
        reception,
        annule: Arc::new(AtomicBool::new(false)),
        fait: 0,
        total: 1,
        nom: String::new(),
        trouves: 0,
    }
}

/// Une image choisie à la main : jeu, genre, nom du fichier enregistré ou erreur.
pub(super) type ImportVisuel = (u64, Genre, Result<String, String>);

/// Ce que l'utilisateur a demandé dans la boîte de dialogue.
enum Choix {
    Fichier(Genre),
    Retirer(Genre),
    Rechercher,
    Telecharger(u64),
    Fermer,
}

fn traiter_lot(
    cle: String,
    jeux: Vec<(u64, String, Vec<Genre>)>,
    dossier: PathBuf,
    annule: Arc<AtomicBool>,
    tx: std::sync::mpsc::Sender<MsgLot>,
    ctx: egui::Context,
) {
    let total = jeux.len();
    let mut echecs = 0;
    let mut erreur = None;
    for (i, (id, nom, genres)) in jeux.into_iter().enumerate() {
        if annule.load(Ordering::Relaxed) || echecs >= ERREURS_MAX {
            break;
        }
        let _ = tx.send(MsgLot::Progression {
            fait: i,
            total,
            nom: nom.clone(),
        });
        ctx.request_repaint();
        let resultat = steamgriddb::rechercher(&cle, &nom).and_then(|r| match r.first() {
            Some(j) => steamgriddb::telecharger_visuels(&cle, j.id, id, &genres, &dossier),
            None => Ok(Telecharges::default()),
        });
        match resultat {
            Ok(images) => {
                echecs = 0;
                erreur = None;
                let _ = tx.send(MsgLot::Images { id, images });
            }
            Err(e) => {
                echecs += 1;
                erreur = Some(e);
            }
        }
    }
    let _ = tx.send(MsgLot::Fini {
        erreur: erreur_d_arret(echecs, erreur),
    });
    ctx.request_repaint();
}

/// La récupération n'est « interrompue » que si elle s'est arrêtée sur des
/// échecs répétés. Une seule erreur, même sur le dernier jeu, n'en est pas une.
fn erreur_d_arret(echecs: u32, derniere: Option<String>) -> Option<String> {
    derniere.filter(|_| echecs >= ERREURS_MAX)
}

impl EditionVisuels {
    pub(super) fn occupe(&self) -> bool {
        self.tache.is_some()
    }

    pub(super) fn message(&self) -> Option<&str> {
        self.erreur.as_deref()
    }

    pub(super) fn resultats(&self) -> &[ResultatJeu] {
        &self.resultats
    }

    pub(super) fn vignette(&self, id_sgdb: u64) -> Option<&egui::TextureHandle> {
        self.vignettes.de(id_sgdb)
    }

    pub(super) fn definir_recherche(&mut self, texte: String) {
        self.recherche = texte;
    }
}

impl App {
    fn appliquer_images(&mut self, id: u64, images: Telecharges) -> usize {
        let mut n = 0;
        for (genre, nom) in [
            (Genre::Jaquette, images.jaquette),
            (Genre::Banniere, images.banniere),
        ] {
            if nom.is_some() {
                self.bib.changer_visuel(id, genre, nom);
                self.icones.invalider_genre(id, genre);
                n += 1;
            }
        }
        n
    }

    pub(super) fn ouvrir_visuels(&mut self, id: u64) {
        if let Some(nom) = self.bib.jeu(id).map(|j| j.nom.clone()) {
            self.edition_visuels = Some(EditionVisuels {
                id,
                recherche: nom,
                resultats: Vec::new(),
                vignettes: Vignettes::default(),
                tache: None,
                erreur: None,
            });
        }
    }

    pub(super) fn lancer_recherche(&mut self, ctx: &egui::Context) {
        let cle = self.cle_sgdb.clone();
        let Some(e) = &mut self.edition_visuels else {
            return;
        };
        let terme = e.recherche.trim().to_string();
        if terme.is_empty() || e.tache.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(MsgEdition::Resultats(steamgriddb::rechercher(&cle, &terme)));
            ctx.request_repaint();
        });
        e.erreur = None;
        e.tache = Some(rx);
    }

    /// Images que le jeu a déjà.
    fn images_definies(&self, id: u64) -> Vec<Genre> {
        let Some(j) = self.bib.jeu(id) else {
            return Vec::new();
        };
        [
            (Genre::Jaquette, j.jaquette.is_some()),
            (Genre::Banniere, j.banniere.is_some()),
        ]
        .into_iter()
        .filter_map(|(genre, definie)| definie.then_some(genre))
        .collect()
    }

    /// Télécharge les images d'un résultat, après accord si le jeu en a déjà :
    /// l'ancienne est supprimée, et elle a pu être choisie à la main.
    pub(super) fn demander_telechargement(&mut self, id_sgdb: u64, ctx: &egui::Context) {
        let Some(id) = self.edition_visuels.as_ref().map(|e| e.id) else {
            return;
        };
        let definies = self.images_definies(id);
        let manquantes: Vec<Genre> = IMAGES_D_UN_JEU
            .into_iter()
            .filter(|g| !definies.contains(g))
            .collect();
        if definies.is_empty() {
            self.lancer_telechargement(id_sgdb, manquantes, ctx);
        } else {
            self.dialogue = Some(Dialogue::RemplacerImages {
                id_sgdb,
                definies,
                manquantes,
            });
        }
    }

    pub(super) fn lancer_telechargement(
        &mut self,
        id_sgdb: u64,
        genres: Vec<Genre>,
        ctx: &egui::Context,
    ) {
        let cle = self.cle_sgdb.clone();
        let dossier = self.bib.dossiers.jaquettes.clone();
        let Some(e) = &mut self.edition_visuels else {
            return;
        };
        if e.tache.is_some() {
            return;
        }
        let id = e.id;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = steamgriddb::telecharger_visuels(&cle, id_sgdb, id, &genres, &dossier);
            let _ = tx.send(MsgEdition::Images(r));
            ctx.request_repaint();
        });
        e.erreur = None;
        e.tache = Some(rx);
    }

    pub(super) fn suivre_visuels(&mut self, ctx: &egui::Context) {
        let Some(e) = &mut self.edition_visuels else {
            return;
        };
        e.vignettes.suivre(ctx);
        let Some(rx) = &e.tache else { return };
        let message = match rx.try_recv() {
            Ok(m) => m,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                e.tache = None;
                e.erreur = Some("La recherche s'est interrompue.".into());
                return;
            }
        };
        e.tache = None;
        match message {
            MsgEdition::Resultats(Ok(r)) => {
                if r.is_empty() {
                    e.erreur = Some("Aucun jeu trouvé sur SteamGridDB.".into());
                }
                e.vignettes = Vignettes::charger(self.cle_sgdb.clone(), &r, ctx);
                e.resultats = r;
            }
            MsgEdition::Resultats(Err(m)) | MsgEdition::Images(Err(m)) => e.erreur = Some(m),
            MsgEdition::Images(Ok(images)) => {
                let id = e.id;
                if self.appliquer_images(id, images) == 0 {
                    if let Some(e) = &mut self.edition_visuels {
                        e.erreur = Some("Ce jeu n'a pas d'image sur SteamGridDB.".into());
                    }
                } else {
                    self.sauver();
                    self.notifier("Images enregistrées.");
                }
            }
        }
    }

    fn choisir_fichier_visuel(&mut self, id: u64, genre: Genre) {
        let titre = match genre {
            Genre::Banniere => "Choisir une bannière",
            Genre::Jaquette | Genre::Icone => "Choisir une jaquette",
        };
        let Some(fichier) = rfd::FileDialog::new()
            .set_title(titre)
            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return;
        };
        self.importer_visuel(id, genre, &fichier);
    }

    /// Lit et vérifie l'image dans un fil : jusqu'à 30 Mo à décoder.
    pub(super) fn importer_visuel(&mut self, id: u64, genre: Genre, fichier: &std::path::Path) {
        let (fichier, dossier) = (fichier.to_path_buf(), self.bib.dossiers.jaquettes.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send((
                id,
                genre,
                steamgriddb::importer_image(&fichier, id, genre, &dossier),
            ));
        });
        self.imports_visuels.push(rx);
    }

    /// Applique les images importées dont la lecture est finie.
    pub(super) fn suivre_imports_visuels(&mut self) {
        let mut finis = Vec::new();
        self.imports_visuels.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                finis.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                finis.push((
                    0,
                    Genre::Jaquette,
                    Err("L'import de l'image s'est interrompu.".into()),
                ));
                false
            }
        });
        for (id, genre, resultat) in finis {
            match resultat {
                Ok(nom) => {
                    self.bib.changer_visuel(id, genre, Some(nom));
                    self.icones.invalider_genre(id, genre);
                    self.sauver();
                }
                Err(e) => self.notifier_erreur(e),
            }
        }
    }

    pub(super) fn lot_en_cours(&self) -> bool {
        self.lot_visuels.is_some()
    }

    pub(super) fn annuler_lot(&self) {
        if let Some(lot) = &self.lot_visuels {
            lot.annule.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn fenetre_visuels(&mut self, ctx: &egui::Context) {
        let Some(id) = self.edition_visuels.as_ref().map(|e| e.id) else {
            return;
        };
        let Some(jeu) = self.bib.jeu(id).cloned() else {
            self.edition_visuels = None;
            return;
        };
        let p = theme::p();
        let a_une_cle = !self.cle_sgdb.is_empty();
        let mut choix = None;
        let jaquette = jeu
            .jaquette
            .as_deref()
            .and_then(|f| self.icones.visuel(id, Genre::Jaquette, f));
        let banniere = jeu
            .banniere
            .as_deref()
            .and_then(|f| self.icones.visuel(id, Genre::Banniere, f));
        let Some(e) = &mut self.edition_visuels else {
            return;
        };

        let reponse = egui::Modal::new(egui::Id::unique("visuels")).show(ctx, |ui| {
            ui.set_width(520.0f32.min(ctx.content_rect().width() - 60.0));
            ui.heading("Jaquette et bannière");
            ui.label(RichText::new(format!("Pour «\u{a0}{}\u{a0}»", jeu.nom)).color(p.fg_muted));
            ui.add_space(8.0);

            ligne_visuel(ui, "Jaquette", jeu.jaquette.is_some(), jaquette, Genre::Jaquette, &mut choix);
            ui.add_space(6.0);
            ligne_visuel(ui, "Bannière", jeu.banniere.is_some(), banniere, Genre::Banniere, &mut choix);

            ui.separator();
            ui.label(RichText::new("Chercher sur SteamGridDB").strong());
            if !a_une_cle {
                ui.label(
                    RichText::new("Ajoutez votre clé SteamGridDB dans les paramètres pour activer la recherche.")
                        .color(p.fg_muted),
                );
            } else {
                recherche_steamgriddb(ui, e, &mut choix);
            }

            if let Some(m) = &e.erreur {
                ui.label(RichText::new(m.as_str()).color(p.danger));
            }
            ui.add_space(10.0);
            // Fermer pendant un téléchargement laisserait ses fichiers orphelins.
            if ui.add_enabled(e.tache.is_none(), egui::Button::new("Terminé")).clicked() {
                choix = Some(Choix::Fermer);
            }
        });

        if reponse.should_close() && e.tache.is_none() {
            choix = Some(Choix::Fermer);
        }
        match choix {
            Some(Choix::Fichier(genre)) => self.choisir_fichier_visuel(id, genre),
            Some(Choix::Retirer(genre)) => {
                self.bib.changer_visuel(id, genre, None);
                self.icones.invalider_genre(id, genre);
                self.sauver();
            }
            Some(Choix::Rechercher) => self.lancer_recherche(ctx),
            Some(Choix::Telecharger(id_sgdb)) => self.demander_telechargement(id_sgdb, ctx),
            Some(Choix::Fermer) => self.edition_visuels = None,
            None => {}
        }
    }

    pub(super) fn enregistrer_cle(&mut self) {
        match steamgriddb::ecrire_cle(&self.bib.dossiers, &self.cle_sgdb) {
            Ok(()) => self.cle_sgdb = self.cle_sgdb.trim().to_string(),
            Err(e) => self.notifier_erreur(format!("Impossible d'enregistrer la clé\u{a0}: {e}")),
        }
    }

    /// Jeux à compléter, avec les images qui leur manquent : tous, ou seulement
    /// ceux de `ids`.
    pub(super) fn jeux_incomplets(&self, ids: Option<&[u64]>) -> Vec<(u64, String, Vec<Genre>)> {
        self.bib
            .config
            .jeux
            .iter()
            .filter(|j| ids.is_none_or(|ids| ids.contains(&j.id)))
            .filter_map(|j| {
                let manquantes: Vec<Genre> = [
                    j.jaquette.is_none().then_some(Genre::Jaquette),
                    j.banniere.is_none().then_some(Genre::Banniere),
                ]
                .into_iter()
                .flatten()
                .collect();
                (!manquantes.is_empty()).then(|| (j.id, j.nom.clone(), manquantes))
            })
            .collect()
    }

    pub(super) fn lancer_lot(&mut self, ctx: &egui::Context) {
        if self.lot_visuels.is_some() {
            self.notifier("Une récupération d'images est déjà en cours.");
            return;
        }
        let jeux = self.jeux_incomplets(None);
        if jeux.is_empty() {
            self.notifier("Tous les jeux ont déjà leurs images.");
            return;
        }
        self.demarrer_lot(jeux, ctx);
    }

    /// Images des jeux qui viennent d'être importés, sans rien demander :
    /// seulement avec une clé SteamGridDB, et si aucun lot ne tourne déjà.
    /// Renvoie `true` si la récupération a démarré.
    pub(super) fn completer_images_de(&mut self, ids: &[u64], ctx: &egui::Context) -> bool {
        if ids.is_empty() || self.cle_sgdb.trim().is_empty() || self.lot_visuels.is_some() {
            return false;
        }
        let jeux = self.jeux_incomplets(Some(ids));
        if jeux.is_empty() {
            return false;
        }
        self.demarrer_lot(jeux, ctx);
        true
    }

    fn demarrer_lot(&mut self, jeux: Vec<(u64, String, Vec<Genre>)>, ctx: &egui::Context) {
        let (tx, reception) = channel();
        let annule = Arc::new(AtomicBool::new(false));
        let total = jeux.len();
        let (cle, dossier) = (self.cle_sgdb.clone(), self.bib.dossiers.jaquettes.clone());
        let (annule_thread, ctx) = (Arc::clone(&annule), ctx.clone());
        std::thread::spawn(move || traiter_lot(cle, jeux, dossier, annule_thread, tx, ctx));
        self.lot_visuels = Some(LotVisuels {
            reception,
            annule,
            fait: 0,
            total,
            nom: String::new(),
            trouves: 0,
        });
    }

    pub(super) fn suivre_lot(&mut self) {
        loop {
            let Some(lot) = &mut self.lot_visuels else {
                return;
            };
            let message = match lot.reception.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                // Thread interrompu : ne pas laisser la fenêtre bloquée.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => MsgLot::Fini {
                    erreur: Some("la récupération s'est interrompue.".into()),
                },
            };
            match message {
                MsgLot::Progression { fait, total, nom } => {
                    lot.fait = fait;
                    lot.total = total;
                    lot.nom = nom;
                }
                MsgLot::Images { id, images } => {
                    if self.appliquer_images(id, images) > 0
                        && let Some(lot) = &mut self.lot_visuels
                    {
                        lot.trouves += 1;
                        // Fermer l'application pendant un long lot ne doit pas
                        // laisser les images déjà téléchargées sans référence.
                        if lot.trouves % ENREGISTRER_TOUS_LES == 0 {
                            self.sauver();
                        }
                    }
                }
                MsgLot::Fini { erreur } => {
                    let trouves = lot.trouves;
                    self.lot_visuels = None;
                    self.sauver();
                    match erreur {
                        Some(e) => self.notifier_erreur(format!(
                            "Récupération interrompue après {}\u{a0}: {e}",
                            crate::texte::nb_jeux(trouves)
                        )),
                        None => self.notifier(format!(
                            "Images trouvées pour {}.",
                            crate::texte::nb_jeux(trouves)
                        )),
                    }
                    return;
                }
            }
        }
    }

    /// Petite carte discrète en bas à droite : la récupération tourne en tâche
    /// de fond, sans rien bloquer. Au menu plein écran, on l'annule par son
    /// entrée du menu ou de la palette.
    pub(super) fn fenetre_lot(&mut self, ctx: &egui::Context) {
        let Some(lot) = &self.lot_visuels else { return };
        let p = theme::p();
        let marge = marge_basse_notification(self.mode_tv, self.style_xmb(), self.tv.hauteur_bas);
        let annuler = egui::Area::new(egui::Id::unique("lot_visuels"))
            .anchor(Align2::RIGHT_BOTTOM, [-theme::MARGE_NOTIFICATION, -marge])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.bg_menu)
                    .stroke(Stroke::new(1.0, p.accent.linear_multiply(0.5)))
                    .corner_radius(CornerRadius::same(theme::RAYON_NOTIFICATION))
                    .inner_margin(egui::Margin::symmetric(
                        theme::MARGE_INTERIEURE_NOTIFICATION[0],
                        theme::MARGE_INTERIEURE_NOTIFICATION[1],
                    ))
                    .show(ui, |ui| carte_lot(ui, lot))
                    .inner
            })
            .inner;
        if annuler {
            lot.annule.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn carte_visuels(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = theme::p();
        ui.label(
            RichText::new(
                "SteamGridDB fournit des jaquettes et des bannières. Sa clé d'API est gratuite. \
                 Elle reste sur ce PC, hors des sauvegardes et des exports.",
            )
            .color(p.fg_muted),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Clé d'API");
            let champ = ui.add(
                egui::TextEdit::singleline(&mut self.cle_sgdb)
                    .password(true)
                    .desired_width(theme::LARGEUR_CHAMP_COURT),
            );
            if champ.lost_focus() {
                self.enregistrer_cle();
            }
            if ui.button("Obtenir une clé").clicked()
                && let Err(e) = platform::ouvrir_url(steamgriddb::PAGE_CLE_API)
            {
                self.notifier_erreur(e);
            }
        });
        let incomplets = self.jeux_incomplets(None).len();
        let bouton = egui::Button::new(format!("Récupérer les images manquantes ({incomplets})"));
        if ui
            .add_enabled(!self.cle_sgdb.trim().is_empty() && incomplets > 0, bouton)
            .on_hover_text("Prend le premier résultat de chaque jeu. Corrigez au cas par cas\u{a0}: clic droit ➔ Jaquette et bannière…")
            .clicked()
        {
            self.enregistrer_cle();
            self.lancer_lot(ctx);
        }
    }
}

/// Contenu de la carte : titre, progression, nom du jeu en cours et Annuler.
/// Renvoie `true` si l'utilisateur demande d'arrêter.
fn carte_lot(ui: &mut egui::Ui, lot: &LotVisuels) -> bool {
    let p = theme::p();
    ui.set_width(theme::LARGEUR_CARTE_LOT);
    ui.label(RichText::new("Récupération des images…").strong());
    let progression = lot.fait as f32 / lot.total.max(1) as f32;
    ui.add(
        egui::ProgressBar::new(progression)
            .text(format!("{} sur {}", lot.fait, lot.total))
            .fill(p.accent.linear_multiply(0.6)),
    );
    ui.label(RichText::new(&lot.nom).small().color(p.fg_muted));
    let annule = lot.annule.load(Ordering::Relaxed);
    ui.add_enabled(!annule, egui::Button::new("Annuler"))
        .clicked()
}

fn ligne_visuel(
    ui: &mut egui::Ui,
    titre: &str,
    definie: bool,
    texture: Option<egui::TextureHandle>,
    genre: Genre,
    choix: &mut Option<Choix>,
) {
    let p = theme::p();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(titre).strong());
            ui.horizontal(|ui| {
                if ui.button("Choisir une image…").clicked() {
                    *choix = Some(Choix::Fichier(genre));
                }
                if definie && ui.button("Retirer").clicked() {
                    *choix = Some(Choix::Retirer(genre));
                }
            });
        });
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| match texture {
                Some(t) => {
                    ui.add(egui::Image::new(&t).max_size(Vec2::new(200.0, 80.0)));
                }
                None => {
                    ui.label(RichText::new("Aucune image").italics().color(p.fg_muted));
                }
            },
        );
    });
}

fn recherche_steamgriddb(ui: &mut egui::Ui, e: &mut EditionVisuels, choix: &mut Option<Choix>) {
    let p = theme::p();
    let occupe = e.tache.is_some();
    ui.horizontal(|ui| {
        let champ = ui.add(egui::TextEdit::singleline(&mut e.recherche).desired_width(320.0));
        let entree = champ.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if ui
            .add_enabled(!occupe, egui::Button::new("Rechercher"))
            .clicked()
            || entree
        {
            *choix = Some(Choix::Rechercher);
        }
        if occupe {
            ui.spinner();
        }
    });
    if !e.resultats.is_empty() {
        ui.label(RichText::new("Choisissez le bon jeu\u{a0}:").color(p.fg_muted));
    }
    if let Some(id) = vignettes::cartes_resultats(ui, &e.resultats, &e.vignettes, !occupe) {
        *choix = Some(Choix::Telecharger(id));
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference};
    use super::*;

    fn lot_avec(messages: Vec<MsgLot>) -> LotVisuels {
        let (tx, reception) = channel();
        for m in messages {
            tx.send(m).unwrap();
        }
        // Émetteur gardé ouvert : un canal fermé vaudrait « lot terminé ».
        std::mem::forget(tx);
        LotVisuels {
            reception,
            annule: Arc::new(AtomicBool::new(false)),
            fait: 0,
            total: 20,
            nom: String::new(),
            trouves: 0,
        }
    }

    fn images(nom: &str) -> MsgLot {
        MsgLot::Images {
            id: 1,
            images: Telecharges {
                jaquette: Some(nom.into()),
                banniere: None,
            },
        }
    }

    #[test]
    fn une_seule_erreur_n_interrompt_pas_le_lot() {
        assert_eq!(erreur_d_arret(1, Some("réseau".into())), None);
        assert_eq!(erreur_d_arret(0, None), None);
        assert_eq!(
            erreur_d_arret(ERREURS_MAX, Some("réseau".into())),
            Some("réseau".into())
        );
    }

    #[test]
    fn importer_une_image_ne_decode_pas_sur_le_fil_d_interface() {
        let mut app = app_de_test("import_image", config_de_reference());
        let fichier = app.bib.dossiers.jaquettes.join("source.png");
        let mut octets = Vec::new();
        image::RgbaImage::new(2, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut octets),
                image::ImageFormat::Png,
            )
            .unwrap();
        std::fs::write(&fichier, octets).unwrap();

        app.importer_visuel(1, Genre::Jaquette, &fichier);
        assert_eq!(app.imports_visuels.len(), 1, "le décodage part dans un fil");
        // Le résultat arrive plus tard et s'applique au jeu.
        for _ in 0..200 {
            app.suivre_imports_visuels();
            if app.imports_visuels.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(app.imports_visuels.is_empty());
        assert!(app.bib.jeu(1).unwrap().jaquette.is_some());
    }

    #[test]
    fn une_image_illisible_est_signalee_sans_bloquer() {
        let mut app = app_de_test("import_image_mauvaise", config_de_reference());
        let fichier = app.bib.dossiers.jaquettes.join("faux.png");
        std::fs::write(&fichier, b"pas une image").unwrap();
        app.importer_visuel(1, Genre::Jaquette, &fichier);
        for _ in 0..200 {
            app.suivre_imports_visuels();
            if app.imports_visuels.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let message = app.notification.as_ref().expect("message").texte.clone();
        assert!(message.contains("Format d'image non supporté"), "{message}");
    }

    #[test]
    fn la_recuperation_des_images_ne_bloque_pas_l_interface_et_s_annule() {
        let mut app = app_de_test("lot_discret", config_de_reference());
        app.lot_visuels = Some(lot_avec(Vec::new()));
        assert!(app.interface_libre(), "le lot tourne en tâche de fond");

        let ctx = egui::Context::default();
        app.executer(Action::AnnulerRecuperation, &ctx);
        let lot = app.lot_visuels.as_ref().unwrap();
        assert!(lot.annule.load(Ordering::Relaxed));
    }

    #[test]
    fn le_lot_enregistre_tous_les_dix_jeux() {
        let mut app = app_de_test("lot_enregistre", config_de_reference());
        let messages = (0..ENREGISTRER_TOUS_LES)
            .map(|i| images(&format!("1_jaq_{i}.png")))
            .collect();
        app.lot_visuels = Some(lot_avec(messages));
        app.suivre_lot();
        let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
        assert!(
            ecrit.contains("1_jaq_9.png"),
            "le lot n'a pas été enregistré"
        );
    }

    #[test]
    fn fermer_l_application_pendant_un_lot_enregistre() {
        let mut app = app_de_test("lot_sortie", config_de_reference());
        app.lot_visuels = Some(lot_avec(vec![images("1_jaq_a.png")]));
        app.suivre_lot();
        assert!(
            !std::fs::read_to_string(&app.bib.dossiers.config)
                .unwrap_or_default()
                .contains("1_jaq_a.png")
        );
        eframe::App::on_exit(&mut app, None);
        let ecrit = std::fs::read_to_string(&app.bib.dossiers.config).unwrap_or_default();
        assert!(ecrit.contains("1_jaq_a.png"));
    }

    /// La question posée quand on choisit un résultat de recherche.
    fn question(app: &App) -> Option<(Vec<Genre>, Vec<Genre>)> {
        match &app.dialogue {
            Some(Dialogue::RemplacerImages {
                definies,
                manquantes,
                ..
            }) => Some((definies.clone(), manquantes.clone())),
            _ => None,
        }
    }

    #[test]
    fn telecharger_demande_avant_de_remplacer_une_image() {
        let ctx = egui::Context::default();
        let mut app = app_de_test("images_remplacer", config_de_reference());
        let jeu = app.bib.config.jeu_mut(1).unwrap();
        (jeu.jaquette, jeu.banniere) = (Some("a.png".into()), None);
        app.ouvrir_visuels(1);
        app.demander_telechargement(42, &ctx);
        assert_eq!(
            question(&app),
            Some((vec![Genre::Jaquette], vec![Genre::Banniere]))
        );
        let edition = app.edition_visuels.as_ref().expect("fenêtre gardée");
        assert!(!edition.occupe(), "rien n'est téléchargé avant la réponse");
    }

    #[test]
    fn telecharger_sans_image_existante_ne_demande_rien() {
        let mut app = app_de_test("images_vides", config_de_reference());
        let jeu = app.bib.config.jeu_mut(1).unwrap();
        (jeu.jaquette, jeu.banniere) = (None, None);
        app.ouvrir_visuels(1);
        assert_eq!(app.images_definies(1), []);
    }
}
