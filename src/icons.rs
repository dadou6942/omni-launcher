//! Chargement des icônes en arrière-plan avec cache disque.
//!
//! - L'icône d'un exe est extraite une seule fois puis mise en cache en PNG
//!   (clé = chemin + date de modification + taille du fichier).
//! - Le décodage se fait dans des threads de travail : l'interface ne gèle
//!   jamais, les tuiles affichent une lettre en attendant.

use crate::config::{Dossiers, cle_chemin};
use crate::journal;
use crate::platform;
use eframe::egui;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TAILLE_ICONE: u32 = 256;
/// Tailles maximales en mémoire : la moitié de 600x900 et de 1920x620.
const JAQUETTE_MAX: (u32, u32) = (300, 450);
const BANNIERE_MAX: (u32, u32) = (960, 310);
/// Pour la jaquette mise en avant du plein écran.
const GRANDE_JAQUETTE_MAX: (u32, u32) = (600, 900);
/// Grandes jaquettes gardées en mémoire vidéo.
const GRANDES_JAQUETTES_MAX: usize = 12;
/// Mémoire vidéo réservée aux icônes, jaquettes et bannières de taille normale.
/// Au-delà, les moins récemment affichées repartent : elles reviennent depuis
/// le cache disque en quelques millisecondes quand on les revoit.
const TEXTURES_MAX_OCTETS: usize = 160 * 1024 * 1024;
/// Une texture vue depuis moins d'images que cela n'est jamais retirée.
const IMAGES_PROTEGEES: u64 = 3;
/// Une entrée du cache non renouvelée depuis ce temps est supprimée : chaque
/// modification d'un exe en crée une nouvelle, les anciennes ne servent plus.
/// Une icône encore utile est simplement extraite de nouveau.
const AGE_MAX_CACHE: Duration = Duration::from_secs(90 * 24 * 3600);
/// Délai avant de retenter une image qui n'a pas pu être chargée : un exe sur
/// un lecteur réseau absent au démarrage devient lisible quand il revient.
const DELAI_NOUVEL_ESSAI: Duration = Duration::from_secs(5 * 60);

/// Les différentes images d'un jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genre {
    Icone,
    Jaquette,
    Banniere,
}

const GENRES: [Genre; 3] = [Genre::Icone, Genre::Jaquette, Genre::Banniere];
/// Plus grand côté accepté pour une image à décoder : une image qui annonce
/// 60 000 pixels de large ne doit pas réserver des gigaoctets.
const COTE_IMAGE_MAX: u32 = 16_384;
/// Mémoire maximale qu'un décodage peut réserver.
const MEMOIRE_IMAGE_MAX: u64 = 512 * 1024 * 1024;

/// Bornes imposées à tout décodage d'image, qu'elle vienne du disque ou du réseau.
pub fn limites_image() -> image::Limits {
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(COTE_IMAGE_MAX);
    limites.max_image_height = Some(COTE_IMAGE_MAX);
    limites.max_alloc = Some(MEMOIRE_IMAGE_MAX);
    limites
}

