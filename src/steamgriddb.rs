//! Jaquettes et bannières : recherche et téléchargement sur SteamGridDB.
//!
//! La clé d'API est celle de l'utilisateur. Elle n'est envoyée qu'à l'API, pas
//! au CDN qui sert les images, et n'apparaît jamais dans les messages d'erreur.

use crate::config::{Dossiers, maintenant};
use crate::icons::Genre;
use crate::reseau;
use serde::Deserialize;
use std::fs;
use std::io::Cursor;
use std::path::Path;

const API: &str = "https://www.steamgriddb.com/api/v2";
pub const PAGE_CLE_API: &str = "https://www.steamgriddb.com/profile/preferences/api";
const TAILLE_IMAGE_MAX: u64 = 30 * 1024 * 1024;
const TAILLE_VIGNETTE_MAX: u64 = 5 * 1024 * 1024;
/// Combien de jeux proposer après une recherche.
const RESULTATS_MAX: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultatJeu {
    pub id: u64,
    pub nom: String,
    /// Année de sortie, quand SteamGridDB la connaît : elle départage les
    /// rééditions d'un même jeu.
    pub annee: Option<i32>,
}

impl ResultatJeu {
    /// « Portal (2007) ».
    pub fn libelle(&self) -> String {
        match self.annee {
            Some(annee) => format!("{} ({annee})", self.nom),
            None => self.nom.clone(),
        }
    }
}

/// Noms des fichiers créés dans le dossier `jaquettes/`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Telecharges {
    pub jaquette: Option<String>,
    pub banniere: Option<String>,
}

#[derive(Deserialize)]
struct Enveloppe<T> {
    #[serde(default = "Vec::new")]
    data: Vec<T>,
}

#[derive(Deserialize)]
struct JeuBrut {
    id: u64,
    name: String,
    /// En secondes depuis 1970. Lue sans exiger de type : une surprise ici ne
    /// doit pas faire échouer la recherche.
    #[serde(default)]
    release_date: serde_json::Value,
}

impl JeuBrut {
    fn annee(&self) -> Option<i32> {
        let sortie = chrono::DateTime::from_timestamp(self.release_date.as_i64()?, 0)?;
        Some(chrono::Datelike::year(&sortie))
    }
}

#[derive(Deserialize)]
struct ImageBrute {
    url: String,
    /// La même image en petit.
    thumb: Option<String>,
}

impl ImageBrute {
    /// Adresse à utiliser pour un aperçu : la petite image, ou à défaut la grande.
    fn apercu(self) -> String {
        self.thumb
            .filter(|petite| url_autorisee(petite))
            .unwrap_or(self.url)
    }
}

pub fn lire_cle(d: &Dossiers) -> String {
    fs::read_to_string(&d.cle_api)
        .map(|c| c.trim().to_string())
        .unwrap_or_default()
}

