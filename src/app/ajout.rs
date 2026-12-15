//! Ajout de jeux : exécutables choisis ou déposés, scan d'un dossier et revue des jeux trouvés.

use super::*;

impl App {
    pub(super) fn ajouter_exes(&mut self, exes: Vec<PathBuf>) {
        let bilan = self.bib.ajouter_exes(exes);
        match bilan.nombre {
            0 => self.notifier("Ce jeu est déjà dans la bibliothèque."),
            1 => {
                self.sauver();
                self.notifier(format!(
                    "«\u{a0}{}\u{a0}» ajouté. Clic droit pour le renommer.",
                    bilan.dernier_nom
                ));
            }
            n => {
                self.sauver();
                self.notifier(format!(
                    "{} {}.",
                    crate::texte::compte(n, "jeu", "jeux"),
                    crate::texte::mot(n, "ajouté", "ajoutés")
                ));
            }
        }
    }

    pub(super) fn choisir_exe(&mut self) {
        if let Some(fichiers) = rfd::FileDialog::new()
            .set_title("Sélectionnez le ou les exécutables")
            .add_filter("Exécutables", &["exe"])
            .pick_files()
        {
            self.ajouter_exes(fichiers);
        }
    }

    pub(super) fn choisir_dossier_scan(&mut self, ctx: &egui::Context) {
        let mut dialogue = rfd::FileDialog::new()
            .set_title("Dossier contenant vos jeux (un sous-dossier par jeu)");
        if let Some(d) = &self.bib.config.dernier_dossier_scan {
            dialogue = dialogue.set_directory(d);
        }
        if let Some(dossier) = dialogue.pick_folder() {
            self.lancer_scan(dossier, ctx);
        }
    }