/// Exécute un décodage en retenant une panique : une image corrompue qui fait
/// paniquer le décodeur n'arrête ni le fil de chargement ni le launcher. L'image
/// fautive est notée dans le journal et devient simplement « illisible ».
fn sans_panique<T>(chemin: &Path, travail: impl FnOnce() -> Option<T>) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(travail)) {
        Ok(resultat) => resultat,
        Err(_) => {
            journal::erreur(
                "Décodage d'une image",
                format!("le décodeur a paniqué sur {}", chemin.display()),
            );
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Taille {
    Normale,
    Grande,
}

type Cle = (u64, Genre, Taille);

#[derive(Clone)]
enum Source {
    Perso(PathBuf),
    Exe(PathBuf),
    Visuel(PathBuf, (u32, u32)),
}

struct Demande {
    cle: Cle,
    generation: u32,
    source: Source,
}

struct Reponse {
    cle: Cle,
    generation: u32,
    image: Option<egui::ColorImage>,
}

enum Etat {
    EnCours,
    Pret(egui::TextureHandle),
    /// Chargement raté à cet instant : on réessaie après un délai.
    Echec(Instant),
}

pub struct ChargeurIcones {
    envoi: Sender<Demande>,
    reception: Receiver<Reponse>,
    etats: HashMap<Cle, Etat>,
    generations: HashMap<Cle, u32>,
    /// Grandes jaquettes chargées, de la plus ancienne à la plus récente.
    grandes: VecDeque<u64>,
    /// Numéro de l'image en cours : `recevoir` est appelé une fois par image.
    image_courante: u64,
    /// Dernière image où chaque texture normale a été demandée.
    derniere_vue: HashMap<Cle, u64>,
    /// Budget de mémoire des textures normales.
    budget_octets: usize,
    /// Délai avant de retenter une image en échec.
    delai_nouvel_essai: Duration,
    dossier_icones: PathBuf,
    dossier_jaquettes: PathBuf,
}

impl ChargeurIcones {
    pub fn nouveau(ctx: &egui::Context, dossiers: &Dossiers) -> Self {
        let (envoi, rx_demandes) = channel::<Demande>();
        let (tx_reponses, reception) = channel::<Reponse>();
        let rx_demandes = Arc::new(Mutex::new(rx_demandes));

        let nb_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(1, 4);

        let cache_a_purger = dossiers.cache.clone();
        let _ = journal::noter(
            "Démarrage de la purge du cache d'icônes",
            std::thread::Builder::new()
                .name("purge-cache".into())
                .spawn(move || purger_cache(&cache_a_purger, AGE_MAX_CACHE)),
        );

        for i in 0..nb_threads {
            let rx = Arc::clone(&rx_demandes);
            let tx = tx_reponses.clone();
            let ctx = ctx.clone();
            let cache = dossiers.cache.clone();
            let lancement = std::thread::Builder::new()
                .name(format!("icones-{i}"))
                .spawn(move || {
                    loop {
                        // Le verrou n'est tenu que le temps de recevoir.
                        let demande = match rx.lock() {
                            Ok(r) => r.recv(),
                            Err(_) => return,
                        };
                        let Ok(d) = demande else { return };
                        let image = match &d.source {
                            Source::Perso(p) => sans_panique(p, || charger_image_fichier(p)),
                            Source::Exe(p) => sans_panique(p, || charger_icone_exe(p, &cache)),
                            Source::Visuel(p, max) => {
                                sans_panique(p, || charger_visuel(p, *max, &cache))
                            }
                        };
                        if tx
                            .send(Reponse {
                                cle: d.cle,
                                generation: d.generation,
                                image,
                            })
                            .is_err()
                        {
                            return;
                        }
                        ctx.request_repaint();
                    }
                });
            // Sans fil, les images restent « en cours » : le journal dit pourquoi.
            let _ = journal::noter("Démarrage d'un fil de chargement d'images", lancement);
        }

        Self {
            envoi,
            reception,
            etats: HashMap::new(),
            generations: HashMap::new(),
            grandes: VecDeque::new(),
            image_courante: 0,
            derniere_vue: HashMap::new(),
            budget_octets: TEXTURES_MAX_OCTETS,
            delai_nouvel_essai: DELAI_NOUVEL_ESSAI,
            dossier_icones: dossiers.icones.clone(),
            dossier_jaquettes: dossiers.jaquettes.clone(),
        }
    }

    /// Récupère les icônes décodées et les envoie au GPU. À appeler à chaque frame.
    pub fn recevoir(&mut self, ctx: &egui::Context) {
        self.image_courante += 1;
        let mut nouvelle = false;
        while let Ok(r) = self.reception.try_recv() {
            if self.generations.get(&r.cle).copied().unwrap_or(0) != r.generation {
                continue; // Réponse obsolète (image changée entre-temps).
            }
            let etat = match r.image {
                Some(img) => Etat::Pret(ctx.load_texture(
                    format!("image-{:?}-{}", r.cle, r.generation),
                    img,
                    egui::TextureOptions::LINEAR,
                )),
                None => Etat::Echec(Instant::now()),
            };
            nouvelle |= matches!(etat, Etat::Pret(_));
            self.etats.insert(r.cle, etat);
            self.derniere_vue.insert(r.cle, self.image_courante);
            if r.cle.2 == Taille::Grande {
                self.retenir_grande(r.cle.0);
            }
        }
        if nouvelle {
            self.evincer_les_plus_anciennes();
        }
    }

    /// Mémoire des textures de taille normale : largeur x hauteur x 4 octets.
    fn octets_normales(&self) -> usize {
        self.etats
            .iter()
            .filter(|(cle, _)| cle.2 == Taille::Normale)
            .filter_map(|(_, etat)| match etat {
                Etat::Pret(t) => Some(t.byte_size()),
                _ => None,
            })
            .sum()
    }

    /// Libère les textures normales les moins récemment demandées tant que le
    /// budget est dépassé. Celles vues à l'instant ne sont jamais touchées : si
    /// l'écran en montre plus que le budget, il vaut mieux le dépasser que
    /// recharger les mêmes images à chaque image.
    fn evincer_les_plus_anciennes(&mut self) {
        let mut total = self.octets_normales();
        if total <= self.budget_octets {
            return;
        }
        let limite = self.image_courante.saturating_sub(IMAGES_PROTEGEES);
        let mut candidates: Vec<(u64, Cle, usize)> = self
            .etats
            .iter()
            .filter(|(cle, _)| cle.2 == Taille::Normale)
            .filter_map(|(cle, etat)| match etat {
                Etat::Pret(t) => Some((
                    self.derniere_vue.get(cle).copied().unwrap_or(0),
                    *cle,
                    t.byte_size(),
                )),
                _ => None,
            })
            .filter(|(vue, _, _)| *vue <= limite)
            .collect();
        candidates.sort_unstable_by_key(|(vue, _, _)| *vue);
        for (_, cle, octets) in candidates {
            if total <= self.budget_octets {
                break;
            }
            self.etats.remove(&cle);
            self.derniere_vue.remove(&cle);
            total = total.saturating_sub(octets);
        }
    }

    /// Nombre de textures normales actuellement en mémoire.
    #[cfg(test)]
    fn textures_normales(&self) -> usize {
        self.etats
            .iter()
            .filter(|(cle, etat)| cle.2 == Taille::Normale && matches!(etat, Etat::Pret(_)))
            .count()
    }

    /// Renvoie la texture si elle est prête, sinon lance son chargement.
    pub fn texture(
        &mut self,
        id: u64,
        exe: &Path,
        icone_perso: Option<&str>,
    ) -> Option<egui::TextureHandle> {
        self.obtenir(
            (id, Genre::Icone, Taille::Normale),
            |moi| match icone_perso {
                Some(nom) => Source::Perso(moi.dossier_icones.join(nom)),
                None => Source::Exe(exe.to_path_buf()),
            },
        )
    }

    /// Texture d'une jaquette ou d'une bannière, comme [`Self::texture`].
    pub fn visuel(&mut self, id: u64, genre: Genre, fichier: &str) -> Option<egui::TextureHandle> {
        let max = match genre {
            Genre::Banniere => BANNIERE_MAX,
            Genre::Jaquette | Genre::Icone => JAQUETTE_MAX,
        };
        self.obtenir((id, genre, Taille::Normale), |moi| {
            Source::Visuel(moi.dossier_jaquettes.join(fichier), max)
        })
    }

    /// Jaquette en haute définition. Seules les dernières restent en mémoire :
    /// une bibliothèque entière à cette taille pèserait plus d'un gigaoctet.
    pub fn grande_jaquette(&mut self, id: u64, fichier: &str) -> Option<egui::TextureHandle> {
        self.obtenir((id, Genre::Jaquette, Taille::Grande), |moi| {
            Source::Visuel(moi.dossier_jaquettes.join(fichier), GRANDE_JAQUETTE_MAX)
        })
    }

    fn retenir_grande(&mut self, id: u64) {
        self.grandes.retain(|&g| g != id);
        self.grandes.push_back(id);
        while self.grandes.len() > GRANDES_JAQUETTES_MAX {
            if let Some(ancien) = self.grandes.pop_front() {
                self.etats
                    .remove(&(ancien, Genre::Jaquette, Taille::Grande));
            }
        }
    }

    /// `source` n'est appelée que si le chargement doit partir : une texture
    /// prête, appelée pour chaque tuile à chaque image, n'alloue aucun chemin.
    fn obtenir(
        &mut self,
        cle: Cle,
        source: impl FnOnce(&Self) -> Source,
    ) -> Option<egui::TextureHandle> {
        match self.etats.get(&cle) {
            Some(Etat::Pret(t)) => {
                self.derniere_vue.insert(cle, self.image_courante);
                return Some(t.clone());
            }
            Some(Etat::EnCours) => return None,
            Some(Etat::Echec(quand)) if quand.elapsed() < self.delai_nouvel_essai => return None,
            // Échec ancien : on retente en demandant de nouveau le chargement.
            Some(Etat::Echec(_)) => {}
            None => {}
        }
        let generation = self.generations.get(&cle).copied().unwrap_or(0);
        self.etats.insert(cle, Etat::EnCours);
        let source = source(self);
        let _ = journal::noter(
            "Envoi d'une demande de chargement d'image",
            self.envoi.send(Demande {
                cle,
                generation,
                source,
            }),
        );
        None
    }

    /// Force le rechargement d'une image (après modification).
    pub fn invalider_genre(&mut self, id: u64, genre: Genre) {
        for taille in [Taille::Normale, Taille::Grande] {
            let cle = (id, genre, taille);
            self.etats.remove(&cle);
            *self.generations.entry(cle).or_insert(0) += 1;
        }
    }

    /// Force le rechargement de toutes les images d'un jeu.
    pub fn invalider(&mut self, id: u64) {
        for genre in GENRES {
            self.invalider_genre(id, genre);
        }
    }

    pub fn tout_invalider(&mut self) {
        let cles: Vec<Cle> = self.etats.keys().copied().collect();
        for (id, genre, _) in cles {
            self.invalider_genre(id, genre);
        }
    }
}

/// Supprime les entrées du cache plus vieilles que `age_max`. Renvoie leur
/// nombre. Appelée dans un fil : lire un dossier ne se fait pas sur l'interface.
fn purger_cache(dossier: &Path, age_max: Duration) -> usize {
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return 0;
    };
    let mut supprimees = 0;
    for entree in entrees.flatten() {
        let ancienne = entree
            .metadata()
            .ok()
            .filter(|m| m.is_file())
            .and_then(|m| m.modified().ok())
            .and_then(|date| date.elapsed().ok())
            .is_some_and(|age| age > age_max);
        if ancienne
            && journal::noter(
                "Purge du cache d'icônes",
                std::fs::remove_file(entree.path()),
            )
            .is_ok()
        {
            supprimees += 1;
        }
    }
    supprimees
}

/// Coordonnées de texture qui remplissent une zone sans déformer l'image :
/// ce qui dépasse est coupé de part et d'autre.
pub fn uv_couvrir(image: egui::Vec2, zone: egui::Vec2) -> egui::Rect {
    let plein = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if image.x <= 0.0 || image.y <= 0.0 || zone.x <= 0.0 || zone.y <= 0.0 {
        return plein;
    }
    let (ratio_image, ratio_zone) = (image.x / image.y, zone.x / zone.y);
    let centre = egui::pos2(0.5, 0.5);
    if ratio_image > ratio_zone {
        egui::Rect::from_center_size(centre, egui::vec2(ratio_zone / ratio_image, 1.0))
    } else {
        egui::Rect::from_center_size(centre, egui::vec2(1.0, ratio_image / ratio_zone))
    }
}

/// Hachage FNV-1a 64 bits : stable d'une version de Rust à l'autre,
/// contrairement à `DefaultHasher`.
fn fnv1a(donnees: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in donnees {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn cle_cache(exe: &Path) -> Option<String> {
    cle_cache_variante(exe, "")
}

/// Clé de cache d'un fichier : change dès que le fichier est modifié ou
/// remplacé. `variante` distingue plusieurs images tirées du même fichier ;
/// vide, elle redonne les noms des icônes déjà en cache.
fn cle_cache_variante(fichier: &Path, variante: &str) -> Option<String> {
    let meta = std::fs::metadata(fichier).ok()?;
    let modif = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let texte = format!("{}|{}|{}{variante}", cle_chemin(fichier), modif, meta.len());
    Some(format!("{:016x}", fnv1a(texte.as_bytes())))
}

/// Jaquette ou bannière réduite à `max`. La version réduite est gardée dans
/// le cache : la relire évite de décoder puis de réduire l'original à chaque
/// lancement. Une image déjà assez petite est lue directement.
fn charger_visuel(
    chemin: &Path,
    max: (u32, u32),
    dossier_cache: &Path,
) -> Option<egui::ColorImage> {
    let variante = format!("|{}x{}", max.0, max.1);
    let fichier_cache =
        cle_cache_variante(chemin, &variante).map(|cle| dossier_cache.join(format!("{cle}.png")));
    if let Some(image) = fichier_cache.as_deref().and_then(lire_image) {
        return Some(vers_color_image(image.to_rgba8()));
    }

    let originale = lire_image(chemin)?;
    if !depasse(&originale, max) {
        return Some(vers_color_image(originale.to_rgba8()));
    }
    let reduite = reduire(originale, max).to_rgba8();
    if let Some(fichier) = &fichier_cache {
        let ecriture = reduite.save(fichier);
        let _ = journal::noter("Écriture d'une image réduite en cache", ecriture);
    }
    Some(vers_color_image(reduite))
}

fn charger_icone_exe(exe: &Path, dossier_cache: &Path) -> Option<egui::ColorImage> {
    let cle = cle_cache(exe)?;
    let fichier_cache = dossier_cache.join(format!("{cle}.png"));

    if let Some(img) = charger_image_fichier(&fichier_cache) {
        return Some(img);
    }

    let brute = platform::extraire_icone(exe, TAILLE_ICONE)?;
    let rgba = image::RgbaImage::from_raw(brute.largeur, brute.hauteur, brute.pixels)?;
    let rgba = rogner_transparence(rgba);
    let ecriture = rgba.save(&fichier_cache);
    let _ = journal::noter("Écriture d'une icône en cache", ecriture);
    Some(vers_color_image(rgba))
}

/// Décode un PNG / JPG / ICO / BMP / WebP. Pour un ICO, `image` choisit
/// automatiquement la plus grande résolution disponible.
fn charger_image_fichier(chemin: &Path) -> Option<egui::ColorImage> {
    decoder_image(chemin, (TAILLE_ICONE, TAILLE_ICONE))
}

fn decoder_image(chemin: &Path, max: (u32, u32)) -> Option<egui::ColorImage> {
    let image = lire_image(chemin)?;
    let image = if depasse(&image, max) {
        reduire(image, max)
    } else {
        image
    };
    Some(vers_color_image(image.to_rgba8()))
}

/// Décode une image reçue du réseau, réduite pour tenir dans `max`.
pub fn decoder_octets(octets: &[u8], max: (u32, u32)) -> Option<egui::ColorImage> {
    const SOURCE: &str = "une image téléchargée";
    sans_panique(Path::new(SOURCE), || {
        let mut lecteur = image::ImageReader::new(std::io::Cursor::new(octets))
            .with_guessed_format()
            .ok()?;
        lecteur.limits(limites_image());
        let lecture = lecteur.decode().map_err(|e| format!("{SOURCE} : {e}"));
        let image = journal::noter("Lecture d'une image", lecture).ok()?;
        Some(vers_color_image(reduire(image, max).to_rgba8()))
    })
}

fn lire_image(chemin: &Path) -> Option<image::DynamicImage> {
    let mut lecteur = image::ImageReader::open(chemin)
        .ok()?
        .with_guessed_format()
        .ok()?;
    lecteur.limits(limites_image());
    journal::noter(
        "Lecture d'une image",
        lecteur
            .decode()
            .map_err(|e| format!("{} : {e}", chemin.display())),
    )
    .ok()
}

fn depasse(image: &image::DynamicImage, (largeur, hauteur): (u32, u32)) -> bool {
    image.width() > largeur || image.height() > hauteur
}

/// Réduit en gardant les proportions, pour tenir dans `max`.
fn reduire(image: image::DynamicImage, (largeur, hauteur): (u32, u32)) -> image::DynamicImage {
    image.resize(largeur, hauteur, image::imageops::FilterType::Lanczos3)
}

/// Les icônes 256 px agrandies depuis une petite source ont souvent une
/// marge transparente : on la retire pour que l'icône remplisse la tuile.
fn rogner_transparence(img: image::RgbaImage) -> image::RgbaImage {
    let (l, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (l, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 8 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x1 < x0 || y1 < y0 {
        return img;
    }
    // On garde un carré centré pour ne pas déformer l'icône.
    let cote = (x1 - x0 + 1).max(y1 - y0 + 1);
    if cote >= l.min(h) {
        return img;
    }
    let cx = (x0 + x1).div_ceil(2);
    let cy = (y0 + y1).div_ceil(2);
    let x = cx.saturating_sub(cote / 2).min(l - cote);
    let y = cy.saturating_sub(cote / 2).min(h - cote);
    image::imageops::crop_imm(&img, x, y, cote, cote).to_image()
}

fn vers_color_image(img: image::RgbaImage) -> egui::ColorImage {
    let taille = [img.width() as usize, img.height() as usize];
    egui::ColorImage::from_rgba_unmultiplied(taille, img.as_raw())
}

/// Taille maximale d'une icône importée : au-delà, ce n'est pas une icône, et
/// la décoder bloquerait l'interface.
pub const ICONE_MAX_OCTETS: u64 = 30 * 1024 * 1024;

/// Copie une image choisie par l'utilisateur dans le dossier `icones/`
/// et renvoie le nom du fichier créé.
pub fn importer_icone(source: &Path, id: u64, dossiers: &Dossiers) -> Result<String, String> {
    importer_icone_avec_plafond(source, id, dossiers, ICONE_MAX_OCTETS)
}

fn importer_icone_avec_plafond(
    source: &Path,
    id: u64,
    dossiers: &Dossiers,
    plafond: u64,
) -> Result<String, String> {
    let ext = source
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let ext = if ext == "jpeg" {
        "jpg".to_string()
    } else {
        ext
    };
    if !matches!(ext.as_str(), "png" | "jpg" | "ico" | "bmp" | "webp") {
        return Err(format!(
            "Format .{ext} non supporté (PNG, JPG, ICO, BMP ou WebP)."
        ));
    }
    let taille = std::fs::metadata(source).map_err(|e| e.to_string())?.len();
    if taille > plafond {
        return Err(format!(
            "Cette image est trop volumineuse ({} Mo au plus).",
            plafond / (1024 * 1024)
        ));
    }
    // Vérifie que l'image est lisible avant de l'adopter.
    if charger_image_fichier(source).is_none() {
        return Err("Impossible de lire cette image.".into());
    }
    let nom = format!("{id}_{}.{ext}", crate::config::maintenant());
    std::fs::copy(source, dossiers.icones.join(&nom)).map_err(|e| e.to_string())?;
    Ok(nom)
}

#[cfg(test)]
mod tests;
