//! Fenêtres du bureau transposées en pages du menu. La palette `Ctrl+K`, ou un
//! passage en plein écran, peut ouvrir une fenêtre que le menu ne dessine pas :
//! elle est ici remplacée par la page ou la saisie équivalente.

use super::*;

impl App {
    /// Remplace les boîtes d'édition du bureau par leur équivalent du menu, et
    /// ferme une édition d'images qu'aucune page ne montre plus.
    pub(super) fn transposer_fenetres(&mut self) {
        match self.dialogue.take() {
            Some(Dialogue::Tags { id, .. }) => self.ouvrir_page_menu(Page::TagsJeu(id)),
            Some(Dialogue::TagsSelection { .. }) => self.ouvrir_page_menu(Page::TagsSelection),
            Some(Dialogue::Historique(id)) => self.ouvrir_page_menu(Page::Historique(id)),
            Some(Dialogue::Notes { id, .. }) => {
                self.ouvrir_options_sur(id, |e| matches!(e, Effet::Ouvrir(Page::StatutJeu(_))));
            }
            Some(Dialogue::Arguments { id, texte }) => {
                self.ouvrir_options_sur(id, |e| {
                    matches!(e, Effet::Saisir(_, _, Saisie::Arguments(_)))
                });
                self.ouvrir_saisie("Arguments de lancement", texte, Saisie::Arguments(id));
            }
            Some(Dialogue::Infos { id, .. }) => {
                self.ouvrir_options_sur(id, |e| {
                    matches!(e, Effet::Saisir(_, _, Saisie::Info(_, ChampInfo::Annee)))
                });
            }
            Some(Dialogue::TempsDeJeu { id, texte }) => {
                self.ouvrir_options_sur(id, |e| {
                    matches!(e, Effet::Saisir(_, _, Saisie::TempsDeJeu(_)))
                });
                self.ouvrir_saisie("Corriger le temps de jeu", texte, Saisie::TempsDeJeu(id));
            }
            Some(Dialogue::RenommerTag { ancien, texte }) => {
                self.ouvrir_page_menu(Page::OptionsTag(ancien.clone()));
                self.ouvrir_saisie("Renommer la collection", texte, Saisie::RenommerTag(ancien));
            }
            autre => self.dialogue = autre,
        }
        self.fermer_images_sans_page();
    }

    /// En Grille, une question ou la revue d'un scan s'affiche dans le menu XMB,
    /// où la croix et A y répondent. Le menu se referme quand tout est réglé,
    /// sauf s'il a été ouvert à la main.
    pub(in crate::app) fn suivre_fenetres_grille(&mut self) {
        let grille = self.mode_tv && self.bib.config.style_plein_ecran == StylePleinEcran::Grille;
        if !grille {
            return;
        }
        let fenetre = self.dialogue.is_some() || self.revue.is_some();
        if fenetre && !self.tv.menu_ouvert() {
            self.tv.ouvrir_menu_ephemere();
            self.xmb.reveiller();
            return;
        }
        let rien_a_montrer = self
            .xmb
            .pile
            .iter()
            .all(|n| matches!(n.page, Page::Dialogue | Page::Revue));
        if !fenetre && self.tv.menu_ephemere() && rien_a_montrer {
            self.fermer_menu_grille();
        }
    }

    /// Y sur un jeu de la grille : ses actions, dans le menu, comme au menu XMB.
    pub(in crate::app) fn ouvrir_actions_en_grille(&mut self, id: u64) {
        self.tv.ouvrir_menu_ephemere();
        self.xmb.reveiller();
        self.ouvrir_categorie(Categorie::Jeux);
        self.xmb.ouvrir(Page::OptionsJeu(id));
    }

    /// B sur la grille : demande avant de quitter le plein écran, comme le menu.
    pub(in crate::app) fn demander_a_quitter_la_grille(&mut self) {
        self.tv.ouvrir_menu_ephemere();
        self.xmb.reveiller();
        self.ouvrir_categorie(Categorie::Jeux);
        self.xmb.ouvrir(Page::Quitter);
    }

    /// « Jaquette et bannière » : la fenêtre au bureau, la page en plein écran XMB.
    pub(in crate::app) fn editer_visuels(&mut self, id: u64) {
        self.ouvrir_visuels(id);
        if self.mode_tv && self.style_xmb() && self.edition_visuels.is_some() {
            self.ouvrir_page_menu(Page::ImagesJeu(id));
        }
    }

    /// Jeu sous le curseur, ou celui dont une page d'options est ouverte.
    pub(in crate::app) fn jeu_sous_le_curseur(&mut self) -> Option<u64> {
        if let Some(
            Page::OptionsJeu(id)
            | Page::StatutJeu(id)
            | Page::TagsJeu(id)
            | Page::ImagesJeu(id)
            | Page::Historique(id),
        ) = self.xmb.pile.last().map(|n| n.page.clone())
        {
            return Some(id);
        }
        let focus = self.xmb.focus_courant();
        match self.elements_courants().get(focus)?.visuel {
            Visuel::Jeu(id) => Some(id),
            Visuel::Vignette(_) | Visuel::Glyphe(_) => None,
        }
    }

