# Passation

État au 15 décembre 2026.

## État actuel

- Version **3.0.0** publiée : [release](https://github.com/dadou6942/omni-launcher/releases/tag/v3.0.0), tag `v3.0.0`, commit `603b832`, branche `main`.
- Le code est entièrement commité, branche `refactor/optimisation` (pas encore fusionnée dans `main`, rien n'est publié depuis la v3.0.0). 211 tests passent, 4 sont ignorés par défaut (réseau et mesures).
- `gh` est installé et connecté au compte `dadou6942`.

## Ce qui vient d'être fait

1. **v2.2** : jaquettes et bannières (SteamGridDB), vue liste, « Joués récemment », notes et statut, vérification des mises à jour.
2. **v3.0** : nouvelle interface sur egui. Mode bureau (barre latérale, palette `Ctrl+K`, panneau de détail). Plein écran XMB entièrement utilisable à la manette (clavier virtuel, navigateur de fichiers, sons, glyphes Xbox et PlayStation). Le style Grille est limité au lancement, aux favoris et aux filtres.
3. **Couche métier** extraite dans `src/bibliotheque.rs`, design tokens dans `src/theme.rs`.
4. **Carrousel horizontal** de jaquettes pour les listes de jeux, défilement au ressort amorti, icônes de la barre centrées.
5. **Installation d'ECC** (plugin global, hooks standard, règles common, rust, python, typescript), puis désactivation sur ce projet pour alléger le contexte. `rust-reviewer` est gardé dans `.claude/agents/`.

## Décisions prises

- **egui conservé** plutôt que Slint ou Tauri : aucune réécriture métier, exe unique, dessin libre pour les vagues.
- **Collections = tags** : le format de `config.json` ne change pas.
- **Grille plein écran** gardée en option de style.
- **Start** ouvre les Paramètres en XMB, et le plein écran depuis le bureau. La sortie passe par la catégorie Quitter ou `F11`.
- **Sons générés** en WAV et joués par l'API Windows : pas de dépendance audio.
- **En plein écran, le launcher ne se ferme jamais** à la fin d'une partie, même si l'option est cochée.
- **Clé SteamGridDB** hors de `config.json`, dans `donnees/cle_steamgriddb.txt`.
- **Grandes jaquettes** : 12 au maximum en mémoire vidéo, demandées seulement à l'arrêt du défilement.

## Non vérifié

- Téléchargement SteamGridDB avec une vraie clé.
- Fluidité du défilement ressentie à la manette : le lissage est testé par le calcul.
- Son réel des effets de navigation.
- 91 lignes de `FEATURES.md` marquées `[~]` : accessibles, pas essayées à l'écran.

## Prochaines étapes possibles

- Ajouter de vraies captures dans `docs/captures/` et les référencer dans le README.
- Faire un essai complet avec une manette et cocher `FEATURES.md`.
- Intégration Steam (manifestes `.acf`, lancement `steam://`), proposée mais jamais demandée.
- Finir le plan d'optimisation : voir `PLAN.md` (étapes restantes et décisions en attente).
- Publier la branche : rien n'est poussé ni publié sans accord explicite.

## Fichiers clés

`src/app.rs`, `src/app/xmb.rs`, `src/app/xmb/pages.rs`, `src/bibliotheque.rs`, `src/theme.rs`, `FEATURES.md`, `README.md`, `docs/ARCHITECTURE.md`.

Les notes de la release sont dans `../RELEASE_NOTES_v3.0.0.md`, hors du dépôt.