    pub(super) fn lancer_scan(&mut self, dossier: PathBuf, ctx: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        self.bib.config.dernier_dossier_scan = Some(dossier.clone());
        self.sauver();

        let existants = self.bib.cles_exes();
        let (tx, rx) = channel();
        let annule = Arc::new(AtomicBool::new(false));
        let annule_thread = Arc::clone(&annule);
        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let ctx_prog = ctx.clone();
            let resultat = scan::scanner(
                &dossier,
                |p| existants.contains(&cle_chemin(p)),
                |fait, total, nom| {
                    let _ = tx_prog.send(MsgScan::Progression {
                        fait,
                        total,
                        nom: nom.to_string(),
                    });
                    ctx_prog.request_repaint();
                },
                &annule_thread,
            );
            let _ = tx.send(MsgScan::Fini(resultat));
            ctx.request_repaint();
        });

        self.scan = Some(ScanEnCours {
            reception: rx,
            annule,
            fait: 0,
            total: 0,
            nom: String::new(),
        });
    }

    pub(super) fn suivre_scan(&mut self) {
        let Some(scan) = &mut self.scan else { return };
        let mut fini = None;
        while let Ok(msg) = scan.reception.try_recv() {
            match msg {
                MsgScan::Progression { fait, total, nom } => {
                    scan.fait = fait;
                    scan.total = total;
                    scan.nom = nom;
                }
                MsgScan::Fini(c) => fini = Some(c),
            }
        }
        if let Some(candidats) = fini {
            let annule = scan.annule.load(Ordering::Relaxed);
            self.scan = None;
            if annule {
                self.notifier("Scan annulé.");
            } else if candidats.is_empty() {
                self.notifier("Aucun jeu trouvé dans ce dossier.");
            } else if candidats.iter().all(|c| c.doublon) {
                self.notifier("Tous les jeux de ce dossier sont déjà dans la bibliothèque.");
            } else {
                self.revue = Some(Revue { candidats });
            }
        }
    }

    /// Importe les jeux cochés, puis récupère d'elle-même jaquette et
    /// bannière des nouveaux venus si une clé SteamGridDB est enregistrée.
    pub(super) fn importer_revue(&mut self, candidats: Vec<Candidat>, ctx: &egui::Context) {
        let ajoutes = self.bib.importer_candidats(candidats);
        self.sauver();
        let images = self.completer_images_de(&ajoutes, ctx);
        let bilan = match ajoutes.len() {
            0 => "Aucun jeu importé.".to_string(),
            1 => "1 jeu importé.".to_string(),
            n => format!("{n} jeux importés."),
        };
        self.notifier(if images {
            format!("{bilan} Récupération des images…")
        } else {
            bilan
        });
    }

    pub(super) fn fenetre_scan(&mut self, ctx: &egui::Context) {
        let Some(scan) = &self.scan else { return };
        let p = theme::p();
        let annuler = egui::Modal::new(egui::Id::unique("scan")).show(ctx, |ui| {
            ui.set_width(theme::LARGEUR_PROGRESSION);
            ui.heading("Scan en cours…");
            ui.add_space(8.0);
            let progression = if scan.total > 0 {
                scan.fait as f32 / scan.total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(progression)
                    .show_percentage()
                    .fill(p.accent.linear_multiply(0.6)),
            );
            ui.label(RichText::new(&scan.nom).color(p.fg_muted));
            ui.add_space(8.0);
            ui.button("Annuler").clicked()
        });
        if annuler.inner {
            scan.annule.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn fenetre_revue(&mut self, ctx: &egui::Context) {
        let Some(revue) = &mut self.revue else { return };
        let p = theme::p();
        let mut fermer = false;
        let mut importer = false;

        egui::Modal::new(egui::Id::unique("revue")).show(ctx, |ui| {
            ui.set_width(720.0f32.min(ctx.content_rect().width() - 60.0));
            ui.heading("Jeux trouvés");
            ui.label(
                RichText::new(
                    "L'exécutable le plus probable de chaque jeu est pré-coché. \
                     Vous pouvez corriger les noms avant d'importer.",
                )
                .color(p.fg_muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Tout cocher").clicked() {
                    revue
                        .candidats
                        .iter_mut()
                        .for_each(|c| c.coche = !c.doublon);
                }
                if ui.button("Tout décocher").clicked() {
                    revue.candidats.iter_mut().for_each(|c| c.coche = false);
                }
                if ui.button("Uniquement les principaux").clicked() {
                    xmb::cocher_principaux(&mut revue.candidats);
                }
            });
            ui.separator();

            let hauteur = (ctx.content_rect().height() - 260.0).max(160.0);
            egui::ScrollArea::vertical()
                .max_height(hauteur)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut groupe_courant = String::new();
                    for (i, c) in revue.candidats.iter_mut().enumerate() {
                        if c.groupe != groupe_courant {
                            groupe_courant = c.groupe.clone();
                            ui.add_space(6.0);
                            ui.label(RichText::new(&c.groupe).strong().color(p.accent));
                        }
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_enabled(!c.doublon, egui::Checkbox::new(&mut c.coche, ""));
                                ui.add_enabled(
                                    c.coche,
                                    egui::TextEdit::singleline(&mut c.nom).desired_width(220.0),
                                );
                                let rel = c
                                    .exe
                                    .file_name()
                                    .map(|f| f.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                ui.label(RichText::new(rel).small().color(p.fg_muted))
                                    .on_hover_text(c.exe.display().to_string());
                                if c.doublon {
                                    ui.label(
                                        RichText::new("Déjà dans la bibliothèque")
                                            .small()
                                            .color(p.accent),
                                    );
                                }
                            });
                        });
                    }
                });

            ui.separator();
            let n = revue.candidats.iter().filter(|c| c.coche).count();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        n > 0,
                        egui::Button::new(
                            RichText::new(format!("Importer {}", crate::texte::nb_jeux(n)))
                                .color(p.sur_accent()),
                        )
                        .fill(p.accent),
                    )
                    .clicked()
                {
                    importer = true;
                }
                if ui.button("Annuler").clicked() {
                    fermer = true;
                }
            });
        });

        if importer {
            let candidats = self.revue.take().map(|r| r.candidats).unwrap_or_default();
            self.importer_revue(candidats, ctx);
        } else if fermer {
            self.revue = None;
        }
    }
}
