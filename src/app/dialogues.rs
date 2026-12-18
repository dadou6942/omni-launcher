//! Boîtes de dialogue du mode bureau.

use super::donnees::ModeImport;
use super::*;

/// Ce qu'une boîte de dialogue demande pour la fin de l'image.
#[derive(Default)]
pub(super) struct Issue {
    pub(super) fermer: bool,
    /// Appliquée après la fermeture de la boîte de dialogue.
    action: Option<ActionDialogue>,
    /// Appliquée sans fermer la boîte de dialogue (édition des tags).
    pub(super) modification: Option<ActionDialogue>,
}

impl App {
    pub(super) fn fenetre_dialogue(&mut self, ctx: &egui::Context) {
        let jaquette = self.jaquette_proposee();
        let lot = match self.dialogue {
            Some(Dialogue::TagsSelection { .. }) => self.tags_du_groupe(),
            _ => (0, Vec::new()),
        };
        let Some(dialogue) = &mut self.dialogue else {
            return;
        };
        let mut issue = Issue::default();
        let bibliotheque = &self.bib.config;

        let reponse = egui::Modal::new(egui::Id::unique("dialogue")).show(ctx, |ui| {
            ui.set_max_width(theme::LARGEUR_DIALOGUE);
            match dialogue {
                Dialogue::Retirer(id) => dialogue_retirer(ui, bibliotheque, id, &mut issue),
                Dialogue::Supprimer {
                    id,
                    cible,
                    avertissement,
                } => dialogue_supprimer(
                    ui,
                    bibliotheque,
                    id,
                    cible,
                    avertissement.as_deref(),
                    &mut issue,
                ),
                Dialogue::SuppressionRefusee { id, raison } => {
                    dialogue_suppression_refusee(ui, bibliotheque, id, raison, &mut issue)
                }
                Dialogue::Introuvable(id) => dialogue_introuvable(ui, bibliotheque, id, &mut issue),
                Dialogue::DejaLance(id) => dialogue_deja_lance(ui, bibliotheque, *id, &mut issue),
                Dialogue::VoisinsDeplaces { voisins } => {
                    dialogue_voisins(ui, bibliotheque, voisins, &mut issue)
                }
                Dialogue::TagsSelection { saisie } => {
                    selection::dialogue_tags_selection(ui, &lot, saisie, &mut issue);
                }
                Dialogue::Hasard(id) => {
                    dialogue_hasard(ui, bibliotheque, *id, jaquette, &mut issue)
                }
                Dialogue::Historique(id) => match bibliotheque.jeux.iter().find(|j| j.id == *id) {
                    Some(jeu) => historique::dialogue_historique(ui, jeu, &mut issue),
                    None => issue.fermer = true,
                },
                Dialogue::RetirerIntrouvables { noms } => {
                    dialogue_retirer_introuvables(ui, noms, &mut issue)
                }
                Dialogue::Arguments { id, texte } => {
                    dialogue_arguments(ui, bibliotheque, id, texte, &mut issue)
                }
                Dialogue::TempsDeJeu { id, texte } => {
                    dialogue_temps(ui, bibliotheque, *id, texte, &mut issue)
                }
                Dialogue::Tags { id, saisie } => {
                    dialogue_tags(ui, bibliotheque, id, saisie, &mut issue)
                }
                Dialogue::RemplacerImages {
                    id_sgdb,
                    definies,
                    manquantes,
                } => dialogue_remplacer_images(ui, *id_sgdb, definies, manquantes, &mut issue),
                Dialogue::Notes { id, statut, texte } => {
                    dialogue_notes(ui, bibliotheque, id, statut, texte, &mut issue)
                }
                Dialogue::RenommerTag { ancien, texte } => {
                    dialogue_renommer_tag(ui, ancien, texte, &mut issue)
                }
                Dialogue::SupprimerTag(tag) => {
                    dialogue_supprimer_tag(ui, bibliotheque, tag, &mut issue)
                }
                Dialogue::Restaurer(info) => dialogue_restaurer(ui, info, &mut issue),
                Dialogue::Importer {
                    config,
                    fichier,
                    nouveaux,
                    images,
                } => dialogue_importer(ui, config, fichier, *nouveaux, images, &mut issue),
            }
        });
        if reponse.should_close() {
            issue.fermer = true;
        }
        if let Some(modification) = issue.modification {
            modification(self, ctx);
        }
        if let Some(action) = issue.action {
            self.dialogue = None;
            action(self, ctx);
        } else if issue.fermer {
            self.fermer_dialogue();
        }
    }
}

