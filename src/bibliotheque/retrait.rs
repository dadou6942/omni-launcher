//! Retrait d'un jeu, annulable : ses images restent sur le disque jusqu'à ce
//! que le retrait soit oublié.

use super::*;

/// Jeu retiré de la bibliothèque, avec la place qu'il y occupait.
#[derive(Debug)]
pub struct Retrait {
    jeu: Jeu,
    position: usize,
}

impl Retrait {
    pub fn nom(&self) -> &str {
        &self.jeu.nom
    }
}

impl Bibliotheque {
    /// Retire un jeu de la bibliothèque, sans toucher à ses images.
    pub fn retirer(&mut self, id: u64) -> Option<Retrait> {
        let position = self.config.jeux.iter().position(|j| j.id == id)?;
        let jeu = self.config.jeux.remove(position);
        self.manquants.remove(&id);
        // Un jeu retiré ne revient pas coché au prochain scan : il est rangé
        // avec les fichiers écartés, que la revue montre décochés.
        if !self.est_ecarte(&jeu.exe) {
            self.config.fichiers_ecartes.push(jeu.exe.clone());
        }
        Some(Retrait { jeu, position })
    }

    /// Remet à leur place des jeux retirés, donnés dans l'ordre des retraits.
    /// Un jeu ajouté de nouveau entre-temps est laissé tel quel. Renvoie le
    /// nombre de jeux remis.
    pub fn remettre(&mut self, retraits: Vec<Retrait>) -> usize {
        let avant = self.config.jeux.len();
        let mut doublons = Vec::new();
        // À rebours : chaque position vaut pour la liste d'avant ce retrait.
        for retrait in retraits.into_iter().rev() {
            if self.config.contient_exe(&retrait.jeu.exe) {
                doublons.push(retrait);
                continue;
            }
            let position = retrait.position.min(self.config.jeux.len());
            self.reprendre_ecarte(&retrait.jeu.exe);
            self.config.jeux.insert(position, retrait.jeu);
        }
        self.oublier_retraits(doublons);
        self.verifier_manquants();
        self.config.jeux.len() - avant
    }

    /// Rend des retraits définitifs : efface les images qu'aucun jeu de la
    /// bibliothèque n'utilise (une sauvegarde restaurée a pu les reprendre).
    pub fn oublier_retraits(&self, retraits: Vec<Retrait>) {
        let utilisees: HashSet<&String> = self
            .config
            .jeux
            .iter()
            .flat_map(|j| [&j.icone_perso, &j.jaquette, &j.banniere])
            .flatten()
            .collect();
        let effacer = |dossier: &Path, nom: &Option<String>| {
            if let Some(nom) = nom
                && !utilisees.contains(nom)
            {
                journal::supprimer_fichier(&dossier.join(nom));
            }
        };
        for Retrait { jeu, .. } in retraits {
            effacer(&self.dossiers.icones, &jeu.icone_perso);
            effacer(&self.dossiers.jaquettes, &jeu.jaquette);
            effacer(&self.dossiers.jaquettes, &jeu.banniere);
        }
    }
}

