//! Boîtes de dialogue de la fiche d'un jeu : tags, notes, images à remplacer.

use super::dialogues::{Issue, nom};
use super::*;

pub(super) fn dialogue_tags(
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

pub(super) fn dialogue_remplacer_images(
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

pub(super) fn dialogue_notes(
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

pub(super) fn dialogue_renommer_tag(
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

pub(super) fn dialogue_supprimer_tag(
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

/// Champs de la boîte « Informations » : année, genre, éditeur, description.
pub(super) fn dialogue_infos(
    ui: &mut egui::Ui,
    bibliotheque: &Config,
    id: u64,
    champs: [&mut String; 4],
    issue: &mut Issue,
) {
    let p = theme::p();
    ui.heading("Informations du jeu");
    ui.label(
        RichText::new(format!(
            "Pour «\u{a0}{}\u{a0}», saisies à la main",
            nom(&id, &bibliotheque.jeux)
        ))
        .color(p.fg_muted),
    );
    ui.add_space(6.0);
    let [annee, genre, editeur, description] = champs;
    egui::Grid::new("infos_du_jeu")
        .num_columns(2)
        .show(ui, |ui| {
            for (champ, texte) in [
                (ChampInfo::Annee, &mut *annee),
                (ChampInfo::Genre, &mut *genre),
                (ChampInfo::Editeur, &mut *editeur),
            ] {
                ui.label(champ.libelle());
                ui.add(egui::TextEdit::singleline(texte).desired_width(theme::LARGEUR_CHAMP_COURT));
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::multiline(description)
            .hint_text("Description")
            .desired_width(theme::LARGEUR_CHAMP_LONG)
            .desired_rows(4),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Enregistrer").clicked() {
            let saisie = [
                annee.clone(),
                genre.clone(),
                editeur.clone(),
                description.clone(),
            ];
            issue.action = Some(Box::new(move |app, _| app.valider_infos(id, saisie)));
        }
        if ui.button("Annuler").clicked() {
            issue.fermer = true;
        }
    });
}
