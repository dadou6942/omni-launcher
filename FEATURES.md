# Omni Launcher : checklist anti-régression

Inventaire de la v2.2.0, dressé pour la refonte de l'interface. Aucune ligne de la partie 1 ne doit disparaître.

- **Bureau** : la fonctionnalité marche à la souris et au clavier dans la nouvelle interface.
- **Manette** : elle marche sans souris dans le mode plein écran.
- `[x]` : essayé dans l'application lancée.
- `[~]` : accessible dans l'interface et couvert par le code, mais pas essayé à l'écran.
- `[ ]` : pas encore accessible.

Aucune manette physique n'a servi aux essais : la colonne Manette a été testée au clavier, qui envoie les mêmes commandes. Le mapping des boutons est vérifié par des tests unitaires.

La colonne « Aujourd'hui » indique où se trouve la fonctionnalité dans la v2.2.0.

## 1. Fonctionnalités existantes

### Bibliothèque et affichage

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Vue icônes | Menu de vue | [x] | n/a |
| Vue jaquettes | Menu de vue | [x] | n/a |
| Vue liste (nom, collections, statut, temps de jeu, dernier lancement) | Menu de vue | [x] | n/a |
| Colonnes de liste masquées quand la fenêtre rétrécit | Vue liste | [~] | n/a |
| Section Favoris en tête de bibliothèque | Bibliothèque | [x] | [x] |
| Bannière « Reprendre » : dernier jeu lancé, bouton Jouer | Bibliothèque | [x] | [~] |
| Masquer la bannière « Reprendre » | Paramètres | [~] | [~] |
| Taille des tuiles réglable (90 à 220 px) | Paramètres | [~] | [~] |
| Compteur de jeux | En-tête | [x] | [~] |
| Bibliothèque vide : message et boutons d'ajout | Bibliothèque | [~] | [~] |
| Tri par nom | Menu de tri | [~] | [~] |
| Tri par dernier lancement | Menu de tri | [~] | [~] |
| Tri par date d'ajout | Menu de tri | [~] | [~] |
| Tri par temps de jeu | Menu de tri | [~] | [~] |
| Recherche instantanée sur le nom et les collections | En-tête | [~] | [x] |
| `Ctrl+F` place le curseur dans la recherche | Clavier | [~] | n/a |
| `Entrée` lance le premier résultat | Recherche | [~] | [~] |
| Flèches : déplacer la sélection dans la grille et la liste, `Entrée` lance | Bibliothèque | [~] | n/a |
| `Échap` efface la recherche | Recherche | [~] | [~] |
| Filtre par collection | Étiquettes | [x] | [x] |
| Filtre par statut | Étiquettes | [~] | [x] |
| Filtre « Favoris » | Plein écran | [~] | [x] |
| Infobulle du jeu (résumé, statut, collections, notes, chemin) | Survol | [~] | [~] |
| Pastille de statut sur la tuile | Tuile | [x] | [x] |
| Jeu introuvable signalé | Tuile, liste | [x] | [x] |

