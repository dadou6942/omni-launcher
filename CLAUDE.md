# Omni Launcher

Lanceur de jeux pour Windows : bibliothèque d'exécutables au bureau, menu plein écran à la manette.
Rust (édition 2024) avec egui 0.37, un seul exécutable, données dans `donnees\` à côté de lui.
Tout le texte de l'application, les commentaires et les commits sont en français.

Architecture et carte des modules : `docs/ARCHITECTURE.md`. Liste des fonctionnalités : `FEATURES.md`.

## Commandes

Garder les sorties courtes :

```bash
cargo test -q 2>&1 | tail -15
cargo clippy --all-targets --message-format=short 2>&1 | tail -20
cargo fmt
cargo build --release -q
```

- Mesures de performance : `cargo test --release mesure_ -- --ignored --nocapture`.
- Tests qui touchent le vrai réseau : `cargo test -- --ignored`, hors mesures.
- Accepter un changement voulu du contenu des menus ou de la palette : `OMNI_MAJ_REFERENCES=1 cargo test`, puis relire le diff des fichiers `*_reference.txt`.

## Carte

| Dossier | Contenu |
|---|---|
| `src/` | Logique hors interface : un fichier par domaine |
| `src/app.rs` | État `App`, `Action`, `Dialogue`, boucle d'une image |
| `src/app/` | Interface du bureau et aiguillage du plein écran |
| `src/app/xmb/` | Plein écran XMB : dessin, effets, pages, clavier virtuel |
| `docs/` | Architecture, passation |
| `.claude/skills/` | `tester-interface` (captures, mesures), `publier-release` |

## Conventions

- Noms en français (`lancer`, `tuile`, `bibliotheque`).
- La logique métier va dans `src/bibliotheque.rs`, jamais dans l'interface.
- Couleurs, espacements, rayons, polices et durées dans `src/theme.rs`.
- Une action utilisateur passe par `Action`, ou par un élément de `src/app/xmb/pages.rs` en plein écran. Toute fonction doit être accessible dans les deux modes et dans la palette `Ctrl+K`.
- Une fonction d'un sous-module de `app` appelée ailleurs est `pub(super)`.
- Tests dans un module `#[cfg(test)]` à la fin du fichier ; quand il pousserait le fichier au-delà de 800 lignes, dans un fichier voisin `tests.rs` (déjà le cas de `app/tests.rs` et `app/xmb/tests.rs`). Pour un test d'interface : `app::essais::app_de_test`.
- Une erreur tolérée est journalisée avec `journal::noter`, jamais ignorée en silence.
- Commits : `feat:`, `fix:`, `perf:`, `refactor:`, `test:`, `docs:`, `style:`.

## Règles

- Le format de `config.json` et les emplacements des données ne changent pas sans accord. Le test `format_du_fichier_fige` les garde.
- Aucune dépendance ajoutée, retirée ou remplacée sans accord.
- Aucun changement visible (texte, ordre, délai) sans accord. Tenir `FEATURES.md` à jour : `[x]` essayé, `[~]` accessible mais pas essayé.
- Rien de lourd sur le fil d'interface : disque, réseau et décodage d'images vont dans un fil, et rien n'est recalculé à chaque image s'il peut l'être à l'ouverture.

## Pièges connus

- Vérifier le code de sortie de `cargo test` : un `grep` en sortie de pipe masque l'échec.
- `cargo build --release` échoue avec « Accès refusé » si l'exe tourne. Ne pas fermer l'application : compiler avec `--target-dir target/v3`.
- Dans un heredoc Bash, les antislashs sont divisés par deux et certaines apostrophes cassent la commande. Pour un script, écrire un fichier.
- Les sources ont des fins de ligne mêlées (LF et CRLF) : un script qui cherche du texte sur plusieurs lignes doit les normaliser.
- Au repos, le plein écran plafonne à 30 images par seconde (`INTERVALLE_VAGUES`).
- `egui::Id::new` est déprécié dans egui 0.37 : utiliser `Id::unique`.
- La vérification des mises à jour lit `releases/latest` : une version n'est annoncée qu'une fois publiée.
- En plein écran, le launcher ne se ferme jamais après une partie : il revient sur le jeu.
- Ne jamais valider `Lancer` sur un jeu de démonstration qui pointe vers un vrai programme.

## Compact instructions

Lors d'une compaction, garder :

- les décisions prises et leur raison ;
- la liste des fichiers modifiés et non commités ;
- les tests qui échouent, avec le message exact ;
- les tâches en cours et l'étape suivante ;
- les mesures chiffrées, avant et après ;
- ce qui n'a pas été vérifié, à dire tel quel à l'utilisateur.

Abandonner : le contenu des fichiers lus, les sorties de compilation et les captures déjà analysées.
