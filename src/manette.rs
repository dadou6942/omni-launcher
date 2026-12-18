//! Lecture de la manette dans un thread dédié : les boutons sont traduits en
//! commandes de navigation, avec répétition quand une direction est maintenue.

use crate::journal;
use eframe::egui;
use gilrs::{Axis, Button, EventType, Gilrs};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const DELAI_REPETITION: Duration = Duration::from_millis(400);
const INTERVALLE_REPETITION: Duration = Duration::from_millis(110);
const SEUIL_STICK: f32 = 0.6;
/// Seuil plus bas pour relâcher : évite les à-coups autour du seuil.
const SEUIL_RELACHE: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commande {
    Haut,
    Bas,
    Gauche,
    Droite,
    /// A (Xbox) / Croix (PlayStation)
    Valider,
    /// B / Rond
    Retour,
    /// Y / Triangle
    Options,
    /// X / Carré
    Recherche,
    /// LB / L1
    FiltrePrecedent,
    /// RB / R1
    FiltreSuivant,
    /// LT / L2
    SautPrecedent,
    /// RT / R2
    SautSuivant,
    /// Start / Menu / Options
    Parametres,
    /// F11 : ne vient que du clavier et des boutons de l'interface.
    BasculerPleinEcran,
}

/// Famille de manette, pour afficher les bons boutons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilleManette {
    Xbox,
    PlayStation,
}

/// Noms des gâchettes hautes gauche et droite : Q et E au clavier, LB et RB
/// sur une manette Xbox, L1 et R1 sur une manette PlayStation.
pub fn noms_gachettes(famille: Option<FamilleManette>) -> (&'static str, &'static str) {
    match famille {
        None => ("Q", "E"),
        Some(FamilleManette::Xbox) => ("LB", "RB"),
        Some(FamilleManette::PlayStation) => ("L1", "R1"),
    }
}

/// Noms des boutons du plein écran : touches du clavier, ou boutons de la manette.
pub struct NomsBoutons {
    pub valider: &'static str,
    pub retour: &'static str,
    pub options: &'static str,
    pub menu: &'static str,
    /// Les deux gâchettes basses, qui sautent dans une longue liste.
    pub sauts: &'static str,
}

pub fn noms_boutons(famille: Option<FamilleManette>) -> NomsBoutons {
    let (valider, retour, options, menu, sauts) = match famille {
        None => ("Entrée", "Échap", "F", "P", "Page préc. / suiv."),
        Some(FamilleManette::Xbox) => ("A", "B", "Y", "Menu", "LT / RT"),
        Some(FamilleManette::PlayStation) => ("Croix", "Rond", "Triangle", "Options", "L2 / R2"),
    };
    NomsBoutons {
        valider,
        retour,
        options,
        menu,
        sauts,
    }
}

const VENDEUR_SONY: u16 = 0x054c;