    /// Traduit pour le menu une action dont l'effet ne se voit qu'au bureau.
    /// Renvoie l'action quand elle reste à exécuter telle quelle.
    pub(in crate::app) fn transposer_action(&mut self, action: Action) -> Option<Action> {
        if !(self.mode_tv && self.style_xmb()) {
            return Some(action);
        }
        let naviguer = |app: &mut Self, but| {
            app.xmb.clavier = None;
            app.ouvrir_navigateur(but);
        };
        match action {
            Action::AllerSection(section) => self.aller_a_la_section(section),
            Action::Ouvrir(Vue::Bibliotheque) => self.aller_a(Categorie::Jeux, None),
            Action::Ouvrir(Vue::Parametres) => self.aller_a(Categorie::Parametres, None),
            Action::Ouvrir(Vue::Statistiques) => {
                self.aller_a(Categorie::Parametres, Some(Page::Statistiques));
            }
            Action::SaisirCle => {
                self.aller_a(Categorie::Parametres, Some(Page::Images));
                let cle = self.cle_sgdb.clone();
                self.ouvrir_saisie("Clé d'API SteamGridDB", cle, Saisie::CleApi);
            }
            Action::DebuterRenommage(id) => self.renommer_au_clavier(id),
            Action::Ajouter => naviguer(self, But::Ajouter),
            Action::AjouterAvecProgramme => naviguer(self, But::Programme),
            Action::Scanner => naviguer(self, But::Scanner),
            Action::Exporter => naviguer(self, But::Exporter),
            Action::Importer => naviguer(self, But::Importer),
            Action::ChangerIcone(id) => naviguer(self, But::Icone(id)),
            Action::ChangerExe(id) => naviguer(self, But::Localiser(id)),
            Action::ChoisirSuivi(id) => naviguer(self, But::SuiviProgramme(id)),
            Action::ChoisirSuiviDossier(id) => naviguer(self, But::SuiviDossier(id)),
            Action::ChoisirDossierTravail(id) => naviguer(self, But::DossierTravail(id)),
            autre => return Some(autre),
        }
        None
    }

    /// Affiche une catégorie du menu, sans page ouverte.
    pub(in crate::app) fn ouvrir_categorie(&mut self, categorie: Categorie) {
        self.aller_a(categorie, None);
    }

    fn aller_a_la_section(&mut self, section: Section) {
        match section {
            Section::Tout => self.aller_a(Categorie::Jeux, None),
            Section::Recents => self.aller_a(Categorie::Recents, None),
            Section::Favoris => self.aller_a(Categorie::Favoris, None),
            Section::Collection(t) => {
                self.aller_a(Categorie::Collections, Some(Page::Collection(t)));
            }
            Section::Intelligente(i) => {
                self.aller_a(Categorie::Collections, Some(Page::Intelligente(i)));
            }
        }
    }

    /// Ferme les pages ouvertes et affiche une catégorie, puis une de ses pages.
    fn aller_a(&mut self, categorie: Categorie, page: Option<Page>) {
        self.sortir_pages();
        self.xmb.categorie = CATEGORIES
            .iter()
            .position(|c| *c == categorie)
            .unwrap_or_default();
        if let Some(page) = page {
            self.xmb.ouvrir(page);
        }
    }

    fn renommer_au_clavier(&mut self, id: u64) {
        let Some(nom) = self.bib.jeu(id).map(|j| j.nom.clone()) else {
            return;
        };
        self.ouvrir_options_sur(id, |e| {
            matches!(e, Effet::Saisir(_, _, Saisie::Renommer(_)))
        });
        self.ouvrir_saisie("Renommer", nom, Saisie::Renommer(id));
    }

    fn ouvrir_page_menu(&mut self, page: Page) {
        self.xmb.clavier = None;
        self.xmb.oublier_fichiers();
        self.xmb.ouvrir(page);
    }

    fn ouvrir_saisie(&mut self, titre: &str, initial: String, saisie: Saisie) {
        self.xmb.clavier = Some(Clavier::nouveau(titre, initial, saisie));
    }

    /// Ouvre les options d'un jeu, le focus sur la première ligne voulue.
    fn ouvrir_options_sur(&mut self, id: u64, voulu: impl Fn(&Effet) -> bool) {
        let focus = self
            .elements_page(&Page::OptionsJeu(id))
            .iter()
            .position(|e| voulu(&e.effet))
            .unwrap_or(0);
        self.ouvrir_page_menu(Page::OptionsJeu(id));
        self.xmb.definir_focus(focus);
    }

    /// Une recherche en cours garde l'édition ouverte jusqu'à sa réponse.
    fn fermer_images_sans_page(&mut self) {
        let montree = self
            .xmb
            .pile
            .iter()
            .any(|n| matches!(n.page, Page::ImagesJeu(_)));
        if !montree && !self.edition_visuels.as_ref().is_some_and(|e| e.occupe()) {
            self.edition_visuels = None;
        }
    }
}
