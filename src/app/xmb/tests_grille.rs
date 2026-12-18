//! Tests de la Grille quand elle emprunte le menu XMB : questions et sortie.

use super::*;
use crate::app::essais::{app_de_test, config_de_reference};
use crate::config::StylePleinEcran;

fn app_en_grille(nom: &str) -> App {
    let mut app = app_de_test(nom, config_de_reference());
    app.bib.config.style_plein_ecran = StylePleinEcran::Grille;
    app.mode_tv = true;
    app
}

fn page_courante(app: &App) -> Option<Page> {
    app.xmb.pile.last().map(|n| n.page.clone())
}

#[test]
fn une_question_en_grille_s_ouvre_dans_le_menu_et_se_ferme_avec_b() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_question");
    app.dialogue = Some(Dialogue::DejaLance(1));
    app.suivre_fenetres_grille();
    assert!(app.style_xmb(), "la question est présentée par le menu");
    app.synchroniser_xmb();
    assert_eq!(page_courante(&app), Some(Page::Dialogue));

    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    assert!(app.dialogue.is_none());
    app.suivre_fenetres_grille();
    assert!(!app.style_xmb(), "la grille revient d'elle-même");
    assert!(app.mode_tv);
}

#[test]
fn le_menu_ouvert_par_l_utilisateur_reste_ouvert_apres_une_question() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_question_menu");
    app.commande_tv(Commande::Parametres, &ctx, &mut Vec::new());
    app.dialogue = Some(Dialogue::DejaLance(1));
    app.suivre_fenetres_grille();
    app.synchroniser_xmb();
    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    app.suivre_fenetres_grille();
    assert!(
        app.style_xmb(),
        "le menu ouvert à la main ne se referme pas seul"
    );
}

#[test]
fn y_en_grille_ouvre_les_actions_du_jeu_comme_au_menu() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_actions");
    app.tv.retrouver_jeu(1);
    let favori = app.bib.jeu(1).unwrap().favori;
    let mut actions = Vec::new();
    app.commande_tv(Commande::Options, &ctx, &mut actions);
    assert!(
        actions.is_empty(),
        "Y ne bascule plus le favori : {actions:?}"
    );
    assert!(app.style_xmb(), "le menu s'ouvre par-dessus la grille");
    app.synchroniser_xmb();
    assert_eq!(page_courante(&app), Some(Page::OptionsJeu(1)));
    assert_eq!(app.bib.jeu(1).unwrap().favori, favori);

    // B ferme la page puis ramène à la grille, sans quitter le plein écran.
    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    app.suivre_fenetres_grille();
    assert!(app.mode_tv && !app.style_xmb());
}

#[test]
fn b_en_grille_demande_avant_de_quitter_le_plein_ecran() {
    let ctx = egui::Context::default();
    let mut app = app_en_grille("tv_quitter");
    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    assert!(app.mode_tv, "rien n'est quitté sans confirmation");
    app.synchroniser_xmb();
    assert_eq!(page_courante(&app), Some(Page::Quitter));

    // Un second B change d'avis et ramène à la grille.
    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    app.suivre_fenetres_grille();
    assert!(app.mode_tv && !app.style_xmb());

    // B puis A confirment : retour au bureau.
    app.commande_tv(Commande::Retour, &ctx, &mut Vec::new());
    app.synchroniser_xmb();
    app.commande_tv(Commande::Valider, &ctx, &mut Vec::new());
    assert!(!app.mode_tv, "retour au bureau");
}
