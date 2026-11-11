---
name: tester-interface
description: Lance Omni Launcher sur une bibliothèque fictive, le pilote au clavier et à la souris, prend des captures et mesure le processeur. À utiliser pour vérifier un changement d'interface.
---

# Tester l'interface

Les scripts de ce dossier travaillent sur une copie de l'exe dans le dossier temporaire de la session. Ils ne touchent jamais à la vraie bibliothèque.

1. Compiler, puis créer la bibliothèque fictive :

   ```bash
   python demo.py <dossier_temp> <Grille|Jaquettes|Liste> <chemin_exe>
   ```

   `demo2.py <dossier_temp>` ajoute un dossier à scanner et un jeu qui se ferme tout seul.

2. Piloter et capturer :

   ```bash
   powershell -NoProfile -File pilote.ps1 -Exe <exe> -Dossier <captures> -Attente 3 -Etapes "k:122;w:2000;s:capture"
   ```

   Étapes : `c:x,y` clic, `r:x,y` clic droit, `m:x,y` survol, `k:VK` touche, `K:VK` Ctrl+touche, `t:texte`, `s:nom` capture, `w:ms` attente.

   Touches utiles : 122 F11, 13 Entrée, 27 Échap, 37 à 40 flèches, 70 F, 80 P, 81 Q, 69 E, 82 R.

3. Mesurer avec une grande bibliothèque :

   ```bash
   python perf.py <dossier_temp> <chemin_exe> 1000 x
   ```

   L'argument final démarre en plein écran. Repère : moins de 10 % d'un cœur au repos.

## Précautions

- Le pilote déplace la vraie souris pendant quelques secondes.
- Ne pas valider `Lancer` sur un jeu de `demo.py` : il pointe vers le Bloc-notes, qui resterait ouvert.
- Vérifier que l'exe testé est bien le dernier compilé : une compilation refusée laisse l'ancien en place.
