//! Vignettes des résultats de SteamGridDB : la jaquette que chaque jeu proposé
//! donnerait, pour ne pas choisir sur un nom seul.

use super::*;
use crate::steamgriddb::{self, ResultatJeu};
use std::collections::HashMap;

/// Taille de décodage, en pixels : de quoi rester net sur un écran agrandi.
const TAILLE_DECODEE: (u32, u32) = (200, 300);
/// Espace entre la vignette et le bord de sa carte.
const MARGE_CARTE: f32 = theme::ESPACE_XS;

/// Vignettes reçues, et celles qui arrivent encore d'un fil. Remplacer cette
/// valeur ferme le canal, ce qui arrête le fil.
#[derive(Default)]
pub(super) struct Vignettes {
    reception: Option<Receiver<(u64, egui::ColorImage)>>,
    textures: HashMap<u64, egui::TextureHandle>,
}

impl Vignettes {
    pub(super) fn charger(cle: String, resultats: &[ResultatJeu], ctx: &egui::Context) -> Self {
        let ids: Vec<u64> = resultats.iter().map(|r| r.id).collect();
        Self::charger_avec(ids, ctx, move |id| steamgriddb::vignette(&cle, id))
    }

    fn charger_avec(
        ids: Vec<u64>,
        ctx: &egui::Context,
        lire: impl Fn(u64) -> Result<Option<Vec<u8>>, String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for id in ids {
                // Réseau coupé ou clé refusée : les suivantes échoueraient aussi.
                let Ok(octets) = journal::noter("Vignette de SteamGridDB", lire(id)) else {
                    return;
                };
                let image = octets.and_then(|o| icons::decoder_octets(&o, TAILLE_DECODEE));
                if let Some(image) = image
                    && tx.send((id, image)).is_err()
                {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self {
            reception: Some(rx),
            textures: HashMap::new(),
        }
    }

    /// Reçoit les vignettes prêtes.
    pub(super) fn suivre(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.reception else { return };
        loop {
            match rx.try_recv() {
                Ok((id, image)) => {
                    let nom = format!("vignette_{id}");
                    let texture = ctx.load_texture(nom, image, egui::TextureOptions::LINEAR);
                    self.textures.insert(id, texture);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        self.reception = None;
    }

    pub(super) fn de(&self, id_sgdb: u64) -> Option<&egui::TextureHandle> {
        self.textures.get(&id_sgdb)
    }
}

/// Cartes des jeux trouvés. Renvoie celui sur lequel on a cliqué.
pub(super) fn cartes_resultats(
    ui: &mut egui::Ui,
    resultats: &[ResultatJeu],
    vignettes: &Vignettes,
    actif: bool,
) -> Option<u64> {
    let hauteur_max = (ui.ctx().content_rect().height() * theme::PART_RESULTATS)
        .max(theme::HAUTEUR_MIN_RESULTATS);
    egui::ScrollArea::vertical()
        .max_height(hauteur_max)
        .show(ui, |ui| {
            ui.add_enabled_ui(actif, |ui| {
                ui.horizontal_wrapped(|ui| {
                    resultats
                        .iter()
                        .filter(|r| carte_resultat(ui, r, vignettes.de(r.id)).clicked())
                        .map(|r| r.id)
                        .last()
                })
                .inner
            })
            .inner
        })
        .inner
}

fn carte_resultat(
    ui: &mut egui::Ui,
    r: &ResultatJeu,
    vignette: Option<&egui::TextureHandle>,
) -> egui::Response {
    let p = theme::p();
    let image = Vec2::new(
        theme::LARGEUR_VIGNETTE,
        theme::LARGEUR_VIGNETTE * RATIO_JAQUETTE,
    );
    let titre = RichText::new(r.libelle()).size(theme::POLICE_PETITE);
    let titre = egui::WidgetText::from(titre).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        theme::LARGEUR_CARTE_RESULTAT - 2.0 * MARGE_CARTE,
        FontId::proportional(theme::POLICE_PETITE),
    );
    let taille = Vec2::new(
        theme::LARGEUR_CARTE_RESULTAT,
        image.y + titre.size().y + 3.0 * MARGE_CARTE,
    );
    let (zone, reponse) = ui.allocate_exact_size(taille, egui::Sense::click());
    let peintre = ui.painter_at(zone);
    if reponse.hovered() || reponse.has_focus() {
        let fond = p.accent.gamma_multiply(0.15);
        peintre.rect_filled(zone, CornerRadius::same(theme::RAYON_M), fond);
    }
    let haut = zone.center_top() + Vec2::new(0.0, MARGE_CARTE + image.y / 2.0);
    let cadre = egui::Rect::from_center_size(haut, image);
    peindre_vignette(&peintre, cadre, vignette);
    let sous_l_image = egui::pos2(
        zone.center().x - titre.size().x / 2.0,
        cadre.bottom() + MARGE_CARTE,
    );
    peintre.galley(sous_l_image, titre, p.fg);
    reponse
        .on_hover_text(r.libelle())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Dessine une vignette sans la déformer, ou un cadre vide en attendant.
pub(super) fn peindre_vignette(
    peintre: &egui::Painter,
    zone: egui::Rect,
    vignette: Option<&egui::TextureHandle>,
) {
    let Some(t) = vignette else {
        let fond = theme::p().fg_muted.gamma_multiply(0.15);
        peintre.rect_filled(zone, CornerRadius::same(theme::RAYON_S), fond);
        return;
    };
    let taille = t.size_vec2();
    let echelle = (zone.width() / taille.x).min(zone.height() / taille.y);
    let cadre = egui::Rect::from_center_size(zone.center(), taille * echelle);
    let tout = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    peintre.image(t.id(), cadre, tout, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(largeur: u32, hauteur: u32) -> Vec<u8> {
        let mut octets = Vec::new();
        image::RgbaImage::new(largeur, hauteur)
            .write_to(
                &mut std::io::Cursor::new(&mut octets),
                image::ImageFormat::Png,
            )
            .unwrap();
        octets
    }

    fn attendre(v: &mut Vignettes, ctx: &egui::Context) {
        let debut = Instant::now();
        while v.reception.is_some() {
            assert!(debut.elapsed() < Duration::from_secs(10), "trop long");
            v.suivre(ctx);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn les_vignettes_arrivent_et_celles_qui_manquent_ne_bloquent_rien() {
        let ctx = egui::Context::default();
        let mut v = Vignettes::charger_avec(vec![1, 2, 3, 4], &ctx, |id| match id {
            1 => Ok(Some(png(600, 900))),
            2 => Ok(None),
            3 => Ok(Some(b"pas une image".to_vec())),
            _ => Ok(Some(png(20, 30))),
        });
        attendre(&mut v, &ctx);
        assert_eq!(v.de(1).unwrap().size(), [200, 300], "réduite");
        assert!(v.de(2).is_none());
        assert!(v.de(3).is_none());
        assert!(v.de(4).is_some());
    }

    #[test]
    fn une_erreur_de_reseau_arrete_le_chargement() {
        let ctx = egui::Context::default();
        let appels = Arc::new(AtomicU64::new(0));
        let compteur = Arc::clone(&appels);
        let mut v = Vignettes::charger_avec(vec![1, 2, 3], &ctx, move |_| {
            compteur.fetch_add(1, Ordering::Relaxed);
            Err("réseau coupé".into())
        });
        attendre(&mut v, &ctx);
        assert_eq!(appels.load(Ordering::Relaxed), 1);
    }
}
