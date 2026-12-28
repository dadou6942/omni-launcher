# Architecture

Omni Launcher est un exécutable Windows unique, écrit en Rust avec egui (rendu immédiat : l'interface est redessinée à chaque image à partir de l'état).

## Modules

| Module | Responsabilité |
|---|---|
| `main.rs` | Fenêtre, icône, lancement d'eframe |
| `config.rs`, `config/dossiers.rs`, `config/tests.rs` | Format de `config.json`, migrations, lecture, écriture atomique ; emplacements des données (`Dossiers`) ; tests |
| `bibliotheque.rs` | Logique métier : lister, filtrer, trier, ajouter, lancer, retirer, garde-fous de suppression |
| `bibliotheque/groupe.rs`, `bibliotheque/retrait.rs`, `bibliotheque/scans.rs`, `bibliotheque/suppression.rs` | Plusieurs jeux à la fois (plage, statut, collections) ; retrait annulable ; dossiers de jeux et exécutables écartés, retenus d'un scan à l'autre ; garde-fous avant la corbeille. Tests dans `bibliotheque/tests.rs` |
| `scan.rs` | Parcours d'un dossier, exclusion des exécutables parasites, choix de l'exe principal |
| `partie.rs` | Suivi d'une partie : un fil par jeu lancé, relevé des processus toutes les 3 s |
| `icons.rs` | Chargement des icônes, jaquettes et bannières en arrière-plan, cache disque |
| `sauvegarde.rs` | Copie du jour, copies de sécurité, export, import |
| `transfert.rs`, `verif_import.rs` | Bibliothèque exportée avec ses images ; contrôle d'un fichier importé, qui ne peut faire lancer que des `.exe` |
| `instance.rs`, `ligne_de_commande.rs` | Une seule instance par dossier de données : une seconde ouverture ramène la fenêtre existante, ou lui confie le jeu demandé par `--lancer <numéro>` (fichier `demande_lancement.txt`) |
| `stats.rs` | Calculs des statistiques, historique d'un jeu, libellés de durée et de date |
| `astuces.rs`, `texte.rs` | Astuces communes aux deux modes ; accord en nombre des textes |
| `corbeille.rs`, `raccourci.rs` | Capacité de la corbeille Windows (registre) pour avertir avant une suppression ; lecture de la cible d'un raccourci `.lnk` sans API système (la création d'un raccourci passe par l'API du système, dans `platform.rs`) |
| `steamgriddb.rs`, `maj.rs`, `reseau.rs` | Images SteamGridDB, version publiée sur GitHub, HTTP bloquant |
| `ecriture.rs` | Écriture de `config.json` dans un fil, un seul enregistrement en attente ; `vider` avant de relire le fichier ou de quitter |
| `installation.rs` | Mise à jour en un clic : contrôle du `.exe` téléchargé, remplacement en gardant l'ancien exemplaire, relance |
| `langue.rs` | Langue de l'interface : table français → anglais, `tr` appliqué aux éléments de menu, aux entrées de la palette, aux messages et à la barre du bureau |
| `platform.rs` | Appels Windows : lancement, icônes, processus, corbeille. Seul fichier avec du code `unsafe` |
| `manette.rs`, `sons.rs` | Lecture de la manette (fil dédié), sons générés |
| `journal.rs` | Journal de diagnostic `omni_launcher.log` |
| `theme.rs` | Couleurs, espacements, polices, durées, thèmes |
| `app.rs` | État `App`, types `Action` et `Dialogue`, boucle d'une image |
| `app/composants.rs` | Petits composants partagés : titre de section, puce, carte, ligne tronquée |
| `app/tests.rs`, `app/essais.rs` | Tests de l'état `App` et outils communs aux tests d'interface |
| `app/` | Interface, un fichier par zone (tableau suivant) |

### Interface (`src/app/`)

