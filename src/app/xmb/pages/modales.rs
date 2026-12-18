//! Pages qui remplacent les fenêtres du bureau : navigateur de fichiers, revue du scan, confirmations.

use super::*;
use crate::app::dialogues::{RISQUES_AFFICHES, sort_des_images_importees};
use crate::app::visuels;

/// Entrées d'action avant les jeux trouvés dans la revue d'un scan. Le tableau
/// de `elements_revue` a cette taille : en ajouter ou en retirer une sans
/// changer ce nombre ne compile pas.
pub(in crate::app::xmb) const ACTIONS_REVUE: usize = 5;

impl App {
    pub(super) fn elements_fichiers(&mut self, but: &But, dossier: Option<&Path>) -> Vec<Element> {
        let extensions = but.extensions();
        let Some(entrees) = self.xmb.entrees_fichiers(dossier, extensions) else {
            return vec![info("Lecture en cours…", "")];
        };
        let mut liste = Vec::new();
        if let (true, Some(d)) = (but.cherche_un_dossier(), dossier) {
            let titre = match but {
                But::Exporter => "Exporter ici",
                _ => "Scanner ce dossier",
            };
            liste.push(interne(
                "✔",
                titre,
                d.display().to_string(),
                Interne::Selection(but.clone(), d.to_path_buf()),
            ));
        }
        liste.extend(entrees.iter().map(|e| {
            let (glyphe, effet) = if e.dossier {
                ("🗁", Interne::Entrer(but.clone(), e.chemin.clone()))
            } else {
                ("▶", Interne::Selection(but.clone(), e.chemin.clone()))
            };
            interne(glyphe, e.nom.clone(), "", effet)
        }));
        if liste.is_empty() {
            liste.push(info("Rien à afficher ici", ""));
        }
        liste
    }

    pub(in crate::app::xmb) fn elements_revue(&self) -> Vec<Element> {
        let Some(revue) = &self.revue else {
            return Vec::new();
        };
        let n = revue.candidats.iter().filter(|c| c.coche).count();
        let (effet, detail) = match n {
            0 => (Effet::Aucun, "Cochez au moins un jeu"),
            _ => (Effet::Interne(Interne::ImporterRevue), ""),
        };
        let importer = format!("Importer {}", crate::texte::nb_jeux(n));
        let actions: [Element; ACTIONS_REVUE] = [
            el("✔", importer, detail, effet),
            interne("●", "Tout cocher", "", Interne::ToutCocher(true)),
            interne("○", "Tout décocher", "", Interne::ToutCocher(false)),
            interne("●", "Uniquement les principaux", "", Interne::Principaux),
            interne("×", "Annuler", "", Interne::AnnulerRevue),
        ];
        let mut e = Vec::from(actions);
        e.extend(revue.candidats.iter().enumerate().map(|(i, c)| {
            let origine = if c.doublon {
                "Déjà dans la bibliothèque"
            } else if c.ignore {
                "Ignoré par le scan"
            } else {
                c.groupe.as_str()
            };
            let detail = format!("{origine}  ·  {}", c.fichier());
            let effet = if c.doublon {
                Effet::Aucun
            } else {
                Effet::Interne(Interne::BasculerCandidat(i))
            };
            el(coche(c.coche), c.nom.clone(), detail, effet)
        }));
        e
    }