### Ajout de jeux

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Ajouter des jeux ouverts par un programme (émulateur, autre lanceur) : un jeu par fichier, lancé avec le fichier en argument ; jamais supprimé du disque | Paramètres, palette Ctrl+K, menu plein écran | [ ] | [ ] |
| Au démarrage, jeux apparus dans les dossiers déjà scannés : bandeau, import après confirmation | Démarrage, palette Ctrl+K | [ ] | [ ] |
| Ajouter un ou plusieurs `.exe` | Bouton | [~] | [~] |
| Glisser-déposer de `.exe` | Fenêtre | [~] | n/a |
| Glisser-déposer ou choisir un raccourci `.lnk` (le jeu ajouté est son `.exe` visé) | Fenêtre, Ajouter un jeu | [~] | [~] |
| Glisser-déposer d'un dossier (lance le scan) | Fenêtre | [~] | n/a |
| Glisser-déposer refusé tant qu'une fenêtre est ouverte | Fenêtre | [~] | n/a |
| Scanner un dossier | Bouton, Paramètres | [~] | [x] |
| Progression du scan et annulation | Fenêtre de scan | [~] | [~] |
| Bibliothèque Steam reconnue (`steamapps\common`) | Scan | [~] | [~] |
| Désinstalleurs, redistribuables et outils de plantage écartés | Scan | [~] | [~] |
| Dossier regroupant plusieurs jeux : chaque jeu détecté séparément | Scan | [~] | [~] |
| Exe principal pré-coché | Revue du scan | [~] | [x] |
| Revue : tout cocher, tout décocher, uniquement les principaux | Revue du scan | [~] | [x] |
| Revue : corriger les noms avant import | Revue du scan | [~] | [~] |
| Rescanner le dernier dossier | Barre du haut, Paramètres | [x] | [x] |
| Nouveaux jeux cherchés au démarrage dans les dossiers retenus : bandeau « N nouveaux jeux trouvés », rien d'importé sans accord | Bandeau, palette Ctrl+K, XMB : Paramètres, Bibliothèque | [ ] | [ ] |
| Tirer un jeu au hasard (parmi les jeux affichés) | Paramètres, palette Ctrl+K, XMB : Paramètres > Bibliothèque | [~] | [~] |
| Dernier dossier scanné affiché | Paramètres | [~] | [~] |