impl App {
    /// Jaquette du jeu tiré au hasard, s'il en a une.
    fn jaquette_proposee(&mut self) -> Option<egui::TextureHandle> {
        let Some(Dialogue::Hasard(id)) = self.dialogue else {
            return None;
        };
        let fichier = self.bib.jeu(id)?.jaquette.clone()?;
        self.icones.visuel(id, Genre::Jaquette, &fichier)
    }
}

fn dialogue_hasard(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: u64,
    jaquette: Option<egui::TextureHandle>,
    issue: &mut Issue,
) {
    let p = theme::p();
    let Some(jeu) = bibliotheque.jeux.iter().find(|j| j.id == id) else {
        issue.fermer = true;
        return;
    };
    ui.heading("Jeu au hasard");
    ui.add_space(theme::ESPACE_S);
    ui.horizontal(|ui| {
        if let Some(t) = &jaquette {
            let taille = Vec2::new(
                theme::LARGEUR_VIGNETTE,
                theme::LARGEUR_VIGNETTE * RATIO_JAQUETTE,
            );
            ui.add(egui::Image::new(t).fit_to_exact_size(taille));
        }
        ui.vertical(|ui| {
            let nom = RichText::new(&jeu.nom).size(theme::POLICE_NOM_JEU);
            ui.label(nom.family(theme::gras()));
            ui.label(RichText::new(resume_jeu(jeu)).color(p.fg_muted));
        });
    });
    ui.add_space(theme::ESPACE_M);
    ui.horizontal(|ui| {
        let jouer =
            egui::Button::new(RichText::new("▶  Jouer").color(p.sur_accent())).fill(p.accent);
        if ui.add(jouer).clicked() {
            issue.action = Some(Box::new(move |app, ctx| {
                app.executer(Action::Lancer(id), ctx)
            }));
        }
        // Un nouveau tirage garde la fenêtre : il écarte le jeu affiché.
        if ui.button("🎲  Un autre").clicked() {
            issue.modification = Some(Box::new(|app, _| app.proposer_au_hasard()));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn nom(id: &u64, jeux: &[Jeu]) -> String {
    jeux.iter()
        .find(|j| j.id == *id)
        .map(|j| j.nom.clone())
        .unwrap_or_default()
}

/// Dit ce que la bibliothèque oublie avec ce jeu, s'il y a quelque chose à perdre.
fn annoncer_pertes(ui: &mut egui::Ui, id: &u64, jeux: &[Jeu]) {
    let pertes = jeux
        .iter()
        .find(|j| j.id == *id)
        .and_then(bibliotheque::resume_pertes);
    if let Some(pertes) = pertes {
        ui.label(format!("Seront effacés du launcher\u{a0}: {pertes}."));
    }
}

fn dialogue_retirer(ui: &mut egui::Ui, bibliotheque: &Config, id: &mut u64, issue: &mut Issue) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    ui.heading("Retirer du launcher");
    ui.label(format!(
        "Retirer «\u{a0}{}\u{a0}» de la bibliothèque\u{a0}?",
        nom(&id, jeux)
    ));
    ui.label(RichText::new("Le jeu reste installé sur votre ordinateur.").color(p.fg_muted));
    annoncer_pertes(ui, &id, jeux);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Retirer").clicked() {
            issue.action = Some(Box::new(move |app, _| app.retirer(id)));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_supprimer(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: &mut u64,
    cible: &std::path::Path,
    avertissement: Option<&str>,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let (id, cible) = (*id, cible.to_path_buf());
    ui.heading(RichText::new("Supprimer le jeu du disque").color(p.danger));
    // Un jeu ajouté à la main ne perd que son exécutable.
    let genre = if cible
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        "Le fichier"
    } else {
        "Le dossier"
    };
    ui.label(format!(
        "{genre} suivant de «\u{a0}{}\u{a0}» va être {}\u{a0}:",
        nom(&id, jeux),
        if avertissement.is_some() {
            "effacé"
        } else {
            "envoyé à la corbeille"
        }
    ));
    ui.add_space(4.0);
    ui.label(
        RichText::new(cible.display().to_string())
            .color(p.accent)
            .strong(),
    );
    ui.add_space(4.0);
    match avertissement {
        Some(texte) => ui.label(RichText::new(texte).color(p.danger).strong()),
        None => ui.label(
            RichText::new("Vous pourrez le restaurer depuis la corbeille de Windows.")
                .color(p.fg_muted),
        ),
    };
    annoncer_pertes(ui, &id, jeux);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(
                    RichText::new(if avertissement.is_some() {
                        "Effacer définitivement"
                    } else {
                        "Mettre à la corbeille"
                    })
                    .color(theme::texte_sur(p.danger)),
                )
                .fill(p.danger),
            )
            .clicked()
        {
            issue.action = Some(Box::new(move |app, ctx| app.supprimer(id, cible, ctx)));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_suppression_refusee(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: &mut u64,
    raison: &str,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    ui.heading("Suppression impossible");
    ui.label(format!(
        "Par sécurité, le dossier de «\u{a0}{}\u{a0}» ne sera pas supprimé\u{a0}:",
        nom(&id, jeux)
    ));
    ui.label(RichText::new(raison).color(p.danger));
    ui.label(
        RichText::new("Vous pouvez le supprimer vous-même depuis l'Explorateur.").color(p.fg_muted),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Ouvrir l'emplacement").clicked() {
            issue.action = Some(Box::new(move |app, ctx| {
                app.executer(Action::OuvrirEmplacement(id), ctx)
            }));
        }
        if ui.button("Retirer seulement du launcher").clicked() {
            issue.action = Some(Box::new(move |app, _| app.retirer(id)));
        }
        if ui.button("Fermer").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_deja_lance(ui: &mut egui::Ui, bibliotheque: &Config, id: u64, issue: &mut Issue) {
    let p = theme::p();
    ui.heading("Jeu déjà lancé");
    ui.label(format!(
        "«\u{a0}{}\u{a0}» tourne déjà. Le lancer de nouveau ouvrirait une seconde copie.",
        nom(&id, &bibliotheque.jeux)
    ));
    ui.label(RichText::new("Le temps de jeu continue d'être compté.").color(p.fg_muted));
    ui.add_space(theme::ESPACE_M);
    ui.horizontal(|ui| {
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
        if ui.button("Lancer quand même").clicked() {
            issue.action = Some(Box::new(move |app, ctx| app.lancer_sans_demander(id, ctx)));
        }
    });
}

fn dialogue_voisins(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    voisins: &[(u64, std::path::PathBuf)],
    issue: &mut Issue,
) {
    let p = theme::p();
    ui.heading("D'autres jeux ont bougé");
    ui.label(format!(
        "{} aussi au nouvel endroit\u{a0}:",
        crate::texte::compte(
            voisins.len(),
            "autre jeu se trouve",
            "autres jeux se trouvent"
        )
    ));
    for (id, _) in voisins.iter().take(theme::VOISINS_AFFICHES) {
        ui.label(RichText::new(format!("• {}", nom(id, &bibliotheque.jeux))).color(p.fg_muted));
    }
    if voisins.len() > theme::VOISINS_AFFICHES {
        let reste = voisins.len() - theme::VOISINS_AFFICHES;
        ui.label(RichText::new(format!("… et {reste} de plus")).color(p.fg_muted));
    }
    ui.add_space(theme::ESPACE_M);
    ui.horizontal(|ui| {
        let reparer = egui::Button::new(
            RichText::new(format!("Les réparer ({})", voisins.len())).color(p.sur_accent()),
        )
        .fill(p.accent);
        if ui.add(reparer).clicked() {
            let voisins = voisins.to_vec();
            issue.action = Some(Box::new(move |app, _| app.reparer_voisins(voisins)));
        }
        if ui.button("Non merci").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_introuvable(ui: &mut egui::Ui, bibliotheque: &Config, id: &mut u64, issue: &mut Issue) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    ui.heading("Jeu introuvable");
    ui.label(format!(
        "L'exécutable de «\u{a0}{}\u{a0}» n'existe plus\u{a0}:",
        nom(&id, jeux)
    ));
    if let Some(j) = jeux.iter().find(|j| j.id == id) {
        ui.label(RichText::new(j.exe.display().to_string()).color(p.fg_muted));
    }
    ui.add_space(theme::ESPACE_S);
    ui.label("S'il a été déplacé, indiquez son nouvel emplacement. Sinon, retirez-le du launcher.");
    ui.add_space(theme::ESPACE_M);
    ui.horizontal(|ui| {
        let localiser =
            egui::Button::new(RichText::new("Localiser l'exécutable…").color(p.sur_accent()))
                .fill(p.accent);
        if ui.add(localiser).clicked() {
            issue.action = Some(Box::new(move |app, _| app.choisir_autre_exe(id)));
        }
        if ui.button("Retirer du launcher").clicked() {
            issue.action = Some(Box::new(move |app, _| app.retirer(id)));
        }
        if ui
            .button("Plus tard")
            .on_hover_text("Ne plus demander pendant cette session")
            .clicked()
        {
            issue.action = Some(Box::new(|app, _| app.reporter_introuvables()));
        }
    });
}

fn dialogue_retirer_introuvables(ui: &mut egui::Ui, noms: &[String], issue: &mut Issue) {
    let p = theme::p();
    ui.heading("Retirer les jeux introuvables");
    ui.label(format!(
        "{} de la bibliothèque\u{a0}:",
        crate::texte::compte(noms.len(), "jeu sera retiré", "jeux seront retirés")
    ));
    egui::ScrollArea::vertical()
        .max_height(200.0)
        .show(ui, |ui| {
            for n in noms.iter() {
                ui.label(RichText::new(format!("•  {n}")).color(p.fg_muted));
            }
        });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Retirer").clicked() {
            issue.action = Some(Box::new(|app, _| app.retirer_introuvables()));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_arguments(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: &mut u64,
    texte: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    ui.heading("Arguments de lancement");
    ui.label(
        RichText::new(format!(
            "Pour «\u{a0}{}\u{a0}» (ex. -windowed -nointro)",
            nom(&id, jeux)
        ))
        .color(p.fg_muted),
    );
    let r = ui.add(egui::TextEdit::singleline(texte).desired_width(theme::LARGEUR_CHAMP_LONG));
    let entree = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Enregistrer").clicked() || entree {
            let t = texte.clone();
            issue.action = Some(Box::new(move |app, _| {
                app.bib.definir_arguments(id, &t);
                app.sauver();
            }));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_temps(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: u64,
    texte: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    ui.heading("Temps de jeu");
    ui.label(
        RichText::new(format!(
            "Temps total de «\u{a0}{}\u{a0}», si une partie a été mal comptée",
            nom(&id, &bibliotheque.jeux)
        ))
        .color(p.fg_muted),
    );
    let r = ui.add(egui::TextEdit::singleline(texte).desired_width(theme::LARGEUR_CHAMP_LONG));
    let compris = stats::lire_duree(texte).is_some();
    let aide = RichText::new(format!("Écrivez {EXEMPLES_DUREE}"));
    ui.label(aide.color(if compris { p.fg_muted } else { p.danger }));
    let entree = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let enregistrer = ui.add_enabled(compris, egui::Button::new("Enregistrer"));
        if enregistrer.clicked() || (entree && compris) {
            let t = texte.clone();
            issue.action = Some(Box::new(move |app, _| {
                app.corriger_temps(id, &t);
            }));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_tags(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: &mut u64,
    saisie: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    let Some(jeu) = jeux.iter().find(|j| j.id == id) else {
        issue.fermer = true;
        return;
    };
    ui.heading("Collections");
    ui.label(RichText::new(format!("Pour «\u{a0}{}\u{a0}»", jeu.nom)).color(p.fg_muted));
    ui.add_space(6.0);

    ui.label(RichText::new("Collections du jeu").strong());
    if jeu.tags.is_empty() {
        ui.label(
            RichText::new("Dans aucune collection pour l'instant.")
                .italics()
                .color(p.fg_muted),
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for t in &jeu.tags {
            if puce(ui, &format!("{t}  ×"), true)
                .on_hover_text("Retirer de cette collection")
                .clicked()
            {
                let t = t.clone();
                issue.modification = Some(Box::new(move |app, _| app.retirer_tag(id, &t)));
            }
        }
    });

    ui.add_space(8.0);
    if let Some(t) = nouvelle_collection(ui, saisie) {
        issue.modification = Some(Box::new(move |app, _| app.ajouter_tag(id, &t)));
    }

    let tous_tags = bibliotheque.tags();
    let autres: Vec<&String> = tous_tags
        .iter()
        .map(|(t, _)| t)
        .filter(|t| !jeu.a_tag(t))
        .collect();
    if !autres.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("Collections existantes").strong());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for t in autres {
                if puce(ui, &format!("+ {t}"), false).clicked() {
                    let t = t.clone();
                    issue.modification = Some(Box::new(move |app, _| app.ajouter_tag(id, &t)));
                }
            }
        });
    }
    ui.add_space(12.0);
    if ui.button("Terminé").clicked() {
        issue.fermer = true;
    }
}

fn dialogue_remplacer_images(
    ui: &mut egui::Ui,
    id_sgdb: u64,
    definies: &[Genre],
    manquantes: &[Genre],
    issue: &mut Issue,
) {
    let p = theme::p();
    ui.heading("Remplacer les images");
    ui.label(format!(
        "Remplacer {} de ce jeu\u{a0}?",
        visuels::nommer_images(definies)
    ));
    let sort = format!("{}.", visuels::sort_des_images(definies));
    ui.label(RichText::new(sort).color(p.fg_muted));
    ui.add_space(theme::ESPACE_M);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Remplacer").clicked() {
            let genres = visuels::IMAGES_D_UN_JEU.to_vec();
            issue.action = Some(Box::new(move |app, ctx| {
                app.lancer_telechargement(id_sgdb, genres, ctx);
            }));
        }
        if !manquantes.is_empty()
            && ui
                .button(format!(
                    "Ajouter seulement {}",
                    visuels::nommer_images(manquantes)
                ))
                .clicked()
        {
            let genres = manquantes.to_vec();
            issue.action = Some(Box::new(move |app, ctx| {
                app.lancer_telechargement(id_sgdb, genres, ctx);
            }));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_notes(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: &mut u64,
    statut: &mut Statut,
    texte: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let id = *id;
    ui.heading("Statut et notes");
    ui.label(RichText::new(format!("Pour «\u{a0}{}\u{a0}»", nom(&id, jeux))).color(p.fg_muted));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for s in Statut::TOUS {
            if puce(ui, s.libelle(), *statut == s).clicked() {
                *statut = s;
            }
        }
    });
    ui.add_space(8.0);
    ui.add(
        egui::TextEdit::multiline(texte)
            .hint_text("Vos notes\u{a0}: codes, mods, où vous en êtes…")
            .desired_width(theme::LARGEUR_CHAMP_LONG)
            .desired_rows(6),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Enregistrer").clicked() {
            let (s, t) = (*statut, texte.clone());
            issue.action = Some(Box::new(move |app, _| app.enregistrer_notes(id, s, &t)));
        }
        if ui
            .button("Annuler")
            .on_hover_text("Ferme sans enregistrer")
            .clicked()
        {
            // Une action ferme la boîte sans passer par `fermer_dialogue`, qui
            // enregistrerait.
            issue.action = Some(Box::new(|_, _| {}));
        }
    });
}

fn dialogue_renommer_tag(
    ui: &mut egui::Ui,
    ancien: &mut String,
    texte: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    ui.heading("Renommer la collection");
    ui.label(
        RichText::new(format!(
            "«\u{a0}{ancien}\u{a0}» sera renommé sur tous les jeux."
        ))
        .color(p.fg_muted),
    );
    let r = ui.add(egui::TextEdit::singleline(texte).desired_width(theme::LARGEUR_CHAMP_COURT));
    let entree = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if (ui.button("Renommer").clicked() || entree) && !texte.trim().is_empty() {
            let (a, n) = (ancien.clone(), texte.trim().to_string());
            issue.action = Some(Box::new(move |app, _| app.renommer_tag_partout(&a, &n)));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_supprimer_tag(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    tag: &mut String,
    issue: &mut Issue,
) {
    let p = theme::p();
    let jeux = &bibliotheque.jeux;
    let n = jeux.iter().filter(|j| j.a_tag(tag)).count();
    ui.heading("Supprimer la collection");
    ui.label(format!(
        "Retirer la collection «\u{a0}{tag}\u{a0}» de {}\u{a0}?",
        crate::texte::nb_jeux(n)
    ));
    ui.label(RichText::new("Les jeux eux-mêmes ne sont pas touchés.").color(p.fg_muted));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Supprimer la collection").clicked() {
            let t = tag.clone();
            issue.action = Some(Box::new(move |app, _| app.supprimer_tag_partout(&t)));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

fn dialogue_restaurer(ui: &mut egui::Ui, info: &mut InfoSauvegarde, issue: &mut Issue) {
    let p = theme::p();
    ui.heading("Restaurer une sauvegarde");
    ui.label(format!(
        "Remplacer la bibliothèque et les paramètres actuels par la sauvegarde du {}\u{a0}?",
        sauvegarde::libelle_date(info.date)
    ));
    if let Some(n) = info.nb_jeux {
        ui.label(
            RichText::new(format!("Elle contient {}.", crate::texte::nb_jeux(n))).color(p.fg_muted),
        );
    }
    ui.label(
        RichText::new(
            "Une copie de l'état actuel est faite avant, vous pourrez revenir en arrière.",
        )
        .color(p.fg_muted),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Restaurer").clicked() {
            let chemin = info.chemin.clone();
            issue.action = Some(Box::new(move |app, ctx| {
                app.restaurer_sauvegarde(&chemin, ctx)
            }));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}

/// Nombre de jeux à risque détaillés dans la boîte d'import.
pub(super) const RISQUES_AFFICHES: usize = 5;

/// Annonce ce que deviennent les images à l'import.
pub(super) fn sort_des_images_importees(livrees: bool) -> &'static str {
    if livrees {
        "Les icônes, jaquettes et bannières de ce dossier seront copiées."
    } else {
        "Ce fichier est seul\u{a0}: ni icônes choisies, ni jaquettes, ni bannières."
    }
}

fn dialogue_importer(
    ui: &mut egui::Ui,
    config: &mut Box<Config>,
    fichier: &mut String,
    nouveaux: usize,
    images: &Option<PathBuf>,
    issue: &mut Issue,
) {
    let p = theme::p();
    let n = config.jeux.len();
    ui.heading("Importer une bibliothèque");
    ui.label(format!(
        "«\u{a0}{fichier}\u{a0}» contient {}, dont {nouveaux} {} de votre bibliothèque.",
        crate::texte::nb_jeux(n),
        crate::texte::mot(nouveaux, "absent", "absents")
    ));
    ui.label(RichText::new(sort_des_images_importees(images.is_some())).color(p.fg_muted));
    let risques = verif_import::jeux_a_risque(config);
    if !risques.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "Attention\u{a0}: {} {} un interpréteur de commandes ou {} des arguments. {}",
                crate::texte::nb_jeux(risques.len()),
                crate::texte::mot(risques.len(), "lance", "lancent"),
                crate::texte::mot(risques.len(), "passe", "passent"),
                if risques.len() == 1 {
                    "Vérifiez-le dans sa fiche avant de le lancer."
                } else {
                    "Vérifiez-les dans leur fiche avant de les lancer."
                }
            ))
            .color(p.danger),
        );
        for r in risques.iter().take(RISQUES_AFFICHES) {
            ui.label(RichText::new(format!("• {}\u{a0}: {}", r.nom, r.motif)).color(p.fg_muted));
        }
        if risques.len() > RISQUES_AFFICHES {
            ui.label(
                RichText::new(format!(
                    "… et {} autre(s).",
                    risques.len() - RISQUES_AFFICHES
                ))
                .color(p.fg_muted),
            );
        }
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                nouveaux > 0,
                egui::Button::new(
                    RichText::new(if nouveaux == 1 {
                        "Ajouter le jeu manquant".to_string()
                    } else {
                        format!("Ajouter les {nouveaux} jeux manquants")
                    })
                    .color(p.sur_accent()),
                )
                .fill(p.accent),
            )
            .clicked()
        {
            let (c, images) = ((**config).clone(), images.clone());
            issue.action = Some(Box::new(move |app, ctx| {
                app.lancer_import(c, images, ModeImport::Fusion, ctx);
            }));
        }
        if ui
            .button("Tout remplacer (bibliothèque et paramètres)")
            .clicked()
        {
            let (c, images) = ((**config).clone(), images.clone());
            issue.action = Some(Box::new(move |app, ctx| {
                app.lancer_import(c, images, ModeImport::Remplacement, ctx);
            }));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}