/// Enregistre la clé, ou retire le fichier si elle est vide.
pub fn ecrire_cle(d: &Dossiers, cle: &str) -> std::io::Result<()> {
    let cle = cle.trim();
    if cle.is_empty() {
        return match fs::remove_file(&d.cle_api) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    crate::config::ecrire_atomiquement(&d.cle_api, cle.as_bytes())
}

/// Encode un texte pour l'insérer comme segment de chemin d'une URL.
fn encoder_segment(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for octet in texte.bytes() {
        if octet.is_ascii_alphanumeric() || matches!(octet, b'-' | b'_' | b'.' | b'~') {
            sortie.push(octet as char);
        } else {
            sortie.push_str(&format!("%{octet:02X}"));
        }
    }
    sortie
}

fn appel_api(url: &str, cle: &str) -> Result<Option<String>, String> {
    let (statut, texte) = reseau::lire_texte(url, Some(cle))?;
    match statut {
        200 => Ok(Some(texte)),
        404 => Ok(None),
        401 | 403 => Err("Clé SteamGridDB refusée. Vérifiez-la dans les paramètres.".into()),
        429 => Err("SteamGridDB limite les requêtes, réessayez plus tard.".into()),
        code => Err(format!("SteamGridDB a répondu avec le code {code}.")),
    }
}

fn analyser_recherche(json: &str) -> Result<Vec<ResultatJeu>, String> {
    let reponse: Enveloppe<JeuBrut> = serde_json::from_str(json)
        .map_err(|e| format!("Réponse de SteamGridDB illisible : {e}"))?;
    Ok(reponse
        .data
        .into_iter()
        .take(RESULTATS_MAX)
        .map(|j| ResultatJeu {
            id: j.id,
            annee: j.annee(),
            nom: j.name,
        })
        .collect())
}

/// Première image servie par SteamGridDB (l'API les trie par score).
fn premiere_image(json: &str) -> Result<Option<ImageBrute>, String> {
    let reponse: Enveloppe<ImageBrute> = serde_json::from_str(json)
        .map_err(|e| format!("Réponse de SteamGridDB illisible : {e}"))?;
    Ok(reponse.data.into_iter().find(|i| url_autorisee(&i.url)))
}

/// Seules les images en HTTPS venant de SteamGridDB sont téléchargées.
fn url_autorisee(url: &str) -> bool {
    let Some(reste) = url.strip_prefix("https://") else {
        return false;
    };
    // « \ » est lu comme « / » par certains clients, et « @ » ouvre une zone
    // d'identifiants : « https://steamgriddb.com@pirate.test/ » vise pirate.test.
    if reste.contains(['\\', '@']) {
        return false;
    }
    let hote = reste.split(['/', '?', '#']).next().unwrap_or_default();
    hote == "steamgriddb.com" || hote.ends_with(".steamgriddb.com")
}

pub fn rechercher(cle: &str, nom: &str) -> Result<Vec<ResultatJeu>, String> {
    let url = format!("{API}/search/autocomplete/{}", encoder_segment(nom.trim()));
    match appel_api(&url, cle)? {
        Some(json) => analyser_recherche(&json),
        None => Ok(Vec::new()),
    }
}

fn url_images(genre: Genre, id_sgdb: u64) -> Option<String> {
    let filtres = "types=static&mimes=image/png,image/jpeg";
    match genre {
        Genre::Jaquette => Some(format!(
            "{API}/grids/game/{id_sgdb}?dimensions=600x900&{filtres}"
        )),
        Genre::Banniere => Some(format!("{API}/heroes/game/{id_sgdb}?{filtres}")),
        Genre::Icone => None,
    }
}

/// Aperçu de la jaquette qu'un jeu SteamGridDB recevrait, en octets.
pub fn vignette(cle: &str, id_sgdb: u64) -> Result<Option<Vec<u8>>, String> {
    let Some(api) = url_images(Genre::Jaquette, id_sgdb) else {
        return Ok(None);
    };
    let Some(json) = appel_api(&api, cle)? else {
        return Ok(None);
    };
    premiere_image(&json)?
        .map(|image| reseau::telecharger(&image.apercu(), TAILLE_VIGNETTE_MAX))
        .transpose()
}

fn telecharger_genre(
    cle: &str,
    id_sgdb: u64,
    genre: Genre,
    id_jeu: u64,
    dossier: &Path,
) -> Result<Option<String>, String> {
    let Some(api) = url_images(genre, id_sgdb) else {
        return Ok(None);
    };
    let Some(json) = appel_api(&api, cle)? else {
        return Ok(None);
    };
    let Some(image) = premiere_image(&json)? else {
        return Ok(None);
    };
    let octets = reseau::telecharger(&image.url, TAILLE_IMAGE_MAX)?;
    enregistrer_image(&octets, id_jeu, genre, dossier).map(Some)
}

/// Télécharge les images demandées d'un jeu SteamGridDB. Un genre sans image
/// disponible reste à `None`.
pub fn telecharger_visuels(
    cle: &str,
    id_sgdb: u64,
    id_jeu: u64,
    genres: &[Genre],
    dossier: &Path,
) -> Result<Telecharges, String> {
    let mut resultat = Telecharges::default();
    for &genre in genres {
        let nom = match telecharger_genre(cle, id_sgdb, genre, id_jeu, dossier) {
            Ok(nom) => nom,
            Err(e) => {
                // Pas de fichier orphelin si la seconde image échoue.
                if let Some(f) = resultat.jaquette.iter().chain(&resultat.banniere).next() {
                    crate::journal::supprimer_fichier(&dossier.join(f));
                }
                return Err(e);
            }
        };
        match genre {
            Genre::Jaquette => resultat.jaquette = nom,
            Genre::Banniere => resultat.banniere = nom,
            Genre::Icone => {}
        }
    }
    Ok(resultat)
}

/// Vérifie que les octets sont une vraie image et l'écrit dans `dossier`.
/// Le nom du fichier ne dépend que du jeu et du format réel de l'image.
pub fn enregistrer_image(
    octets: &[u8],
    id_jeu: u64,
    genre: Genre,
    dossier: &Path,
) -> Result<String, String> {
    let mut lecteur = image::ImageReader::new(Cursor::new(octets))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    lecteur.limits(crate::icons::limites_image());
    let ext = match lecteur.format() {
        Some(image::ImageFormat::Png) => "png",
        Some(image::ImageFormat::Jpeg) => "jpg",
        Some(image::ImageFormat::WebP) => "webp",
        _ => return Err("Format d'image non supporté (PNG, JPG ou WebP).".into()),
    };
    lecteur
        .decode()
        .map_err(|_| "Impossible de lire cette image.".to_string())?;
    let prefixe = match genre {
        Genre::Banniere => "banniere",
        Genre::Jaquette | Genre::Icone => "jaquette",
    };
    let nom = format!("{id_jeu}_{prefixe}_{}.{ext}", maintenant());
    fs::write(dossier.join(&nom), octets).map_err(|e| e.to_string())?;
    Ok(nom)
}

/// Importe une image choisie par l'utilisateur.
pub fn importer_image(
    source: &Path,
    id_jeu: u64,
    genre: Genre,
    dossier: &Path,
) -> Result<String, String> {
    let taille = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if taille > TAILLE_IMAGE_MAX {
        return Err("Cette image est trop lourde (30 Mo au maximum).".into());
    }
    let octets = fs::read(source).map_err(|e| e.to_string())?;
    enregistrer_image(&octets, id_jeu, genre, dossier)
}

/// Le résultat de SteamGridDB ressemble-t-il au nom cherché ? Sans accents ni
/// ponctuation, l'un doit contenir l'autre : « Hades » et « Hades II » vont
/// ensemble, « Portal » et « Half-Life » non.
pub fn ressemble(cherche: &str, trouve: &str) -> bool {
    let propre = |t: &str| -> String {
        crate::texte::sans_accents(t)
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let (a, b) = (propre(cherche), propre(trouve));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// Premier résultat pour un jeu : cherché sous son nom, puis sous celui de son
/// dossier si le nom ne donne rien. Le booléen dit si le résultat est douteux
/// (il ne ressemble à aucun des deux noms) : l'image est prise, mais à vérifier.
pub fn premier_resultat(
    nom: &str,
    dossier: Option<&str>,
    mut chercher: impl FnMut(&str) -> Result<Vec<ResultatJeu>, String>,
) -> Result<Option<(ResultatJeu, bool)>, String> {
    let autre = dossier.filter(|d| !d.trim().is_empty() && !d.trim().eq_ignore_ascii_case(nom));
    let mut essais = std::iter::once(nom).chain(autre);
    let trouve = loop {
        let Some(essai) = essais.next() else {
            return Ok(None);
        };
        if let Some(premier) = chercher(essai)?.into_iter().next() {
            break premier;
        }
    };
    let douteux = !ressemble(nom, &trouve.nom) && !autre.is_some_and(|d| ressemble(d, &trouve.nom));
    Ok(Some((trouve, douteux)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jeu_nomme(nom: &str) -> ResultatJeu {
        ResultatJeu {
            id: 1,
            nom: nom.into(),
            annee: None,
        }
    }

    #[test]
    fn un_resultat_ressemble_au_nom_cherche_ou_non() {
        assert!(ressemble("Hades", "Hades II"));
        assert!(ressemble("Pokémon Rouge", "pokemon rouge"));
        assert!(ressemble(
            "The Witcher 3 - Wild Hunt",
            "Witcher 3 Wild Hunt"
        ));
        assert!(!ressemble("Portal", "Half-Life"));
        assert!(!ressemble("", "Portal"));
    }

    #[test]
    fn le_nom_du_dossier_sert_quand_le_nom_ne_donne_rien() {
        let mut appels = Vec::new();
        let r = premier_resultat("Jeu 2024 repack", Some("Hollow Knight"), |t| {
            appels.push(t.to_string());
            Ok(if t == "Hollow Knight" {
                vec![jeu_nomme("Hollow Knight")]
            } else {
                Vec::new()
            })
        })
        .unwrap()
        .expect("trouvé par le dossier");
        assert_eq!(appels, ["Jeu 2024 repack", "Hollow Knight"]);
        assert!(!r.1, "il ressemble au dossier");
    }

    #[test]
    fn un_resultat_sans_rapport_est_signale_douteux() {
        let r = premier_resultat("Portal", Some("Portal"), |_| {
            Ok(vec![jeu_nomme("Half-Life")])
        })
        .unwrap()
        .unwrap();
        assert!(r.1);
        let mut appels = 0;
        premier_resultat("Portal", Some("portal"), |_| {
            appels += 1;
            Ok(Vec::new())
        })
        .unwrap();
        assert_eq!(appels, 1, "même nom : une seule recherche");
    }

    #[test]
    fn une_erreur_de_recherche_est_remontee() {
        let r = premier_resultat("X", None, |_| Err("réseau".into()));
        assert_eq!(r.unwrap_err(), "réseau");
    }

    fn png_1x1() -> Vec<u8> {
        let mut octets = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut Cursor::new(&mut octets), image::ImageFormat::Png)
            .unwrap();
        octets
    }

    fn dossier_test(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("omni_test_{nom}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Interroge le vrai SteamGridDB : `cargo test -- --ignored`.
    #[test]
    #[ignore = "requiert le réseau"]
    fn une_cle_invalide_est_refusee_en_direct() {
        let erreur = rechercher("cle-invalide", "Portal").unwrap_err();
        assert!(erreur.contains("Clé SteamGridDB refusée"), "{erreur}");
    }

    #[test]
    fn encode_accents_espaces_et_barres() {
        assert_eq!(encoder_segment("Half-Life 2"), "Half-Life%202");
        assert_eq!(encoder_segment("a/b?c"), "a%2Fb%3Fc");
        assert_eq!(encoder_segment("Été"), "%C3%89t%C3%A9");
    }

    fn resultat(id: u64, nom: &str, annee: Option<i32>) -> ResultatJeu {
        ResultatJeu {
            id,
            nom: nom.into(),
            annee,
        }
    }

    #[test]
    fn l_apercu_montre_l_image_qui_sera_telechargee() {
        let json = r#"{"data":[
            {"url":"http://cdn2.steamgriddb.com/a.png","thumb":"https://cdn2.steamgriddb.com/t/a.jpg"},
            {"url":"https://cdn2.steamgriddb.com/b.png","thumb":"https://cdn2.steamgriddb.com/t/b.jpg"},
            {"url":"https://cdn2.steamgriddb.com/c.png"}]}"#;
        let image = premiere_image(json).unwrap().unwrap();
        assert_eq!(image.url, "https://cdn2.steamgriddb.com/b.png");
        assert_eq!(image.apercu(), "https://cdn2.steamgriddb.com/t/b.jpg");
        // Sans petite image, ou si elle vient d'ailleurs : la grande.
        for thumb in ["null", r#""https://pirate.test/t.jpg""#] {
            let json = format!(
                r#"{{"data":[{{"url":"https://cdn2.steamgriddb.com/c.png","thumb":{thumb}}}]}}"#
            );
            let image = premiere_image(&json).unwrap().unwrap();
            assert_eq!(image.apercu(), "https://cdn2.steamgriddb.com/c.png");
        }
    }

    #[test]
    fn analyse_les_resultats_de_recherche() {
        let json = r#"{"success":true,"data":[
            {"id":12,"name":"Portal","release_date":1192000000,"types":["steam"]},
            {"id":13,"name":"Portal 2","release_date":null,"verified":true},
            {"id":14,"name":"Portail","release_date":"bientôt"}]}"#;
        assert_eq!(
            analyser_recherche(json).unwrap(),
            vec![
                resultat(12, "Portal", Some(2007)),
                resultat(13, "Portal 2", None),
                resultat(14, "Portail", None),
            ]
        );
        assert_eq!(resultat(1, "Portal", Some(2007)).libelle(), "Portal (2007)");
        assert_eq!(resultat(1, "Portal", None).libelle(), "Portal");
        assert!(
            analyser_recherche(r#"{"success":true,"data":[]}"#)
                .unwrap()
                .is_empty()
        );
        assert!(analyser_recherche("pas du json").is_err());
    }

    #[test]
    fn ignore_les_images_hors_de_steamgriddb() {
        let json = r#"{"data":[
            {"url":"http://cdn2.steamgriddb.com/a.png"},
            {"url":"https://steamgriddb.com.piege.test/b.png"},
            {"url":"https://cdn2.steamgriddb.com/c.png"}]}"#;
        assert_eq!(
            premiere_image(json).unwrap().map(|i| i.url).as_deref(),
            Some("https://cdn2.steamgriddb.com/c.png")
        );
        assert!(premiere_image(r#"{"data":[]}"#).unwrap().is_none());
    }

    #[test]
    fn url_autorisee_verifie_l_hote_exact() {
        assert!(url_autorisee("https://cdn2.steamgriddb.com/grid/x.png"));
        assert!(!url_autorisee("https://piegesteamgriddb.com/x.png"));
        assert!(!url_autorisee("https://exemple.test/?h=steamgriddb.com"));
    }

    #[test]
    fn url_autorisee_refuse_antislash_et_arobase() {
        assert!(!url_autorisee("https://steamgriddb.com@pirate.test/x.png"));
        assert!(!url_autorisee(
            "https://cdn2.steamgriddb.com@pirate.test/x.png"
        ));
        assert!(!url_autorisee(
            "https://pirate.test\\.steamgriddb.com/x.png"
        ));
        assert!(!url_autorisee("https://steamgriddb.com\\@pirate.test/"));
        assert!(url_autorisee("https://cdn2.steamgriddb.com/grid/x.png?a=1"));
    }

    #[test]
    fn enregistre_une_vraie_image_avec_son_format_reel() {
        let dossier = dossier_test("sgdb_ok");
        let nom = enregistrer_image(&png_1x1(), 7, Genre::Banniere, &dossier).unwrap();
        assert!(
            nom.starts_with("7_banniere_") && nom.ends_with(".png"),
            "{nom}"
        );
        assert!(dossier.join(&nom).is_file());
        let _ = fs::remove_dir_all(dossier);
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_une_image() {
        let dossier = dossier_test("sgdb_ko");
        assert!(enregistrer_image(b"<html>", 7, Genre::Jaquette, &dossier).is_err());
        assert_eq!(fs::read_dir(&dossier).unwrap().count(), 0);
        let _ = fs::remove_dir_all(dossier);
    }

    #[test]
    fn la_cle_vide_retire_le_fichier() {
        let dossier = dossier_test("sgdb_cle");
        let d = Dossiers::depuis_racine(dossier.clone());
        assert_eq!(lire_cle(&d), "");
        ecrire_cle(&d, "  abc123\n").unwrap();
        assert_eq!(lire_cle(&d), "abc123");
        ecrire_cle(&d, "").unwrap();
        assert!(!d.cle_api.exists());
        ecrire_cle(&d, "").unwrap();
        let _ = fs::remove_dir_all(dossier);
    }
}