/// Ce que la bibliothèque oublie avec un jeu, en une ligne ; `None` quand il
/// n'a ni temps de jeu ni réglage à perdre.
pub fn resume_pertes(jeu: &Jeu) -> Option<String> {
    let images = [&jeu.icone_perso, &jeu.jaquette, &jeu.banniere];
    let pertes: Vec<String> = [
        (jeu.temps_jeu > 0).then(|| format!("{} de jeu", crate::stats::duree(jeu.temps_jeu))),
        (!jeu.notes.is_empty()).then(|| "les notes".to_string()),
        (!jeu.tags.is_empty())
            .then(|| crate::texte::compte(jeu.tags.len(), "collection", "collections")),
        (jeu.statut != Statut::Aucun).then(|| "le statut".to_string()),
        (!jeu.arguments.is_empty()).then(|| "les arguments".to_string()),
        images
            .iter()
            .any(|i| i.is_some())
            .then(|| "les images".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!pertes.is_empty()).then(|| pertes.join(", "))
}

#[cfg(test)]
mod tests {
    use super::super::tests::bib_test;
    use super::*;
    use std::fs;

    const JEUX: [(&str, Statut, bool, Option<u64>); 3] = [
        ("A", Statut::Aucun, false, None),
        ("B", Statut::Aucun, false, None),
        ("C", Statut::Aucun, false, None),
    ];

    fn noms(b: &Bibliotheque) -> Vec<&str> {
        b.config.jeux.iter().map(|j| j.nom.as_str()).collect()
    }

    #[test]
    fn les_images_ne_partent_qu_une_fois_le_retrait_oublie() {
        let mut b = bib_test("retrait_images", &JEUX);
        let image = b.dossiers.jaquettes.join("1_jaquette_1.png");
        fs::write(&image, "x").unwrap();
        b.changer_visuel(1, Genre::Jaquette, Some("1_jaquette_1.png".into()));
        let retrait = b.retirer(1).expect("jeu retiré");
        assert!(image.exists(), "annulable : l'image reste");
        assert!(b.retirer(1).is_none());
        b.oublier_retraits(vec![retrait]);
        assert!(!image.exists());
    }

    #[test]
    fn un_jeu_retire_n_est_plus_recoche_au_prochain_scan() {
        let mut b = bib_test("retrait_ecarte", &JEUX);
        let exe = b.jeu(1).unwrap().exe.clone();
        let retrait = b.retirer(1).unwrap();
        assert_eq!(b.config.fichiers_ecartes, vec![exe.clone()]);

        let candidat = Candidat {
            exe: exe.clone(),
            nom: "A".into(),
            cible_suppression: exe.parent().unwrap().to_path_buf(),
            coche: true,
            groupe: "A".into(),
            doublon: false,
            ignore: false,
        };
        let revu = b.reconnaitre_ecartes(vec![candidat]);
        assert!(!revu[0].coche && revu[0].ignore, "rangé parmi les ignorés");

        // Annuler le retrait n'écarte plus rien.
        b.remettre(vec![retrait]);
        assert!(b.config.fichiers_ecartes.is_empty());
    }

    #[test]
    fn ajouter_a_la_main_un_jeu_retire_le_reprend() {
        let mut b = bib_test("retrait_reajout", &JEUX);
        let exe = b.jeu(1).unwrap().exe.clone();
        let _ = b.retirer(1);
        b.ajouter_exes(vec![exe]);
        assert!(b.config.fichiers_ecartes.is_empty());
    }

    #[test]
    fn remettre_rend_chaque_jeu_a_sa_place() {
        let mut b = bib_test("retrait_place", &JEUX);
        let retraits: Vec<Retrait> = [1, 2].into_iter().filter_map(|id| b.retirer(id)).collect();
        assert_eq!(noms(&b), ["C"]);
        assert_eq!(b.remettre(retraits), 2);
        assert_eq!(noms(&b), ["A", "B", "C"]);
        assert!(b.manquants.contains(&1), "l'exe de test n'existe pas");
    }

    #[test]
    fn un_jeu_ajoute_de_nouveau_n_est_pas_double() {
        let mut b = bib_test("retrait_double", &JEUX);
        let exe = b.jeu(1).unwrap().exe.clone();
        let retrait = b.retirer(1).unwrap();
        b.ajouter_exes(vec![exe]);
        assert_eq!(b.remettre(vec![retrait]), 0);
        assert_eq!(b.config.jeux.len(), 3);
    }

    #[test]
    fn une_image_reprise_par_un_autre_jeu_n_est_pas_effacee() {
        let mut b = bib_test("retrait_reprise", &JEUX);
        let image = b.dossiers.jaquettes.join("partagee.png");
        fs::write(&image, "x").unwrap();
        b.changer_visuel(1, Genre::Jaquette, Some("partagee.png".into()));
        let retrait = b.retirer(1).unwrap();
        b.config.jeu_mut(2).unwrap().jaquette = Some("partagee.png".into());
        b.oublier_retraits(vec![retrait]);
        assert!(image.exists());
    }

    #[test]
    fn le_resume_des_pertes_ne_cite_que_ce_qui_existe() {
        let b = bib_test("retrait_pertes", &JEUX);
        let mut jeu = b.jeu(1).unwrap().clone();
        assert_eq!(resume_pertes(&jeu), None);
        jeu.temps_jeu = 7200;
        jeu.notes = "Chapitre 3".into();
        jeu.tags = vec!["Coop".into(), "Rétro".into()];
        jeu.jaquette = Some("a.png".into());
        assert_eq!(
            resume_pertes(&jeu).as_deref(),
            Some("2 h de jeu, les notes, 2 collections, les images")
        );
    }
}
