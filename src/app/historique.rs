//! Historique des parties d'un jeu : les dernières dans sa fiche, toutes dans
//! une fenêtre.

use super::*;
use crate::config::Session;

/// Parties montrées dans la fiche ; toutes sont dans la fenêtre.
pub(super) const PARTIES_DANS_LA_FICHE: usize = 5;
/// Le menu XMB s'arrête là : dater une partie coûte une conversion d'heure.
pub(super) const PARTIES_DANS_LE_MENU: usize = 100;
const HAUTEUR_LISTE: f32 = 360.0;

/// « 7 derniers jours : 2 h 05 · 30 derniers jours : 5 h », si le jeu a été
/// joué dans le mois.
pub(super) fn temps_recents(jeu: &Jeu) -> Option<String> {
    let aujourdhui = stats::date_locale(maintenant())?;
    let semaine = stats::temps_recent(jeu, aujourdhui, 7);
    let mois = stats::temps_recent(jeu, aujourdhui, 30);
    (mois > 0).then(|| {
        format!(
            "7 derniers jours\u{a0}: {} · 30 derniers jours\u{a0}: {}",
            stats::duree(semaine),
            stats::duree(mois)
        )
    })
}

/// Une partie : sa date à gauche, sa durée à droite.
fn ligne_partie(ui: &mut egui::Ui, partie: &Session, maintenant: u64) {
    ui.horizontal(|ui| {
        ui.label(stats::date_partie(partie.debut, maintenant));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(stats::duree(partie.duree)).color(theme::p().fg_muted));
        });
    });
}

/// Les dernières parties, dans la fiche d'un jeu qui en a.
pub(super) fn parties_dans_la_fiche(ui: &mut egui::Ui, jeu: &Jeu, actions: &mut Vec<Action>) {
    if jeu.sessions.is_empty() {
        return;
    }
    ui.add_space(theme::ESPACE_S);
    ui.label(RichText::new("Dernières parties").strong());
    if let Some(recents) = temps_recents(jeu) {
        ui.label(RichText::new(recents).small().color(theme::p().fg_muted));
    }
    let maintenant = maintenant();
    for partie in stats::parties_recentes(jeu, PARTIES_DANS_LA_FICHE) {
        ligne_partie(ui, &partie, maintenant);
    }
    let n = jeu.sessions.len();
    if n > PARTIES_DANS_LA_FICHE
        && ui
            .link(format!("Tout l'historique ({n} parties)"))
            .clicked()
    {
        actions.push(Action::Historique(jeu.id));
    }
}

/// Toutes les parties d'un jeu, la plus récente d'abord. Seules les lignes
/// visibles sont datées.
pub(super) fn dialogue_historique(ui: &mut egui::Ui, jeu: &Jeu, issue: &mut dialogues::Issue) {
    ui.heading("Historique des parties");
    ui.label(
        RichText::new(&jeu.nom)
            .size(theme::POLICE_SECTION)
            .family(theme::gras()),
    );
    if let Some(recents) = temps_recents(jeu) {
        ui.label(RichText::new(recents).color(theme::p().fg_muted));
    }
    ui.add_space(theme::ESPACE_S);
    let parties = stats::parties_recentes(jeu, usize::MAX);
    if parties.is_empty() {
        ui.label("Aucune partie mesurée.");
    }
    let maintenant = maintenant();
    let hauteur_ligne = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical()
        .max_height(HAUTEUR_LISTE)
        .show_rows(ui, hauteur_ligne, parties.len(), |ui, lignes| {
            for partie in &parties[lignes] {
                ligne_partie(ui, partie, maintenant);
            }
        });
    ui.add_space(theme::ESPACE_M);
    if ui.button("Fermer").clicked() {
        issue.fermer = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::essais::{app_de_test, config_de_reference, textes_dessines};
    use super::*;

    /// Une app dont le jeu 1 a joué `n` parties d'une heure.
    fn app_avec_parties(nom: &str, n: u64) -> App {
        let mut app = app_de_test(nom, config_de_reference());
        if let Some(jeu) = app.bib.config.jeux.iter_mut().find(|j| j.id == 1) {
            jeu.sessions.clear();
            (0..n).for_each(|i| jeu.ajouter_session(10_000 + i * 86_400, 3600));
        }
        app
    }

    #[test]
    fn la_fiche_montre_les_dernieres_parties() {
        let mut app = app_avec_parties("fiche_parties", 2);
        let jeu = app.bib.jeu(1).unwrap().clone();
        let textes = textes_dessines(|ui| app.corps_detail(ui, &jeu, &mut Vec::new()));
        assert!(
            textes.iter().any(|t| t == "Dernières parties"),
            "{textes:?}"
        );
        assert_eq!(
            textes.iter().filter(|t| *t == "1 h").count(),
            2,
            "{textes:?}"
        );
        assert!(!textes.iter().any(|t| t.starts_with("Tout l'historique")));

        let sans_partie = app.bib.jeu(3).unwrap().clone();
        let textes = textes_dessines(|ui| app.corps_detail(ui, &sans_partie, &mut Vec::new()));
        assert!(
            !textes.iter().any(|t| t == "Dernières parties"),
            "{textes:?}"
        );
    }

    #[test]
    fn au_dela_de_cinq_parties_la_fiche_mene_a_tout_l_historique() {
        let mut app = app_avec_parties("fiche_historique", 7);
        let jeu = app.bib.jeu(1).unwrap().clone();
        let textes = textes_dessines(|ui| app.corps_detail(ui, &jeu, &mut Vec::new()));
        assert_eq!(
            textes.iter().filter(|t| *t == "1 h").count(),
            PARTIES_DANS_LA_FICHE
        );
        assert!(
            textes.iter().any(|t| t == "Tout l'historique (7 parties)"),
            "{textes:?}"
        );
    }

    #[test]
    fn l_historique_complet_liste_chaque_partie() {
        let mut app = app_avec_parties("historique_complet", 7);
        app.executer(Action::Historique(1), &egui::Context::default());
        assert!(matches!(app.dialogue, Some(Dialogue::Historique(1))));
        let jeu = app.bib.jeu(1).unwrap().clone();
        let textes =
            textes_dessines(|ui| dialogue_historique(ui, &jeu, &mut dialogues::Issue::default()));
        assert_eq!(
            textes.iter().filter(|t| *t == "1 h").count(),
            7,
            "{textes:?}"
        );
        assert!(textes.iter().any(|t| t == "Fermer"), "{textes:?}");
    }
}
