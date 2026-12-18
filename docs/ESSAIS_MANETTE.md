# Essais à la manette, sur la télévision

Ces essais ne se font pas depuis un PC de bureau : il faut la manette et la télé.
Marque chaque ligne `[x]` si ça marche, `[!]` si ça pose problème (avec une phrase :
ce que tu as fait, ce qui s'est passé). Je corrigerai à partir de tes notes.

Avant de commencer : version à jour (`target\release\omni_launcher.exe`), manette
branchée avant de lancer le launcher, plein écran en style **XMB** puis refaire la
série marquée « Grille » avec le style **Grille** (Paramètres, Plein écran).

## 1. Les trois cas qui m'inquiètent

### 1.1 La télé qui s'endort pendant la navigation
- [ ] Laisser le launcher ouvert sans toucher à rien jusqu'à la mise en veille de la
      télé (ou la couper), la rallumer : l'image revient, la manette répond encore.
- [ ] Même chose pendant qu'un jeu est lancé : au réveil, le launcher est-il toujours
      derrière, ou a-t-il disparu ?
- [ ] La manette se met en veille (bouton Guide long) puis se réveille : le launcher
      la retrouve sans rien faire ?

### 1.2 Un jeu qui demande les droits administrateur
- [ ] Lancer un jeu qui affiche l'invite Windows (UAC) : l'invite apparaît-elle
      devant le launcher, et peut-on y répondre à la manette ou faut-il le clavier ?
- [ ] Après avoir accepté, le jeu démarre-t-il bien, et le launcher se réduit-il ?
- [ ] À la fin de la partie, le temps de jeu est-il compté (Actions, Historique) ?

### 1.3 La manette sans effet au retour d'un jeu
- [ ] Lancer un jeu, le quitter : au retour du launcher, A, B, la croix répondent-ils
      tout de suite ?
- [ ] Si non, combien de temps avant que ça réponde, et un clic de souris ou une
      touche du clavier change-t-il quelque chose ?
- [ ] Même essai après une partie très courte (jeu fermé en quelques secondes).
- [ ] Même essai quand le jeu s'est fermé tout seul puis relancé.

## 2. Ce qui vient d'être ajouté

### 2.1 Un jeu déjà lancé
- [ ] Lancer un jeu, rappeler le launcher (voir 2.2), relancer le même jeu : une
      question « tourne déjà » s'affiche, avec « Lancer quand même » et « Annuler ».
- [ ] La mention « Lancé » apparaît sur la fiche du jeu (XMB : sous le nom ; Grille :
      dans le panneau du bas).
- [ ] A sur « Annuler » ferme la question sans rien lancer.

### 2.2 Rappeler le launcher quand le jeu est fermé
- [ ] Jeu fermé mais launcher encore en attente (jusqu'à 90 secondes) : le bouton
      **Guide**, ou **Select + Start** ensemble, ramène le launcher devant.
- [ ] Pendant que le jeu tourne vraiment, ces boutons ne font **rien** au launcher
      (la manette reste au jeu).
- [ ] Select seul, Start seul : pas de rappel (Start seul ouvre le menu comme avant).

### 2.3 Grille : questions et sortie
- [ ] « Jeu introuvable » (déplacer l'exécutable d'un jeu, le lancer) : la question
      s'affiche dans le menu, la croix et A y répondent (Localiser, Retirer, Plus tard).
- [ ] Retirer un jeu : la question se répond à A / B, et B ramène sur la grille.
- [ ] B sur la grille ne quitte plus le plein écran d'un coup : une page « Quitter ? »
      propose « Revenir au mode bureau ». Un second B revient à la grille.
- [ ] Le bas de l'écran de la grille indique « Quitter » pour B.

### 2.4 Récupération des images en tâche de fond
- [ ] Lancer « Récupérer les images manquantes » (Paramètres, Images) avec une clé :
      une petite carte de progression apparaît en bas à droite, et le menu reste
      utilisable pendant ce temps.
- [ ] Le menu propose « Annuler la récupération des images » tant que ça tourne.
- [ ] En fin de récupération, un message dit combien de jeux ont des images.

## 3. À noter pendant les essais
- Modèle de manette (Xbox, PlayStation, autre) et connexion (câble, Bluetooth, dongle) :
- Télévision / sortie (HDMI, résolution) :
- Autre chose qui t'a surpris :