    pub(super) fn elements_dialogue(&self) -> Vec<Element> {
        let nom = |id: u64| self.bib.jeu(id).map(|j| j.nom.clone()).unwrap_or_default();
        let annuler = interne("×", "Annuler", "", Interne::FermerDialogue);
        let question = |titre: String, detail: String, id: u64| {
            let pertes = self.bib.jeu(id).and_then(bibliotheque::resume_pertes);
            let mut lignes = vec![info(titre, detail)];
            lignes.extend(pertes.map(|p| info("Seront effacés du launcher", p)));
            lignes
        };
        match &self.dialogue {
            Some(Dialogue::Retirer(id)) => {
                let mut e = question(
                    format!("Retirer «\u{a0}{}\u{a0}»\u{a0}?", nom(*id)),
                    "Le jeu reste installé sur votre ordinateur".to_string(),
                    *id,
                );
                let retirer = interne("➖", "Retirer", "", Interne::ConfirmerRetrait(*id));
                e.extend([retirer, annuler]);
                e
            }
            Some(Dialogue::Supprimer {
                id,
                cible,
                avertissement,
            }) => {
                let detail = match avertissement {
                    Some(texte) => format!("{} : {texte}", cible.display()),
                    None => format!("{} part à la corbeille", cible.display()),
                };
                let mut e = question(
                    format!("Supprimer «\u{a0}{}\u{a0}»\u{a0}?", nom(*id)),
                    detail,
                    *id,
                );
                let supprimer = interne(
                    "🗑",
                    if avertissement.is_some() {
                        "Effacer définitivement"
                    } else {
                        "Mettre à la corbeille"
                    },
                    "",
                    Interne::ConfirmerSuppression(*id, cible.clone()),
                );
                e.extend([supprimer, annuler]);
                e
            }
            Some(Dialogue::SuppressionRefusee { id, raison }) => vec![
                info(
                    format!("Suppression de «\u{a0}{}\u{a0}» impossible", nom(*id)),
                    raison.clone(),
                ),
                interne(
                    "➖",
                    "Retirer seulement du launcher",
                    "",
                    Interne::ConfirmerRetrait(*id),
                ),
                action(
                    "🗁",
                    "Ouvrir l'emplacement",
                    FENETRE_WINDOWS,
                    Action::OuvrirEmplacement(*id),
                ),
                annuler,
            ],
            Some(Dialogue::Hasard(id)) => {
                let resume = self.bib.jeu(*id).map(resume_jeu).unwrap_or_default();
                let jeu = Element {
                    visuel: Visuel::Jeu(*id),
                    ..info(nom(*id), resume)
                };
                vec![
                    jeu,
                    interne("▶", "Jouer", "", Interne::JouerTirage(*id)),
                    el("🎲", "Un autre", "", Effet::Action(Action::JeuAuHasard)),
                    annuler,
                ]
            }
            Some(Dialogue::DejaLance(id)) => vec![
                info(
                    format!("«\u{a0}{}\u{a0}» tourne déjà", nom(*id)),
                    "Le lancer de nouveau ouvrirait une seconde copie",
                ),
                interne("▶", "Lancer quand même", "", Interne::LancerQuandMeme(*id)),
                annuler,
            ],
            Some(Dialogue::VoisinsDeplaces { voisins }) => vec![
                info(
                    format!(
                        "{} aussi au nouvel endroit",
                        crate::texte::compte(
                            voisins.len(),
                            "autre jeu se trouve",
                            "autres jeux se trouvent"
                        )
                    ),
                    voisins
                        .iter()
                        .take(theme::VOISINS_AFFICHES)
                        .map(|(id, _)| nom(*id))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                interne(
                    "🔧",
                    format!("Les réparer ({})", voisins.len()),
                    "",
                    Interne::ReparerVoisins,
                ),
                annuler,
            ],
            Some(Dialogue::Introuvable(id)) => vec![
                info(
                    format!("«\u{a0}{}\u{a0}» est introuvable", nom(*id)),
                    "Déplacé\u{a0}? Indiquez son nouvel emplacement. Sinon, retirez-le",
                ),
                page(
                    "🗁",
                    "Localiser l'exécutable",
                    "",
                    Page::Fichiers(But::Localiser(*id), None),
                ),
                interne(
                    "➖",
                    "Retirer du launcher",
                    "",
                    Interne::ConfirmerRetrait(*id),
                ),
                interne(
                    "×",
                    "Plus tard",
                    "Ne plus demander pendant cette session",
                    Interne::IntrouvablesPlusTard,
                ),
            ],
            Some(Dialogue::SupprimerTag(t)) => {
                let n = self.bib.config.jeux.iter().filter(|j| j.a_tag(t)).count();
                vec![
                    info(
                        format!(
                            "Retirer la collection «\u{a0}{t}\u{a0}» de {}\u{a0}?",
                            crate::texte::nb_jeux(n)
                        ),
                        "Les jeux eux-mêmes ne sont pas touchés",
                    ),
                    interne(
                        "🗑",
                        "Supprimer la collection",
                        "",
                        Interne::ConfirmerSuppressionTag(t.clone()),
                    ),
                    annuler,
                ]
            }
            Some(Dialogue::RemplacerImages {
                id_sgdb,
                definies,
                manquantes,
            }) => {
                let mut e = vec![
                    info(
                        format!("Remplacer {}\u{a0}?", visuels::nommer_images(definies)),
                        visuels::sort_des_images(definies),
                    ),
                    interne(
                        "⬇",
                        "Remplacer",
                        "",
                        Interne::ConfirmerImages(*id_sgdb, visuels::IMAGES_D_UN_JEU.to_vec()),
                    ),
                ];
                if !manquantes.is_empty() {
                    e.push(interne(
                        "+",
                        format!("Ajouter seulement {}", visuels::nommer_images(manquantes)),
                        "",
                        Interne::ConfirmerImages(*id_sgdb, manquantes.clone()),
                    ));
                }
                e.push(annuler);
                e
            }
            Some(Dialogue::RetirerIntrouvables { noms }) => vec![
                info(
                    format!(
                        "Retirer {} {}\u{a0}?",
                        crate::texte::nb_jeux(noms.len()),
                        crate::texte::mot(noms.len(), "introuvable", "introuvables")
                    ),
                    "",
                ),
                interne("➖", "Retirer", "", Interne::ConfirmerIntrouvables),
                annuler,
            ],
            Some(Dialogue::Restaurer(s)) => vec![
                info(
                    format!(
                        "Restaurer la sauvegarde du {}\u{a0}?",
                        sauvegarde::libelle_date(s.date)
                    ),
                    "Une copie de l'état actuel est faite avant",
                ),
                interne(
                    "↺",
                    "Restaurer",
                    "",
                    Interne::ConfirmerRestauration(s.chemin.clone()),
                ),
                annuler,
            ],
            Some(Dialogue::Importer {
                config,
                fichier,
                images,
                ..
            }) => {
                let mut elements = vec![info(
                    format!(
                        "«\u{a0}{fichier}\u{a0}»\u{a0}: {}",
                        crate::texte::nb_jeux(config.jeux.len())
                    ),
                    sort_des_images_importees(images.is_some()),
                )];
                let risques = verif_import::jeux_a_risque(config);
                if !risques.is_empty() {
                    elements.push(info(
                        format!(
                            "Attention\u{a0}: {} {} un interpréteur ou des arguments",
                            crate::texte::nb_jeux(risques.len()),
                            crate::texte::mot(risques.len(), "lance", "lancent")
                        ),
                        "Vérifiez-les avant de les lancer",
                    ));
                    for r in risques.iter().take(RISQUES_AFFICHES) {
                        elements.push(info(r.nom.clone(), r.motif.clone()));
                    }
                }
                elements.extend([
                    interne("+", "Ajouter les jeux manquants", "", Interne::ImportFusion),
                    interne(
                        "↺",
                        "Tout remplacer",
                        "Bibliothèque et paramètres",
                        Interne::ImportRemplacer,
                    ),
                    annuler,
                ]);
                elements
            }
            _ => vec![annuler],
        }
    }
}
