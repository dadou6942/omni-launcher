# Audit du 16 décembre 2026

Branche auditée : `refactor/optimisation`, commit `705f80e`. Version déclarée : 3.0.0.

## En bref

Le code est en bon état : compilation, tests, Clippy et format passent, l'arbre git est propre.
Les risques principaux sont ailleurs : l'interface est peu essayée à l'écran, et la palette
avait deux défauts en plein écran XMB, corrigés depuis (B1, B3).

## Vérifications exécutées

| Commande | Résultat |
|---|---|
| `cargo test -q --locked` | 284 réussis, 0 échec, 5 ignorés (réseau et mesures) |
| `cargo clippy --locked --all-targets` | aucun avertissement |
| `cargo fmt --check` | conforme |

Non fait : build release, lancement de l'application, tests ignorés, mesure de couverture.

## Dépôt

- GitHub `main` = `603b832` (v3.0.0). Le dépôt est public.
- `refactor/optimisation` a été poussée le 16 décembre 2026 (`705f80e`), 99 commits d'avance sur GitHub `main`. Ni fusion ni release.
- `main` local a 1 commit absent de GitHub `main` (`ac03f99`, dossiers regroupant plusieurs jeux, relais Steam), présent dans la branche poussée.
- Écart avec `main` local : 75 fichiers, +14 222 / -4 165 lignes.

## Bugs

Aucun n'a été reproduit à l'exécution.

### Confirmés par relecture du code

| N° | Gravité | Problème | Où |
|---|---|---|---|
| B1 | Corrigé | En XMB, les commandes de palette « renommer un tag », « arguments », « tags », « statut et notes » ouvrent une page « Confirmation » qui n'a que « Annuler » | `app.rs` (`fenetres`), `app/xmb/pages/modales.rs` (`elements_dialogue`, cas `_`) |
| B11 | Corrigé | En plein écran sur un écran 1440p, la taille d'interface « automatique » oscille entre 100, 125 et 150 % (image dédoublée). La hauteur est calculée avec le nouveau zoom sur une mesure faite avec l'ancien. Reproduit par un test, absent de la v3.0.0 (`67b9da0`) | `app/actions.rs` (`facteur_echelle`) |
| B2 | Corrigé (`5fb2f90`) | En style Grille, Retour arrière dans un champ de la revue de scan ferme la revue : les noms corrigés sont perdus | `app/tv.rs` (`clavier_tv`, `fermer_fenetre_grille`) |
| B3 | Corrigé | En XMB, « jaquette et bannière » depuis la palette ouvre une fenêtre jamais dessinée, qui bloque Ctrl+K et le glisser-déposer | `app/visuels.rs` (`ouvrir_visuels`), `app/entrees.rs` (`interface_libre`) |
| B6 | Corrigé (`226b0ec`) | Le scan écarte un exe dès que son nom contient `unins`, `cleanup`, etc. : `RunInShadows.exe` est ignoré sans message | `scan.rs` (`EXE_PARASITES`) |

### Signalés par la lecture complète, à confirmer

- **B4** : jeu non détecté en 90 s. Avec « fermer après lancement », le launcher se ferme et le message n'est jamais vu (`partie.rs`, `app/actions.rs`).
- **B5** : la réparation des dossiers de collection peut être perdue si le launcher ferme avant la fin du fil, car la version est déjà passée à 6. Configurations antérieures seulement. Le mécanisme est lu dans le code, la conséquence (dossier entier envoyé à la corbeille) reste à tester.
- **B6 bis** : une collection avec un exe isolé à la racine devient un seul jeu, dont la suppression viserait tout le dossier (`scan.rs`).
- **B7** : disque et décodage d'images sur le fil d'interface (`is_file` au démarrage et à l'import, images jusqu'à 30 Mo), contre la règle de `CLAUDE.md`.
- **B8** : une panique du fil de scan laisse « Scan en cours… » affiché (`app/ajout.rs`).
- **B9** : erreurs présentées comme un résultat normal (dossier illisible annoncé « Aucun jeu trouvé », cache annoncé vidé).
- **B10** : un import ou une restauration pendant une partie peut attribuer le temps de jeu à un autre jeu.

## Sécurité

Pas de secret en dur, pas de ligne shell construite pour lancer un jeu, réseau en HTTPS avec tailles bornées.

Points à durcir :
- Seul le dernier dossier scanné est protégé contre la suppression, alors que le README annonce « le dossier scanné » (`bibliotheque.rs`, `dossiers_proteges`).
- La restauration et le chargement de `config.json` ne repassent pas par les contrôles de `verif_import.rs`.
- Un import peut contenir un chemin UNC, interrogé ensuite par `is_file` (déduction, non testé).

## Qualité

- Au-dessus de 800 lignes, tests compris : `config.rs` (1523), `bibliotheque.rs` (1445), `icons.rs` (1011), `scan.rs` (858). La convention du projet demande de sortir leurs tests dans un fichier voisin.
- Longues fonctions de dessin : `elements_page`, `elements_dialogue`, `commande_xmb`, `entrees_generales`.
- Réglages écrits trois fois (bureau, XMB, palette) et dialogues deux fois (bureau, XMB). Cette double écriture est la cause de B1.
- Sans tests propres : surtout le dessin (`actions`, `dialogues`, `parametres`, `xmb.rs`, `pages/modales`).
- `FEATURES.md` : environ les trois quarts des cases sont `[~]` (accessible, jamais essayé). Manette, sons et clé SteamGridDB n'ont jamais été essayés.

