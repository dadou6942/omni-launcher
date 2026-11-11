---
name: publier-release
description: Publie une nouvelle version d'Omni Launcher sur GitHub. À utiliser quand l'utilisateur demande une release.
---

# Publier une release

1. Passer `version` dans `Cargo.toml` et le badge du README au nouveau numéro.
2. Vérifier les tests et leur code de sortie, puis compiler :

   ```bash
   cargo test -q
   cargo build --release -q
   ```

   Si l'exe est verrouillé, ne pas fermer l'application : utiliser `--target-dir target/v3`.

3. Écrire les notes à côté du dépôt, dans `../RELEASE_NOTES_vX.Y.Z.md`.
4. Commiter, créer le tag annoté et pousser `main` et le tag.
5. Publier :

   ```bash
   gh release create vX.Y.Z <exe> --verify-tag --latest --title "Omni Launcher X.Y.Z" --notes-file ../RELEASE_NOTES_vX.Y.Z.md
   ```

6. Contrôler que `gh api repos/dadou6942/omni-launcher/releases/latest --jq .tag_name` renvoie la bonne version : c'est ce que lit la vérification des mises à jour de l'application.