/// Sans information sur le fabricant, on suppose une manette de type Xbox.
fn famille(vendeur: Option<u16>) -> FamilleManette {
    match vendeur {
        Some(VENDEUR_SONY) => FamilleManette::PlayStation,
        _ => FamilleManette::Xbox,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MsgManette {
    Commande(Commande),
    Connectee(String, FamilleManette),
    Deconnectee,
    /// Guide, ou Select et Start ensemble : ramener le launcher devant.
    Rappel,
}

/// Détecte le geste qui rappelle le launcher quand un jeu est fermé : le
/// bouton Guide, ou Select et Start tenus ensemble, dans un ordre ou l'autre.
#[derive(Default)]
struct AccordRappel {
    select: bool,
    start: bool,
}

impl AccordRappel {
    /// Note l'état d'un bouton. Vrai quand cet appui déclenche le rappel.
    fn maj(&mut self, b: Button, appuye: bool) -> bool {
        match b {
            Button::Mode => return appuye,
            Button::Select => self.select = appuye,
            Button::Start => self.start = appuye,
            _ => return false,
        }
        appuye && self.select && self.start
    }
}

/// Démarre la lecture de la manette. Si aucune API de manette n'est
/// disponible, le canal reste simplement muet.
pub fn demarrer(ctx: egui::Context) -> Receiver<MsgManette> {
    let (tx, rx) = channel();
    let fil = std::thread::Builder::new()
        .name("manette".into())
        .spawn(move || boucle(&tx, &ctx));
    let _ = journal::noter("Démarrage de la lecture des manettes", fil);
    rx
}

fn boucle(tx: &Sender<MsgManette>, ctx: &egui::Context) {
    let mut gilrs = match Gilrs::new() {
        Ok(gilrs) => gilrs,
        Err(e) => {
            journal::erreur("Manettes indisponibles", e);
            return;
        }
    };
    let envoyer = |m: MsgManette| {
        let ok = tx.send(m).is_ok();
        ctx.request_repaint();
        ok
    };
    for (_, g) in gilrs.gamepads() {
        envoyer(MsgManette::Connectee(
            g.name().to_string(),
            famille(g.vendor_id()),
        ));
    }

    let mut stick = (0.0f32, 0.0f32);
    let mut croix: Option<Commande> = None;
    let mut repetition = Repetition::default();
    let mut rappel = AccordRappel::default();

    loop {
        let attente = repetition
            .prochaine()
            .map(|t| t.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::from_millis(500));

        if let Some(ev) = gilrs.next_event_blocking(Some(attente)) {
            let msg = match ev.event {
                EventType::ButtonPressed(b, _) if rappel.maj(b, true) => Some(MsgManette::Rappel),
                EventType::ButtonPressed(b, _) => match b {
                    Button::DPadUp => {
                        croix = Some(Commande::Haut);
                        None
                    }
                    Button::DPadDown => {
                        croix = Some(Commande::Bas);
                        None
                    }
                    Button::DPadLeft => {
                        croix = Some(Commande::Gauche);
                        None
                    }
                    Button::DPadRight => {
                        croix = Some(Commande::Droite);
                        None
                    }
                    autre => bouton(autre).map(MsgManette::Commande),
                },
                EventType::ButtonReleased(b, _) => {
                    rappel.maj(b, false);
                    if croix.is_some() && croix == direction_croix(b) {
                        croix = None;
                    }
                    None
                }
                EventType::AxisChanged(Axis::LeftStickX, v, _) => {
                    stick.0 = v;
                    None
                }
                EventType::AxisChanged(Axis::LeftStickY, v, _) => {
                    stick.1 = v;
                    None
                }
                EventType::Connected => {
                    let g = gilrs.gamepad(ev.id);
                    Some(MsgManette::Connectee(
                        g.name().to_string(),
                        famille(g.vendor_id()),
                    ))
                }
                EventType::Disconnected => {
                    croix = None;
                    stick = (0.0, 0.0);
                    let reste = gilrs.gamepads().count() > 0;
                    (!reste).then_some(MsgManette::Deconnectee)
                }
                _ => None,
            };
            if let Some(m) = msg
                && !envoyer(m)
            {
                return;
            }
        }

        let voulue = croix.or_else(|| direction_stick(stick, repetition.tenue()));
        if let Some(c) = repetition.maj(voulue, Instant::now())
            && !envoyer(MsgManette::Commande(c))
        {
            return;
        }
    }
}

fn bouton(b: Button) -> Option<Commande> {
    Some(match b {
        Button::South => Commande::Valider,
        Button::East => Commande::Retour,
        Button::North => Commande::Options,
        Button::West => Commande::Recherche,
        Button::LeftTrigger => Commande::FiltrePrecedent,
        Button::RightTrigger => Commande::FiltreSuivant,
        Button::LeftTrigger2 => Commande::SautPrecedent,
        Button::RightTrigger2 => Commande::SautSuivant,
        Button::Start => Commande::Parametres,
        _ => return None,
    })
}

fn direction_croix(b: Button) -> Option<Commande> {
    Some(match b {
        Button::DPadUp => Commande::Haut,
        Button::DPadDown => Commande::Bas,
        Button::DPadLeft => Commande::Gauche,
        Button::DPadRight => Commande::Droite,
        _ => return None,
    })
}

/// Direction indiquée par le stick gauche (Y positif = haut).
fn direction_stick((x, y): (f32, f32), actuelle: Option<Commande>) -> Option<Commande> {
    let seuil = if actuelle.is_some() {
        SEUIL_RELACHE
    } else {
        SEUIL_STICK
    };
    if x.abs().max(y.abs()) < seuil {
        return None;
    }
    Some(if x.abs() > y.abs() {
        if x > 0.0 {
            Commande::Droite
        } else {
            Commande::Gauche
        }
    } else if y > 0.0 {
        Commande::Haut
    } else {
        Commande::Bas
    })
}

/// Répétition automatique d'une direction maintenue.
#[derive(Default)]
struct Repetition {
    tenue: Option<(Commande, Instant)>,
}

impl Repetition {
    fn tenue(&self) -> Option<Commande> {
        self.tenue.map(|(c, _)| c)
    }

    fn prochaine(&self) -> Option<Instant> {
        self.tenue.map(|(_, t)| t)
    }

    /// Renvoie la commande à émettre maintenant, s'il y en a une.
    fn maj(&mut self, voulue: Option<Commande>, maintenant: Instant) -> Option<Commande> {
        match (voulue, self.tenue) {
            (None, _) => {
                self.tenue = None;
                None
            }
            (Some(v), Some((c, t))) if v == c => {
                if maintenant >= t {
                    self.tenue = Some((c, maintenant + INTERVALLE_REPETITION));
                    Some(c)
                } else {
                    None
                }
            }
            (Some(v), _) => {
                self.tenue = Some((v, maintenant + DELAI_REPETITION));
                Some(v)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_des_boutons() {
        assert_eq!(bouton(Button::South), Some(Commande::Valider));
        assert_eq!(bouton(Button::East), Some(Commande::Retour));
        assert_eq!(bouton(Button::North), Some(Commande::Options));
        assert_eq!(bouton(Button::West), Some(Commande::Recherche));
        assert_eq!(bouton(Button::LeftTrigger), Some(Commande::FiltrePrecedent));
        assert_eq!(bouton(Button::RightTrigger), Some(Commande::FiltreSuivant));
        assert_eq!(bouton(Button::LeftTrigger2), Some(Commande::SautPrecedent));
        assert_eq!(bouton(Button::RightTrigger2), Some(Commande::SautSuivant));
        assert_eq!(bouton(Button::Start), Some(Commande::Parametres));
        assert_eq!(bouton(Button::Select), None);
    }

    #[test]
    fn select_et_start_ensemble_rappellent_le_launcher_dans_les_deux_ordres() {
        let mut a = AccordRappel::default();
        assert!(!a.maj(Button::Start, true), "Start seul ouvre le menu");
        assert!(a.maj(Button::Select, true));
        a.maj(Button::Select, false);
        a.maj(Button::Start, false);
        assert!(!a.maj(Button::Select, true));
        assert!(a.maj(Button::Start, true));
        // Le bouton Guide suffit, et un autre bouton ne compte pas.
        assert!(AccordRappel::default().maj(Button::Mode, true));
        assert!(!AccordRappel::default().maj(Button::South, true));
        assert!(!AccordRappel::default().maj(Button::Mode, false));
    }

    #[test]
    fn les_gachettes_portent_le_nom_de_la_famille() {
        assert_eq!(noms_gachettes(None), ("Q", "E"));
        assert_eq!(noms_gachettes(Some(FamilleManette::Xbox)), ("LB", "RB"));
        assert_eq!(
            noms_gachettes(Some(FamilleManette::PlayStation)),
            ("L1", "R1")
        );
    }

    #[test]
    fn famille_selon_le_fabricant() {
        assert_eq!(famille(Some(0x054c)), FamilleManette::PlayStation);
        assert_eq!(famille(Some(0x045e)), FamilleManette::Xbox);
        assert_eq!(famille(None), FamilleManette::Xbox);
    }

    #[test]
    fn stick_avec_hysteresis() {
        assert_eq!(direction_stick((0.5, 0.0), None), None);
        assert_eq!(direction_stick((0.7, 0.2), None), Some(Commande::Droite));
        assert_eq!(direction_stick((0.1, -0.9), None), Some(Commande::Bas));
        assert_eq!(direction_stick((0.0, 0.8), None), Some(Commande::Haut));
        // Une fois engagé, on tient jusqu'au seuil de relâche.
        assert_eq!(
            direction_stick((0.5, 0.0), Some(Commande::Droite)),
            Some(Commande::Droite)
        );
        assert_eq!(direction_stick((0.3, 0.0), Some(Commande::Droite)), None);
    }

    #[test]
    fn repetition_apres_delai() {
        let t0 = Instant::now();
        let mut r = Repetition::default();
        assert_eq!(r.maj(Some(Commande::Bas), t0), Some(Commande::Bas));
        assert_eq!(
            r.maj(Some(Commande::Bas), t0 + Duration::from_millis(100)),
            None
        );
        let t1 = t0 + DELAI_REPETITION;
        assert_eq!(r.maj(Some(Commande::Bas), t1), Some(Commande::Bas));
        assert_eq!(
            r.maj(Some(Commande::Bas), t1 + Duration::from_millis(50)),
            None
        );
        assert_eq!(
            r.maj(Some(Commande::Bas), t1 + INTERVALLE_REPETITION),
            Some(Commande::Bas)
        );
        // Changement de direction : émission immédiate.
        assert_eq!(
            r.maj(Some(Commande::Gauche), t1 + INTERVALLE_REPETITION),
            Some(Commande::Gauche)
        );
        assert_eq!(r.maj(None, t1 + INTERVALLE_REPETITION), None);
        assert_eq!(r.prochaine(), None);
    }
}