## Documentation en retard

- `CHANGELOG.md`, « Non publié » : dit que les fonctions et l'interface ne changent pas. Il omet les dossiers à plusieurs jeux, le lancement au hasard, l'ouverture XMB sur le dernier jeu et les correctifs de sécurité.
- `docs/HANDOFF.md` annonce 211 tests, `PLAN.md` 140, il y en a 289.
- `README.md` annonce Rust 1.85 minimum. Le code utilise des let-chains et `as_chunks`, disponibles à partir de 1.88 (non essayé avec 1.85). `Cargo.toml` n'a pas de `rust-version`.
- `FEATURES.md` s'intitule encore inventaire v2.2.0.

## Suite proposée

1. Corriger B2, changement visible à valider. B1 et B3 sont corrigés (`app/xmb/fenetres.rs`).
2. Sûreté des suppressions et du scan : B5, B6, dossiers protégés.
3. Essai réel à l'écran et à la manette, en cochant `FEATURES.md`.
4. Mettre la documentation à jour, puis préparer la version 3.1.0.
5. Ensuite : B4, B7 à B10, factorisation des dialogues et réglages. L'intégration Steam reste une idée non demandée.

## Suite donnée (17 décembre 2026)

Les 47 points retenus dans l'audit côté utilisateur sont faits, un commit par point, sur
`refactor/optimisation` : 61 commits depuis `705f80e`, non poussés.

| Vérification | Résultat |
|---|---|
| `cargo test -q --locked` | 409 réussis, 0 échec, 5 ignorés |
| `cargo clippy --locked --all-targets`, `cargo fmt --check` | propres |
| Build release (`--target-dir target/v3`) | réussi |

Essai à l'écran, sur une bibliothèque fictive dont les exécutables sont des fichiers vides :
fiche et dernières parties, fenêtre d'historique, F2 puis Échap, touche Menu, sélection de deux
jeux, aide F1, plein écran XMB (barre d'aide, page d'actions, page d'historique).
Deux défauts trouvés pendant cet essai sont corrigés : Échap dans un champ fermait aussi la
fiche (`791498a`), et les touches d'un jeu ne marchaient plus quand il était seul sélectionné
(`5699d66`).

Toujours ouverts :
- B4, B5, B6 bis, B7 à B10, et les points de la section Sécurité.
- Au-dessus de 800 lignes : `config.rs` (1579), `bibliotheque.rs` (1549), `scan.rs` (1056),
  `icons.rs` (1025), `app/tv.rs` (930).
- Jamais essayés : manette, style Grille, téléviseur, sons, clé SteamGridDB.
- À décider : le tri par nom range les noms accentués (« Élan ») après Z, alors que la
  recherche ignore les accents.

En attente d'une décision : étape 13 de `PLAN.md` (écriture de `config.json` dans un fil, cache par révision), licence du dépôt.

## Suite donnée au second audit (18 décembre 2026)

Les 27 points retenus du second audit sont faits sur `refactor/optimisation`, un commit par
catégorie et par priorité. Les points de priorité haute sont dans la version 3.1.0 publiée ;
les autres sont dans « Non publié » du `CHANGELOG.md`.

| Catégorie | Points | Commit |
|---|---|---|
| Données | D1 à D5 (corbeille trop petite, partie non détectée, annulation de la revue, import, réparation) | `a8a3fc6`, `f5aa2e8` |
| Jouer | J1, J2 (jeu déjà lancé, rappel du launcher) ; J3, J4 (programme suivi, voisins déplacés) | `0f708e6`, `1361258` |
| Plein écran | P1, P2 (questions en Grille, sortie confirmée) ; P3, P4 (Y ouvre les actions, clavier qui confirme) ; P6 (Récents) ; P8 sans autre changement | `1be3334`, `23c4bc7`, `83a1f23` |
| Ajouter | A1 (images en tâche de fond) ; A2 à A5 (sélection, retraits mémorisés, dossier retenu après import, images douteuses) ; A6 (`.lnk`) ; A7 (erreurs dites) | `297f83d`, `9d993ba`, `83a1f23` |
| Trouver et ranger | R7 (statistiques cliquables) | `83a1f23` |
| Finitions | F1, F2 (titre « Collections », taille entière) | `83a1f23` |
| La suite | S1 (essais à la manette), S2 (version 3.1.0) | `9f7077c`, `359eb6a` |

Bugs du second audit : B4 est couvert par D2, J2 et J3 ; B5, B7, B8 et B10 sont confirmés et corrigés
(D5) ; B6 bis est couvert par D1.

`config.json` : un champ facultatif `suivi` par jeu, absent tant qu'il n'est pas choisi. Le
mémoire des jeux retirés (A3) réutilise `fichiers_ecartes`, sans nouveau champ.

Vérifié par les tests (467 réussis, clippy et fmt propres). Non vérifié à l'écran ni avec une vraie
manette : tout ce qui touche au plein écran (questions en Grille, Y, Récents, clavier), la carte
des images en tâche de fond, la boîte « Les réparer », l'avertissement de la corbeille sur un
dossier réellement trop gros, et les raccourcis `.lnk` réels. Le test `une_image_en_echec_est_retentee_apres_le_delai`
(icons.rs) dépend du temps et a échoué une fois sous charge.