| Fichier | Contenu |
|---|---|
| `actions.rs` | `executer` : effet de chaque `Action`, édition d'un jeu, suppression |
| `lancement.rs` | Lancer un jeu, suivre ses parties, enregistrer le temps de jeu |
| `ajout.rs` | Ajout d'exécutables, scan, fenêtre de revue |
| `donnees.rs` | Sauvegardes, export, import |
| `entrees.rs` | Manette, raccourcis clavier, glisser-déposer |
| `dialogues.rs`, `dialogues_fiche.rs` | Une fonction par boîte de dialogue du bureau ; celles de la fiche d'un jeu (tags, notes, images) sont à part |
| `tuile.rs` | Tuile d'un jeu, menu contextuel, infobulle, renommage sur place |
| `selection.rs` | Sélection de plusieurs jeux : bandeau, statut et collections d'un coup |
| `historique.rs` | Dernières parties dans la fiche d'un jeu, fenêtre de tout l'historique |
| `notifications.rs`, `retraits.rs` | Messages au bas de la fenêtre ; jeux retirés ou mis à la corbeille, et leur annulation |
| `revue.rs`, `vignettes.rs` | Fenêtre « Jeux trouvés » d'un scan ; vignettes des résultats SteamGridDB |
| `saut.rs` | Sauts dans une longue liste à la manette : de lettre en lettre, ou de page en page |
| `barre.rs`, `contenu.rs`, `liste.rs`, `detail.rs` | Barres, grille virtualisée, vue liste, panneau de détail |
| `palette.rs`, `parametres.rs`, `statistiques.rs`, `visuels.rs`, `mises_a_jour.rs` | Palette `Ctrl+K` (et menu d'un jeu au clavier), vues et fenêtres correspondantes. Tests de la palette dans `palette/tests.rs` |
| `tv.rs`, `tv/tests.rs` | Plein écran en grille, et aiguillage des commandes vers le style choisi ; ses tests |
| `xmb.rs` | Plein écran XMB : état, navigation, cadence d'affichage |
| `xmb/dessin.rs`, `xmb/effets.rs` | Dessin du menu, effets des éléments |
| `xmb/fenetres.rs` | Fenêtres du bureau transposées en pages ou saisies du menu |
| `xmb/mouvement.rs`, `xmb/glyphes_boutons.rs`, `xmb/tests.rs`, `xmb/tests_grille.rs` | Ressort de défilement et placement du carrousel, glyphes des boutons, tests |
| `xmb/pages.rs`, `xmb/pages/` | Contenu des pages : types, puis `jeu`, `reglages`, `modales`, `selection`, et leurs tests |
| `xmb/clavier.rs`, `xmb/fichiers.rs`, `xmb/fond.rs` | Clavier virtuel, navigateur de dossiers, vagues |

## Flux principaux

### Démarrage

1. `Dossiers::detecter` choisit `donnees\` à côté de l'exe, sinon `%APPDATA%\OmniLauncher`, et en dernier recours `%TEMP%\OmniLauncher` (données perdues au nettoyage du dossier temporaire). Tout repli est écrit dans le journal et signalé par une notification au démarrage ; celle de `%TEMP%` reste à l'écran jusqu'à ce qu'on la ferme.
2. `Config::lire_fichier` lit `config.json` et distingue cinq cas : lu, absent, invalide (copié en `config.json.<date>.bak`), écrit par une version plus récente (laissé intact, écriture bloquée), illisible.
3. `sauvegarde_du_jour` copie la configuration si la copie du jour n'existe pas.
4. `App::avec_donnees` construit l'état : fils de chargement d'images, vérification des exécutables manquants.
5. Si l'option est active, un fil cherche une nouvelle version.

### Une image

`logic` traite les parties en cours, la manette et l'enregistrement différé. `ui` dessine la vue et remplit une liste d'`Action`. Les actions sont exécutées en fin d'image par `executer`.

### Scan d'un dossier

Un fil parcourt le dossier (`scan::scanner`) et envoie sa progression par un canal. Le résultat passe par la fenêtre de revue avant import. L'annulation est testée entre deux dossiers de premier niveau.

### Lancement d'un jeu

`Bibliotheque::lancer` vérifie l'exécutable, note les processus déjà présents et lance le jeu. Un fil de `partie.rs` relève ensuite les processus du dossier du jeu : début à la première détection, fin après quatre relevés sans processus. Un jeu vu moins de 60 s puis disparu est attendu jusqu'à 90 s (relais par un autre lanceur). La durée est ajoutée au jeu et enregistrée.

### Images

Les demandes partent dans une file lue par 1 à 4 fils. Les icônes d'exécutable et les jaquettes réduites sont gardées en PNG dans `cache_icones\`, sous une clé qui change quand le fichier source change. Au plus 12 grandes jaquettes restent en mémoire vidéo.

## Décisions de conception

| Décision | Raison |
|---|---|
| egui plutôt que Slint ou Tauri | Exe unique, dessin libre pour les vagues, aucune réécriture métier |
| Logique métier dans `bibliotheque.rs` | Le bureau et le plein écran appellent le même code |
| Actions collectées puis exécutées en fin d'image | Le dessin emprunte l'état en lecture ; les modifications attendent |
| Collections = tags | Le format de `config.json` ne change pas |
| Écriture de `config.json` par fichier temporaire puis renommage | Jamais de fichier à moitié écrit |
| Écriture refusée si `config.json` existait sans pouvoir être lu | Enregistrer remplacerait la vraie bibliothèque par une bibliothèque vide |
| Un jeu ne quitte la bibliothèque qu'après sa mise à la corbeille | En cas d'échec, il reste visible là où il est sur le disque |
| Clé SteamGridDB hors de `config.json` | Elle ne part ni dans les sauvegardes ni dans les exports |
| Sons générés et joués par l'API Windows | Pas de dépendance audio |
| Plein écran plafonné à 30 images par seconde au repos | Sans plafond, il occupe un cœur entier |
| Références de test dans `src/app/*_reference.txt` | Le contenu des menus est figé sans capture d'écran |
| Écriture de `config.json` sur le fil d'interface | Simple et sûr ; un fil dédié reste à décider (45 ms mesurés sur une très grosse bibliothèque) |

## Données

Tout est dans le dossier des données : `config.json`, `config.json.<date>.bak`, `cle_steamgriddb.txt`, `omni_launcher.log`, `icones\`, `jaquettes\`, `cache_icones\`, `sauvegardes\`. Le format exact de `config.json` est figé par le test `format_du_fichier_fige` de `config.rs`.