### Actions sur un jeu

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Jouer (double-clic, UAC géré) | Tuile, menu | [~] | [x] |
| Ouvrir l'emplacement | Menu du jeu | [~] | [~] |
| Favori : ajouter ou retirer | Menu du jeu, Y | [~] | [~] |
| Collections : y ranger un jeu, l'en retirer, reprendre une collection existante | Menu du jeu | [~] | [~] |
| Raccourcis du jeu sélectionné : F2 renommer, Suppr retirer, Ctrl+D favori, Menu ou Maj+F10 ses actions | Clavier, aide F1 | [~] | n/a |
| Sélection de plusieurs jeux : statut et collections d'un coup | Ctrl+clic et Maj+clic, bandeau, palette, XMB : actions du jeu > Ajouter à la sélection | [~] | [~] |
| Statut et notes | Menu du jeu | [~] | [~] |
| Renommer | Menu du jeu | [~] | [~] |
| Icône personnalisée et retour à l'icône d'origine | Menu du jeu | [~] | [~] |
| Jaquette et bannière | Menu du jeu | [~] | [~] |
| Arguments de lancement | Menu du jeu | [~] | [~] |
| Dossier de travail du jeu, et retour à celui de l'exécutable | Menu du jeu, palette Ctrl+K | [ ] | [ ] |
| Toujours jouer en administrateur (invite UAC) | Menu du jeu, palette Ctrl+K | [ ] | [ ] |
| Raccourci du jeu sur le Bureau (double-clic : `omni_launcher.exe --lancer <numéro>`, via l'instance déjà ouverte) | Menu du jeu, palette Ctrl+K | [ ] | [ ] |
| Année, genre, éditeur et description saisis à la main (absents de `config.json` tant qu'ils sont vides), cherchés par la recherche, tri par année | Menu du jeu, fiche, palette Ctrl+K | [ ] | [ ] |
| Retirer du launcher, avec confirmation | Menu du jeu | [~] | [~] |
| Supprimer du disque vers la corbeille, avec confirmation | Menu du jeu | [~] | [~] |
| Garde-fous de suppression et message de refus | Menu du jeu | [~] | [~] |
| Jeu ajouté à la main : seul son exe part à la corbeille | Menu du jeu | [~] | [~] |
| Dossiers du profil (Téléchargements, Documents…) et de Windows protégés | Menu du jeu | [~] | [~] |
| Jeu introuvable : localiser, retirer ou plus tard | Démarrage, vérification, lancement | [x] | [~] |
| Vérifier les jeux introuvables | Paramètres | [~] | [~] |
| Retirer tous les introuvables, avec confirmation | Paramètres | [~] | [~] |

### Parties et statistiques

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Réduction du launcher pendant une partie | Automatique | [~] | [x] |
| Mesure du temps de jeu, lanceurs intermédiaires compris | Automatique | [~] | [x] |
| Message si le jeu n'est pas détecté sous 90 s | Notification | [~] | [~] |
| Temps enregistré si le launcher ferme en pleine partie | Automatique | [~] | [~] |
| Retour ou fermeture à la fin de la partie (réglable) | Paramètres | [~] | [x] |
| Statistiques : total, 7 jours, parties, jeux joués | Vue Statistiques | [x] | [~] |
| Activité des 14 derniers jours | Vue Statistiques | [x] | [~] |
| Votre année : temps joué, parties, jeu et mois les plus joués (année en cours) | Vue Statistiques | [ ] | [ ] |
| Jeux les plus joués (un clic ouvre la fiche du jeu) | Vue Statistiques | [~] | [~] |
| Temps par collection | Vue Statistiques | [x] | [~] |
| Jeux jamais lancés | Vue Statistiques | [~] | [~] |
| Historique des parties d'un jeu : dernières parties et temps sur 7 et 30 jours | Fiche du jeu, palette, XMB : actions du jeu > Historique des parties | [~] | [~] |

### Collections, images et apparence

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Renommer une collection | Paramètres | [~] | [~] |
| Supprimer une collection | Paramètres | [~] | [~] |
| Icônes extraites des exe, cache disque, chargement en arrière-plan | Automatique | [~] | [~] |
| Vider le cache d'icônes | Paramètres | [~] | [~] |
| Recherche SteamGridDB et choix du bon jeu | Jaquette et bannière | [~] | [~] |
| Images personnelles (PNG, JPG, WebP) | Jaquette et bannière | [~] | [~] |
| Retirer une jaquette ou une bannière | Jaquette et bannière | [~] | [~] |
| Clé SteamGridDB, lien pour en obtenir une | Paramètres | [~] | [~] |
| Récupération groupée en tâche de fond : petite carte de progression, annulation (carte, palette, menu) ; rien ne bloque | Paramètres | [~] | [~] |
| Jaquette et bannière récupérées après un scan, si une clé est enregistrée | Revue du scan | [~] | [~] |
| 7 thèmes avec aperçu | Paramètres | [~] | [~] |
| Couleur d'accent libre et retour à celle du thème | Paramètres | [~] | [~] |
| Taille de l'interface (automatique en plein écran : 125 % sur un écran 1080p, jusqu'à 250 % ; ou 100 à 200 %) | Paramètres, Ctrl+K | [~] | [~] |
| Ouvrir le journal, copier le rapport de diagnostic, rejouer le dernier message | Paramètres, Données | [~] | [~] |
| Paramètres dans la palette : interrupteurs, style, boutons, accent prédéfini, taille des tuiles prédéfinie, collections, restauration, clé SteamGridDB | Ctrl+K | [~] | n/a |

### Données, système et mises à jour

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| Installer la mise à jour en un clic : téléchargement du `.exe` de la release du dépôt, ancien exemplaire gardé (`omni_launcher.ancien.exe`), redémarrage au choix | Paramètres, palette Ctrl+K, menu plein écran | [ ] | [ ] |
| Langue de l'interface : français ou anglais (menus, palette, messages, barre du bureau) | Paramètres, palette Ctrl+K, menu plein écran | [ ] | [ ] |
| `config.json` unique, écriture atomique | Automatique | [~] | [~] |
| Écriture de `config.json` dans un fil à part (le dernier enregistrement gagne ; attendue avant une copie de sécurité et à la fermeture) | Automatique | [ ] | [ ] |
| Migration depuis les anciennes versions | Automatique | [x] | [x] |
| Fichier corrompu mis de côté (`.bak` horodaté) | Automatique | [~] | [~] |
| Fichier d'une version plus récente laissé intact, écriture bloquée | Automatique | [~] | [~] |
| Fichier corrompu signalé au démarrage, sans copie quotidienne | Notification | [~] | [~] |
| Erreur qui bloque l'enregistrement : bandeau fermable, jamais effacé seul | Notification | [~] | [~] |
| Fichier enregistré par le Bloc-notes (BOM) accepté | Automatique | [~] | [~] |
| Une seule instance par dossier de données | Automatique | [~] | [~] |
| Plantage noté dans le journal | Automatique | [~] | [~] |
| Noms d'images importés validés | Automatique | [~] | [~] |
| Import : programmes autres qu'un `.exe` écartés, jeux à arguments ou à interpréteur signalés avant import | Import | [~] | [~] |
| Mode portable, repli sur `%APPDATA%` | Automatique | [~] | [~] |
| Copie quotidienne, 10 conservées | Automatique | [~] | [~] |
| Copie de sécurité avant remplacement | Automatique | [~] | [~] |
| Restaurer une sauvegarde, avec confirmation | Paramètres | [~] | [~] |
| Exporter la bibliothèque | Paramètres | [~] | [~] |
| Importer : fusionner ou tout remplacer | Paramètres | [~] | [~] |
| Ouvrir le dossier des données et celui des sauvegardes | Paramètres | [~] | [~] |
| Vérification des mises à jour, au démarrage et à la demande | Paramètres | [~] | [~] |
| Bouton « version disponible » | En-tête | [~] | [~] |
| Taille et position de la fenêtre mémorisées (dans `donneesenetre.ron`) | Automatique | [~] | n/a |
| Le menu XMB s'ouvre sur le dernier jeu lancé | Automatique | n/a | [~] |
| Exe unique, sans console, icône intégrée | Compilation | [x] | [x] |
| Notifications | Bas de fenêtre | [x] | [x] |
| Astuces | Paramètres | [~] | [~] |

### Plein écran actuel

| Fonctionnalité | Aujourd'hui | Bureau | Manette |
|---|---|---|---|
| `F11`, bouton 🎮 et Start | Bascule | [~] | [x] |
| Navigation à la croix et au stick, avec répétition | Plein écran | n/a | [~] |
| Navigation au clavier (flèches, `Entrée`, `Échap`, `F`, `Q`, `E`) | Plein écran | [~] | n/a |
| Commandes de la manette ignorées pendant une partie | Automatique | n/a | [~] |
| Détection de la manette et nom affiché | En-tête | n/a | [x] |
| Horloge | En-tête | n/a | [x] |
| Tuiles portrait dès qu'un jeu a une jaquette | Plein écran | n/a | [x] |
| Bannière du jeu sélectionné | Panneau bas | n/a | [x] |
| Détails : résumé, statut, collections, notes | Panneau bas | n/a | [x] |
| Glyphes Xbox ou clavier selon l'entrée | Barre d'aide | n/a | [x] |

## 2. Nouveautés demandées

### Socle

- [x] Design tokens centralisés dans un seul fichier
- [x] Couche métier séparée de l'interface, appelée par les deux modes
- [x] Animations de 150 à 250 ms, jamais bloquantes
- [x] Fluide au-delà de 500 jeux, listes virtualisées, images paresseuses
- [~] Toute fonctionnalité accessible en 2 actions maximum

### Mode bureau

- [x] Barre latérale repliable en rail d'icônes (Ctrl+B) : Bibliothèque, Récents, Favoris, Collections, Paramètres
- [x] Recherche toujours visible
- [x] Palette de commandes `Ctrl+K` avec toutes les actions
- [~] `Ctrl+K` ouvre aussi la palette en plein écran (clavier branché) ; `F1` et `Ctrl+F` restent au bureau
- [x] En plein écran XMB, la palette ouvre dans le menu les collections, le statut et les notes, les arguments, les images d'un jeu et le renommage d'une collection
- [x] Panneau de détail du jeu : lancer, ouvrir le dossier, modifier, retirer
- [x] Panneau de détail toujours en place (fenêtre assez large) : la grille ne bouge plus au clic
- [~] Doublons signalés dans l'aperçu du scan : listés grisés, avec leur nombre en tête de la revue
- [x] Raccourcis clavier documentés dans l'interface

### Mode plein écran XMB

- [x] Barre de catégories : Jeux, Récents, Favoris, Collections, Paramètres, Quitter
- [~] Collections intelligentes (Jamais lancés, À finir, Joués cette semaine, Terminés) : barre latérale, page Collections du XMB, palette ; pas dans la Grille
- [x] Liste verticale pour les menus, carrousel horizontal de jaquettes pour les jeux, élément focalisé agrandi avec nom et infos secondaires
- [x] Fond en vagues lié au thème, désactivable
- [~] Le fond s'immobilise après une minute sans entrée (clavier, souris, manette) et repart à la première
- [x] Horloge et barre d'aide des boutons
- [~] Mapping : A jouer, B retour, Y actions du jeu, X recherche, LB/RB catégories, LT/RT saut de lettre en lettre (ou de page en page hors du tri par nom), Start paramètres
- [~] Jeu fermé, launcher en attente : Guide, ou Select et Start ensemble, le ramènent devant (inactif tant que le jeu tourne)
- [x] Clavier virtuel
- [~] Clavier virtuel : Retour sur un texte modifié demande de confirmer avant de l'abandonner
- [~] Clavier virtuel : touche « 123 » pour les chiffres et symboles (@ # / \ : _ …), « abc » pour revenir
- [x] Navigateur de dossiers interne pour scanner à la manette
- [~] Glyphes Xbox et PlayStation
- [~] Paramètres entièrement utilisables à la manette (style XMB seulement)
- [x] Option « démarrer en plein écran »
- [~] Bascule automatique quand une manette est branchée (option)
- [x] Retour au focus sur le jeu quand il se ferme
- [~] Sons de navigation discrets, désactivables

## 3. Limites connues

- **Interface en anglais** : le menu plein écran, la palette Ctrl+K, les messages et la barre du bureau sont traduits ; les boîtes de dialogue, les cartes de Paramètres et certaines phrases composées restent en français. Un test garde les menus et la palette : une ligne ajoutée sans traduction le fait échouer.
- **Mise à jour en un clic** : le fichier téléchargé est contrôlé (adresse du dépôt, taille, en-tête de programme Windows) mais pas signé : la release ne publie pas d'empreinte. Le remplacement n'a pas été essayé avec une vraie release.
- **Raccourci de jeu** : il vise l'exécutable du launcher à l'endroit où il se trouve ; déplacer le launcher le casse.
- **Captures d'écran du README** : à ajouter dans `docs/captures/` (vue jaquettes avec le panneau de détail, vue liste, palette, carrousel, clavier virtuel).

- **Manette physique** : une manette branchée a été détectée et a affiché les boutons PlayStation automatiquement, mais les parcours complets ont été testés au clavier.
- **Son** : le code est testé, mais personne n'a écouté le résultat.
- **Statistiques en plein écran** : l'activité des 14 derniers jours est un total, sans le graphique du mode bureau.
- **Fenêtres externes** : « Ouvrir l'emplacement », « Ouvrir le dossier » et « Obtenir une clé » ouvrent l'Explorateur ou le navigateur, qui se pilotent à la souris.
- **Mode bureau à la manette** : seul Start est actif, il ouvre le plein écran.
- **Palette Ctrl+K** : la couleur d'accent libre (sélecteur ou code hexadécimal), le curseur de taille des icônes et la saisie de la clé SteamGridDB ne s'y font pas : la palette propose les valeurs prédéfinies et mène aux Paramètres pour la clé.
- **Style Grille à la manette** : il reste simple (lancement, filtres Tous, Favoris, Récents, statuts et collections, Y pour les actions d'un jeu dont le favori). Le bouton Menu (`P` au clavier) ouvre le menu XMB par-dessus, pour les paramètres, le scan, les options d'un jeu et les collections intelligentes ; Retour ramène à la grille. Les questions (jeu introuvable, retirer, déjà lancé…) et la revue d'un scan s'y affichent aussi, pour y répondre à la croix et à A. Retour sur la grille demande confirmation avant de quitter le plein écran.
- **SteamGridDB** : le téléchargement avec une vraie clé n'a pas été essayé.
