//! Boîtes de dialogue du mode bureau.

use super::*;

impl App {
    pub(super) fn fenetre_dialogue(&mut self, ctx: &egui::Context) {
        let Some(dialogue) = &mut self.dialogue else {
            return;
        };
        let p = theme::p();
        let mut fermer = false;
        let mut action: Option<ActionDialogue> = None;
        // Action appliquée sans fermer la boîte de dialogue (édition des tags).
        let mut modification: Option<ActionDialogue> = None;
        // Une commande « Retour » de la manette ferme la boîte de dialogue.
        if let Some(i) = self.commandes.iter().position(|c| *c == Commande::Retour) {
            self.commandes.remove(i);
            fermer = true;
        }

        let nom = |id: &u64, jeux: &[Jeu]| {
            jeux.iter()
                .find(|j| j.id == *id)
                .map(|j| j.nom.clone())
                .unwrap_or_default()
        };
        let tous_tags = self.bib.config.tags();
        let jeux = &self.bib.config.jeux;

        let reponse = egui::Modal::new(egui::Id::unique("dialogue")).show(ctx, |ui| {
            ui.set_max_width(480.0);
            match dialogue {
                Dialogue::Retirer(id) => {
                    let id = *id;
                    ui.heading("Retirer du launcher");
                    ui.label(format!(
                        "Retirer « {} » de la bibliothèque ?",
                        nom(&id, jeux)
                    ));
                    ui.label(
                        RichText::new("Le jeu reste installé sur votre ordinateur.")
                            .color(p.fg_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Retirer").clicked() {
                            action = Some(Box::new(move |app, _| app.retirer(id)));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Supprimer { id, cible } => {
                    let (id, cible) = (*id, cible.clone());
                    ui.heading(RichText::new("Supprimer le jeu du disque").color(p.danger));
                    ui.label(format!(
                        "Le dossier suivant de « {} » va être envoyé à la corbeille :",
                        nom(&id, jeux)
                    ));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(cible.display().to_string())
                            .color(p.accent)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Vous pourrez le restaurer depuis la corbeille de Windows.")
                            .color(p.fg_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Mettre à la corbeille")
                                        .color(theme::texte_sur(p.danger)),
                                )
                                .fill(p.danger),
                            )
                            .clicked()
                        {
                            action = Some(Box::new(move |app, ctx| app.supprimer(id, cible, ctx)));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::SuppressionRefusee { id, raison } => {
                    let id = *id;
                    ui.heading("Suppression impossible");
                    ui.label(format!(
                        "Par sécurité, le dossier de « {} » ne sera pas supprimé :",
                        nom(&id, jeux)
                    ));
                    ui.label(RichText::new(raison.as_str()).color(p.danger));
                    ui.label(
                        RichText::new("Vous pouvez le supprimer vous-même depuis l'Explorateur.")
                            .color(p.fg_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Ouvrir l'emplacement").clicked() {
                            action = Some(Box::new(move |app, ctx| {
                                app.executer(Action::OuvrirEmplacement(id), ctx)
                            }));
                        }
                        if ui.button("Retirer seulement du launcher").clicked() {
                            action = Some(Box::new(move |app, _| app.retirer(id)));
                        }
                        if ui.button("Fermer").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Introuvable(id) => {
                    let id = *id;
                    ui.heading("Jeu introuvable");
                    ui.label(format!(
                        "L'exécutable de « {} » n'existe plus :",
                        nom(&id, jeux)
                    ));
                    if let Some(j) = jeux.iter().find(|j| j.id == id) {
                        ui.label(RichText::new(j.exe.display().to_string()).color(p.fg_muted));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Retirer du launcher").clicked() {
                            action = Some(Box::new(move |app, _| app.retirer(id)));
                        }
                        if ui.button("Localiser l'exécutable…").clicked() {
                            action = Some(Box::new(move |app, _| app.relocaliser(id)));
                        }
                        if ui.button("Fermer").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::RetirerIntrouvables => {
                    ui.heading("Retirer les jeux introuvables");
                    let noms: Vec<String> = jeux
                        .iter()
                        .filter(|j| !j.exe.is_file())
                        .map(|j| j.nom.clone())
                        .collect();
                    ui.label(format!(
                        "{} jeu(x) seront retirés de la bibliothèque :",
                        noms.len()
                    ));
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for n in &noms {
                                ui.label(RichText::new(format!("•  {n}")).color(p.fg_muted));
                            }
                        });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Retirer").clicked() {
                            action = Some(Box::new(|app, _| {
                                for id in app.bib.ids_introuvables() {
                                    app.retirer(id);
                                }
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Arguments { id, texte } => {
                    let id = *id;
                    ui.heading("Arguments de lancement");
                    ui.label(
                        RichText::new(format!(
                            "Pour « {} » (ex. -windowed -nointro)",
                            nom(&id, jeux)
                        ))
                        .color(p.fg_muted),
                    );
                    let r = ui.add(egui::TextEdit::singleline(texte).desired_width(440.0));
                    let entree = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Enregistrer").clicked() || entree {
                            let t = texte.clone();
                            action = Some(Box::new(move |app, _| {
                                app.bib.definir_arguments(id, &t);
                                app.sauver();
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Tags { id, saisie } => {
                    let id = *id;
                    let Some(jeu) = jeux.iter().find(|j| j.id == id) else {
                        fermer = true;
                        return;
                    };
                    ui.heading("Tags");
                    ui.label(RichText::new(format!("Pour « {} »", jeu.nom)).color(p.fg_muted));
                    ui.add_space(6.0);

                    ui.label(RichText::new("Tags du jeu").strong());
                    if jeu.tags.is_empty() {
                        ui.label(RichText::new("Aucun tag pour l'instant.").italics().color(p.fg_muted));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for t in &jeu.tags {
                            if puce(ui, &format!("{t}  ×"), true)
                                .on_hover_text("Retirer ce tag")
                                .clicked()
                            {
                                let t = t.clone();
                                modification = Some(Box::new(move |app, _| {
                                    if let Some(j) = app.bib.config.jeu_mut(id) {
                                        j.retirer_tag(&t);
                                    }
                                    app.sauver();
                                }));
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Nouveau tag").strong());
                    let mut ajouter = false;
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(saisie)
                                .hint_text("Coop, Rétro, À finir…")
                                .desired_width(280.0),
                        );
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            ajouter = true;
                            r.request_focus();
                        }
                        if ui.add_enabled(!saisie.trim().is_empty(), egui::Button::new("Ajouter")).clicked() {
                            ajouter = true;
                        }
                    });
                    if ajouter && !saisie.trim().is_empty() {
                        let t = std::mem::take(saisie);
                        modification = Some(Box::new(move |app, _| {
                            if let Some(j) = app.bib.config.jeu_mut(id) {
                                j.ajouter_tag(&t);
                            }
                            app.sauver();
                        }));
                    }

                    let autres: Vec<&String> = tous_tags
                        .iter()
                        .map(|(t, _)| t)
                        .filter(|t| !jeu.a_tag(t))
                        .collect();
                    if !autres.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Tags existants").strong());
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            for t in autres {
                                if puce(ui, &format!("+ {t}"), false).clicked() {
                                    let t = t.clone();
                                    modification = Some(Box::new(move |app, _| {
                                        if let Some(j) = app.bib.config.jeu_mut(id) {
                                            j.ajouter_tag(&t);
                                        }
                                        app.sauver();
                                    }));
                                }
                            }
                        });
                    }
                    ui.add_space(12.0);
                    if ui.button("Terminé").clicked() {
                        fermer = true;
                    }
                }
                Dialogue::Notes { id, statut, texte } => {
                    let id = *id;
                    ui.heading("Statut et notes");
                    ui.label(RichText::new(format!("Pour « {} »", nom(&id, jeux))).color(p.fg_muted));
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
                            .hint_text("Vos notes : codes, mods, où vous en êtes…")
                            .desired_width(440.0)
                            .desired_rows(6),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Enregistrer").clicked() {
                            let (s, t) = (*statut, texte.clone());
                            action = Some(Box::new(move |app, _| {
                                app.bib.definir_statut(id, s);
                                app.bib.definir_notes(id, &t);
                                app.sauver();
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::RenommerTag { ancien, texte } => {
                    ui.heading("Renommer le tag");
                    ui.label(
                        RichText::new(format!("« {ancien} » sera renommé sur tous les jeux."))
                            .color(p.fg_muted),
                    );
                    let r = ui.add(egui::TextEdit::singleline(texte).desired_width(300.0));
                    let entree = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if (ui.button("Renommer").clicked() || entree) && !texte.trim().is_empty() {
                            let (a, n) = (ancien.clone(), texte.trim().to_string());
                            action = Some(Box::new(move |app, _| {
                                if app.section == Section::Collection(a.clone()) {
                                    app.section = Section::Collection(n.clone());
                                }
                                app.bib.config.renommer_tag(&a, &n);
                                app.sauver();
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::SupprimerTag(tag) => {
                    let n = jeux.iter().filter(|j| j.a_tag(tag)).count();
                    ui.heading("Supprimer le tag");
                    ui.label(format!("Retirer le tag « {tag} » de {n} jeu(x) ?"));
                    ui.label(RichText::new("Les jeux eux-mêmes ne sont pas touchés.").color(p.fg_muted));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Supprimer le tag").clicked() {
                            let t = tag.clone();
                            action = Some(Box::new(move |app, _| {
                                app.bib.config.supprimer_tag(&t);
                                app.sauver();
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Restaurer(info) => {
                    ui.heading("Restaurer une sauvegarde");
                    ui.label(format!(
                        "Remplacer la bibliothèque et les réglages actuels par la sauvegarde du {} ?",
                        sauvegarde::libelle_date(info.date)
                    ));
                    if let Some(n) = info.nb_jeux {
                        ui.label(RichText::new(format!("Elle contient {n} jeu(x).")).color(p.fg_muted));
                    }
                    ui.label(
                        RichText::new("Une copie de l'état actuel est faite avant, vous pourrez revenir en arrière.")
                            .color(p.fg_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Restaurer").clicked() {
                            let chemin = info.chemin.clone();
                            action = Some(Box::new(move |app, ctx| match sauvegarde::lire(&chemin) {
                                Ok(c) => {
                                    app.remplacer_config(c, ctx);
                                    app.notifier("Sauvegarde restaurée.");
                                }
                                Err(e) => app.notifier_erreur(e),
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
                Dialogue::Importer { config, fichier } => {
                    let n = config.jeux.len();
                    let nouveaux = config
                        .jeux
                        .iter()
                        .filter(|j| !jeux.iter().any(|k| cle_chemin(&k.exe) == cle_chemin(&j.exe)))
                        .count();
                    ui.heading("Importer une bibliothèque");
                    ui.label(format!("« {fichier} » contient {n} jeu(x), dont {nouveaux} absent(s) de votre bibliothèque."));
                    ui.label(
                        RichText::new("Les icônes personnalisées ne font pas partie de l'export.")
                            .color(p.fg_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                nouveaux > 0,
                                egui::Button::new(
                                    RichText::new(format!("Ajouter les {nouveaux} jeu(x) manquant(s)"))
                                        .color(p.sur_accent()),
                                )
                                .fill(p.accent),
                            )
                            .clicked()
                        {
                            let c = (**config).clone();
                            action = Some(Box::new(move |app, _| {
                                let n = app.bib.config.fusionner(c);
                                app.sauver();
                                app.bib.verifier_manquants();
                                app.notifier(format!("{n} jeu(x) importé(s)."));
                            }));
                        }
                        if ui.button("Tout remplacer (bibliothèque et réglages)").clicked() {
                            let c = (**config).clone();
                            action = Some(Box::new(move |app, ctx| {
                                app.remplacer_config(c, ctx);
                                app.notifier("Bibliothèque importée.");
                            }));
                        }
                        if ui.button("Annuler").clicked() {
                            fermer = true;
                        }
                    });
                }
            }
        });

        if reponse.should_close() {
            fermer = true;
        }
        if let Some(m) = modification {
            m(self, ctx);
        }
        if let Some(a) = action {
            self.dialogue = None;
            a(self, ctx);
        } else if fermer {
            self.dialogue = None;
        }
    }
}
