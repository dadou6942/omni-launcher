//! Ce que la bibliothèque retient d'un scan à l'autre : les exécutables que
//! l'utilisateur a laissés décochés.

use super::*;

impl Bibliotheque {
    /// Range à part les exécutables déjà écartés lors d'un import, pour qu'un
    /// nouveau scan ne les recoche pas. Les fichiers ignorés passent en dernier.
    pub fn reconnaitre_ecartes(&self, candidats: Vec<Candidat>) -> Vec<Candidat> {
        let ecartes: HashSet<String> = self
            .config
            .fichiers_ecartes
            .iter()
            .map(|p| cle_chemin(p))
            .collect();
        let (ignores, proposes): (Vec<_>, Vec<_>) = candidats
            .into_iter()
            .map(|c| {
                if c.doublon || c.ignore || !ecartes.contains(&cle_chemin(&c.exe)) {
                    return c;
                }
                Candidat {
                    coche: false,
                    ignore: true,
                    groupe: scan::GROUPE_IGNORES.into(),
                    ..c
                }
            })
            .partition(|c| c.ignore);
        proposes.into_iter().chain(ignores).collect()
    }

    /// Retient les choix d'une revue importée : ce qui est resté décoché ne sera
    /// plus proposé d'office, ce qui a été coché n'est plus écarté.
    pub fn retenir_choix(&mut self, candidats: &[Candidat]) {
        let choisis: HashSet<String> = candidats
            .iter()
            .filter(|c| c.coche)
            .map(|c| cle_chemin(&c.exe))
            .collect();
        self.config
            .fichiers_ecartes
            .retain(|p| !choisis.contains(&cle_chemin(p)));
        let decoches = candidats
            .iter()
            .filter(|c| !c.coche && !c.doublon && !c.ignore)
            .map(|c| c.exe.clone());
        self.config.fichiers_ecartes.extend(decoches);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::bib_test;
    use super::*;

    fn candidat(nom: &str, coche: bool) -> Candidat {
        Candidat {
            exe: PathBuf::from(format!("D:/Jeux/Hades/{nom}.exe")),
            nom: nom.into(),
            cible_suppression: PathBuf::from("D:/Jeux/Hades"),
            coche,
            groupe: "Hades".into(),
            doublon: false,
            ignore: false,
        }
    }

    fn etats(candidats: &[Candidat]) -> Vec<(&str, bool, bool)> {
        candidats
            .iter()
            .map(|c| (c.nom.as_str(), c.coche, c.ignore))
            .collect()
    }

    #[test]
    fn un_executable_ecarte_n_est_plus_recoche() {
        let mut b = bib_test("ecartes", &[]);
        b.retenir_choix(&[candidat("Hades", false), candidat("HadesVK", true)]);
        // Au scan suivant, il est proposé à part, après les autres.
        let rescan = vec![
            Candidat {
                exe: PathBuf::from("d:\\jeux\\hades\\HADES.EXE"),
                ..candidat("Hades", true)
            },
            candidat("Nouveau", true),
        ];
        let revu = b.reconnaitre_ecartes(rescan);
        assert_eq!(
            etats(&revu),
            [("Nouveau", true, false), ("Hades", false, true)]
        );

        // Le cocher enfin l'importe et l'oublie.
        let choisi = Candidat {
            coche: true,
            ..revu[1].clone()
        };
        b.retenir_choix(&[choisi]);
        let revu = b.reconnaitre_ecartes(vec![candidat("Hades", true)]);
        assert_eq!(etats(&revu), [("Hades", true, false)]);
    }

    #[test]
    fn ni_les_doublons_ni_les_utilitaires_ne_sont_retenus() {
        let mut b = bib_test("ecartes_autres", &[]);
        b.retenir_choix(&[
            Candidat {
                doublon: true,
                ..candidat("Present", false)
            },
            Candidat {
                ignore: true,
                ..candidat("unins000", false)
            },
        ]);
        assert!(b.config.fichiers_ecartes.is_empty());
    }
}
