# Plan d'optimisation d'Omni Launcher

Objectif : projet plus rapide, plus propre et plus simple à maintenir, sans changement de comportement visible. Branche : `refactor/optimisation`.

État : phase 6 terminée côté tests et build. Étapes 4, 6 et 7 partielles, étape 8 faite pour les commentaires `SAFETY` (le reste n'a rien que le compilateur confirme), étape 13 en attente d'accord. Interface non vérifiée à l'écran.

## Décisions prises (phase 2)

| Sujet | Décision |
|---|---|
| Travail non commité sur `main` | Commité sur `main` avant de créer la branche |
| Bugs | Corriger ceux qui font perdre des données ; lister les autres dans le rapport |
| Écriture de `config.json` | Rester synchrone, supprimer les écritures inutiles ; thread dédié seulement si la mesure dépasse 16 ms sur 1 000 jeux, et après accord |
| Listes recalculées | Optimisations locales ; cache par révision seulement si la mesure le justifie, et après accord |
| Vérification des fichiers | Corriger le cas « à chaque image » ; démarrage en arrière-plan seulement si mesuré lent, et après accord |
| Jaquettes | Versions réduites mises en cache dans `cache_icones/` |
| Structure | Découper `app.rs` et `xmb.rs` en sous-modules de `src/app/`, mutualiser XMB et Grille |
| Journal | `donnees/omni_launcher.log`, taille plafonnée, sans dépendance |
| Formatage | Un commit isolé `cargo fmt` |
| Code mort, docs | Supprimer le code mort confirmé ; fusionner `repo_map.md` dans `ARCHITECTURE.md` ; commiter `CLAUDE.md`, `docs/`, `.claude/` |

## Règles pendant le travail

- Un objectif par commit, message en français, `cargo test` vert (code de sortie vérifié) et `cargo clippy` sans nouvel avertissement après chaque étape.
- Un test qui casse : corriger l'étape ou l'annuler, jamais contourner le test.
- Aucune dépendance ajoutée, aucun champ de `config.json` modifié, aucun texte d'interface modifié hors étape 9.
- Compiler la release avec `--target-dir target/v3` si l'exe tourne.

## Étapes, de la plus sûre à la plus risquée

| N° | Étape | Fichiers | Gain attendu | Vérification | État |
|---|---|---|---|---|---|
| 0 | Commit du travail en cours sur `main`, création de la branche | 9 fichiers modifiés | Base propre | `git status` vide, 99 tests verts | fait |
| 1 | Mesures de départ : démarrage, processeur au repos (bureau et plein écran), temps de `lister` et de `sauver` sur 1 000 jeux, taille de l'exe | aucun (skill `tester-interface`, tests chronométrés) | Chiffres de référence | Tableau noté dans ce fichier | fait |
| 2 | Filet de sécurité : tests de caractérisation | modules `#[cfg(test)]` de `bibliotheque.rs`, `config.rs`, `scan.rs`, `stats.rs`, `sauvegarde.rs`, `app/xmb/pages.rs`, `app/palette.rs`, `app/tv.rs` | Comportement figé avant tout changement | Les nouveaux tests passent sur le code inchangé | fait |
| 3 | `cargo fmt` | tout `src/` | Diffs lisibles ensuite | Tests verts ; diff de formatage seulement | fait |
| 4 | Constantes nommées à la place des valeurs en dur, valeurs identiques | `theme.rs`, `app.rs`, `app/*.rs`, `app/xmb/*.rs`, `scan.rs`, `icons.rs` | Lisibilité, règle de `CLAUDE.md` respectée | Tests verts ; captures avant/après identiques | partiel : polices, rayons et largeurs nommés ; couleurs et géométrie du plein écran restent en dur |
| 5 | Découpage de `app.rs` (dialogues, revue de scan, tuile, exécution des actions) et de `xmb.rs`, sans changer le code déplacé | `app.rs`, `app/xmb.rs`, nouveaux fichiers dans `src/app/` | Fichiers sous 800 lignes | Compilation, tests verts, déplacements purs dans le diff | fait |
| 6 | Suppression de duplication : visuels d'un jeu, texte tronqué, réception de canal, en-tête horloge/manette, tables de touches, liste des introuvables | `app/*.rs`, `app/xmb.rs`, `app/tv.rs`, `bibliotheque.rs` | Moins de code, une seule source par comportement | Tests verts, captures identiques | partiel : texte tronqué, restauration, import et tags mutualisés ; en-tête et touches XMB/Grille restent en double |
| 7 | Fonctions longues découpées (`fenetre_dialogue`, `executer`, `parametres`, `appliquer_interne`, `commande_xmb`, `boucle`…) | `app/*.rs`, `app/xmb.rs`, `manette.rs`, `bibliotheque.rs`, `scan.rs` | Fonctions courtes à responsabilité unique | Tests verts, captures identiques | partiel : dialogues, executer, Paramètres et appliquer_interne faits ; une quarantaine de fonctions de dessin dépassent encore 60 lignes |
| 8 | Code mort supprimé après confirmation par le compilateur ; commentaires périmés corrigés ; commentaires `SAFETY` sur les blocs `unsafe` | `app.rs`, `app/barre.rs`, `app/contenu.rs`, `app/xmb.rs`, `app/tv.rs`, `platform.rs` | Code plus petit et plus juste | Compilation sans avertissement, tests verts | partiel : commentaires `SAFETY` posés sur tous les blocs `unsafe` (lint `undocumented_unsafe_blocks`) ; rien d'autre que le compilateur confirme |
| 9 | Erreurs avalées traitées et journal `omni_launcher.log` ; bugs de perte de données : config illisible, suppression avant corbeille, erreur de sauvegarde recouverte | `config.rs`, `bibliotheque.rs`, `app.rs`, `sauvegarde.rs`, `icons.rs`, `manette.rs`, nouveau `journal.rs` | Plus de perte silencieuse, diagnostic possible | Un test par bug, écrit avant la correction | fait |
| 10 | I/O inutiles : une écriture pour un retrait groupé, clé non réécrite si inchangée, `is_file` et comparaison d'import calculés à l'ouverture du dialogue | `app.rs`, `bibliotheque.rs`, `app/visuels.rs` | Plus de gel dans ces dialogues | Tests verts, mesure avant/après | fait |
| 11 | Calculs par image : index `id → jeu`, emprunts au lieu de clones de `Jeu`, minuscules calculées une fois, `filtres_tv` et `separer_favoris` appelés une fois, `tags()` hors des boucles | `bibliotheque.rs`, `config.rs`, `app.rs`, `app/contenu.rs`, `app/liste.rs`, `app/detail.rs`, `app/tv.rs`, `app/xmb.rs`, `app/xmb/pages.rs`, `stats.rs` | Moins de processeur sur grosse bibliothèque | Tests de caractérisation (ordre et contenu identiques), `perf.py` avant/après | fait |
| 12 | Cache disque des jaquettes et bannières réduites dans `cache_icones/` | `icons.rs` | Images affichées plus vite après le premier lancement | Tests du cache (clé, invalidation par date et taille), captures identiques | fait |
| 13 | Conditionnel, après mesure et accord : écriture en thread dédié, cache par révision, vérification du démarrage en arrière-plan | `config.rs`, `bibliotheque.rs`, `app.rs` | Selon la mesure | Décidé au cas par cas | en attente de ton accord |
| 14 | Documentation : `README.md`, `CLAUDE.md`, `docs/ARCHITECTURE.md`, `CHANGELOG.md`, `.gitignore`, `.claude/settings.json` | fichiers cités, `docs/repo_map.md` supprimé | Reprise facile par un humain ou une IA | Relecture, commandes du `CLAUDE.md` exécutées | fait |
| 15 | Vérification et rapport : `FEATURES.md` repassé point par point, build release, mesures finales, checklist manuelle | aucun | Preuve que rien n'a changé | Tableau avant/après | fait, sauf la vérification à l'écran |

## Mesures

À remplir à l'étape 1, puis à l'étape 15.

| Mesure | Avant | Après |
|---|---|---|
| Taille de l'exe | 10 253 312 octets | 10 272 768 octets (+19 Ko) |
| Taille de l'exe, `panic = "abort"` puis `"unwind"` (P01, décision 2) | 10 354 176 octets | 12 616 192 octets (+2,26 Mo, +22 %) |
| Tests | 99 réussis, 2 ignorés (123 après le filet de sécurité) | 140 réussis, 4 ignorés |
| Démarrage jusqu'à la fenêtre (1 000 jeux) | 122 à 141 ms (bureau), 111 à 119 ms (plein écran) | 113 à 119 ms : inchangé |
| Processeur au repos, bureau | 0 à 1 % d'un cœur, 144 Mo | 0 % : inchangé |
| Processeur au repos, plein écran | 6 à 7 % d'un cœur, 225 Mo | 5 % : inchangé, dans le bruit de mesure |
| `lister` + `separer_favoris` sur 1 000 jeux | 0,44 ms par appel | environ 0,15 à 0,2 ms |
| `sauver` sur 1 000 jeux (200 sessions chacun) | 45 ms par appel | inchangé (45 à 130 ms selon la charge du disque) |
| `tags` sur 1 000 jeux | moins de 1 µs | inchangé |
| `activite_par_jour` (vue Statistiques) | 90 ms par appel | 0,6 ms |
| Chargement d'une jaquette 600x900 | 26,7 ms | 3,3 ms après le premier affichage |

## Bugs connus laissés tels quels (à reporter dans le rapport)

À la date de la v3 : « 1 jeux » ; compteurs des puces de statut globaux ; lot d'images annoncé « interrompu » à tort ; seconde page de recherche empilée en XMB ; glyphes LB/RB avec une manette PlayStation en Grille ; `Crashlands.exe` écarté par le scan ; nom de manette périmé après débranchement ; glisser-déposer actif sous une modale.

La série de correctifs suivante (voir l'historique git) en a repris plusieurs : seconde page de recherche, `Crashlands.exe`, glisser-déposer sous une modale. La liste ci-dessus n'est plus à jour pour ceux-là.

## Idées pour plus tard

- Intégration Steam (manifestes `.acf`, lancement `steam://`).
- Annulation du scan à l'intérieur d'un dossier, pas seulement entre deux dossiers.
- ~~Refus d'ouvrir un `config.json` écrit par une version plus récente~~ : fait.
