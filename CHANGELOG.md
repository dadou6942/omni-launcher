# Journal des modifications

## 3.1.2

Points retenus du troisième audit (28 décembre 2026) : lancer un jeu depuis Windows, émulateurs, mise à jour en un clic, interface en anglais, bilan de l'année.

### Ajouté

- Au démarrage, le launcher cherche dans les dossiers déjà scannés les jeux apparus depuis la dernière fois, sans rien bloquer ni afficher de fenêtre. S'il en trouve, un bandeau le dit (« 3 nouveaux jeux trouvés dans vos dossiers ») avec un bouton pour les voir ; rien n'est importé sans votre accord. Un disque débranché ne dit rien. L'entrée reste dans la palette Ctrl+K et dans le menu plein écran (Paramètres, Bibliothèque).
- Dossier de travail et « toujours jouer en administrateur » pour chaque jeu, dans le menu du jeu, la palette et le menu plein écran. Si le dossier choisi a disparu, le lancement est refusé avec un message. Ces deux choix ne s'écrivent dans `config.json` que lorsqu'ils sont faits : les fichiers existants restent identiques.
- Statistiques : « Votre année » (année en cours) donne le temps joué, le nombre de parties et de jeux, le jeu et le mois les plus joués, au bureau comme en plein écran. Seules les parties encore retenues y figurent (les plus anciennes sont oubliées au-delà de 1000 par jeu).

- Lancer un jeu depuis Windows : « Raccourci sur le Bureau » (menu du jeu, palette, menu plein écran) crée un raccourci qui ouvre le launcher sur ce jeu. Si le launcher est déjà ouvert, il lance le jeu sans ouvrir de seconde fenêtre. Le programme accepte `--lancer <numéro>` en ligne de commande.
- Émulateurs et autres lanceurs : « Ajouter avec un programme » choisit le programme, puis un ou plusieurs fichiers de jeu ; chacun devient un jeu lancé avec son fichier. Supprimer un tel jeu du disque est refusé (le programme partirait à la corbeille) ; le fichier introuvable refuse le lancement avec un message.
- Année de sortie, genre, éditeur et description d'un jeu, saisis à la main (menu du jeu, fiche, menu plein écran, palette). La recherche trouve aussi par genre, éditeur et année, et un tri « Année de sortie » met les plus récents en tête. Ces champs ne s'écrivent dans `config.json` que renseignés.
- Mise à jour en un clic : « Installer la mise à jour » télécharge le `.exe` de la release (adresse du dépôt, taille et en-tête contrôlés), garde l'ancien à côté (`omni_launcher.ancien.exe`), puis propose de redémarrer. Rien n'est téléchargé sans votre demande.
- Langue de l'interface : français (par défaut) ou anglais, dans Paramètres, Apparence, dans la palette et dans le menu plein écran. Le menu plein écran, la palette, les messages et la barre du bureau sont traduits ; le reste de l'interface reste en français pour l'instant. Le réglage n'est écrit dans `config.json` que si l'anglais est choisi.

- Licence MIT : fichier `LICENSE`, mention dans le README et dans `Cargo.toml`.

### Corrigé

- Restaurer une sauvegarde passe par les mêmes contrôles qu'un import : un jeu dont le programme n'est pas un .exe est écarté, avec un message.
- Import : un jeu dont le programme (ou le dossier à supprimer) est sur le réseau (\\serveur\partage) est signalé avant l'import, au même titre qu'un interpréteur de commandes ou des arguments. Le texte de l'avertissement change en conséquence.

### Modifié

- L'enregistrement de `config.json` se fait dans un fil à part : l'interface n'attend plus la copie, l'écriture et la synchronisation disque. Si plusieurs enregistrements se suivent, seul le dernier est écrit. Les copies de sécurité, la fermeture du launcher et le remplacement de la bibliothèque attendent que tout soit écrit. Le format et l'emplacement du fichier ne changent pas.
- La revue d'un scan dit combien de jeux sont déjà dans la bibliothèque (ils restent listés, grisés). Quand un scan ne trouve que des jeux déjà présents, le message dit combien.
- Interne : les tests de `bibliotheque`, `config`, `scan` et `icons` sont dans des fichiers voisins, et les garde-fous de suppression, les emplacements des données, le lancement des parties et les boîtes de dialogue de la fiche sont dans leurs propres modules. Aucun changement visible.
- `docs/ESSAIS_MANETTE.md` est réduit à sept essais.

## 3.1.1

Points de priorité moyenne et basse du second audit (18 décembre 2026), et un correctif du clignotement de la fenêtre.

### Ajouté

- Supprimer un jeu : si la corbeille ne peut pas garder le dossier (disque sans corbeille, dossier plus gros qu'elle), la confirmation le dit et le bouton devient « Effacer définitivement ».
- Jeu relocalisé : si d'autres jeux introuvables du même ancien dossier se trouvent au même endroit relatif du nouveau, le launcher propose de les réparer d'un coup.
- Fiche d'un jeu jamais détecté : « Programme suivi » et « Dossier suivi » (menu du jeu, palette, menu plein écran) choisissent ce qui compte comme « le jeu tourne » ; « Suivi automatique » revient au réglage par défaut. Un champ facultatif « suivi » apparaît alors dans config.json.
- Raccourcis .lnk : déposés ou choisis (bureau et plein écran), ils ajoutent le .exe qu'ils visent ; un raccourci sans .exe lisible est refusé avec un message.
- Grille : filtre « Récents » (le dernier joué en tête), et la grille s'ouvre sur le dernier jeu joué.
- Statistiques : un clic sur un jeu du classement ou de « Jamais lancés » ouvre sa fiche dans la bibliothèque.

### Modifié

- Grille : Y (F au clavier) ouvre les actions du jeu, comme au menu XMB, au lieu de basculer le favori ; le favori s'y règle depuis cette page.
- Clavier virtuel : Retour demande avant de jeter un texte modifié (un second Retour abandonne, tout autre bouton continue).
- Ajout d'un jeu (fichier, déposé ou revue d'un scan) : le jeu est sélectionné et amené à l'écran dans tous les modes, même si la section ou la recherche le cachait.
- Récupération des images : si le nom du jeu ne donne rien, le nom de son dossier est essayé ; une image dont le titre ne ressemble pas au jeu est gardée mais signalée « À vérifier » dans le bilan.
- Réglage de la taille des tuiles : valeur entière (« 140 px »), et le titre « Collections » de la barre latérale est discret quand il n'ouvre rien.

### Corrigé

- Fenêtre qui s’assombrissait par à-coups au passage de la souris : une image présentée avant le dessin montre désormais le fond du thème, et plus un voile presque noir.
- Une partie non détectée ne ferme plus le launcher quand « Fermer le launcher à la fin de la partie » est coché : le message qui l'explique reste lisible.
- « Jeux trouvés » : le bouton Annuler pose la même question qu'Échap avant de perdre des noms corrigés.
- Un scan dont le fil s'arrête sans conclure ne laisse plus « Scan en cours… » affiché : un message demande de le relancer.
- Importer ou restaurer une bibliothèque est refusé pendant une partie (le temps de jeu serait allé à un autre jeu), et un échec de la copie de sécurité n'est plus suivi de « Bibliothèque importée ».
- Fermer le launcher attend jusqu'à 3 secondes la réparation des dossiers de collections d'une ancienne configuration, au lieu de la perdre.
- Choisir une jaquette ou une bannière à la main ne fige plus l'interface : la lecture de l'image se fait dans un fil.
- Un jeu retiré de la bibliothèque ne revient plus coché au prochain scan : il est rangé avec les fichiers ignorés (annuler le retrait ou le rajouter à la main l'en sort).
- Un dossier scanné n'est retenu par « Rescanner » qu'une fois qu'un import en est issu : un scan sans import ne le mémorise plus.
- Un dossier à scanner que le système refuse de lire est signalé (« Dossier illisible »), au lieu de passer pour « Aucun nouveau jeu trouvé ».
- Vider le cache d'icônes dit combien d'éléments n'ont pas pu être effacés, au lieu d'annoncer un cache vidé.

## 3.1.0

Optimisation interne, les points retenus de l'audit d'usage du 16 décembre 2026, puis ceux de priorité haute du second audit (18 décembre).

### Plus rapide

- Statistiques : le calcul d'activité ne convertit plus que les sessions de la période affichée (90 ms à 0,6 ms sur 1 000 jeux de 200 sessions).
- Bibliothèque : filtrage, tris et favoris recalculés deux à trois fois plus vite.
- Jaquettes et bannières : la version réduite est gardée dans `cache_icones` (26,7 ms à 3,3 ms par image après le premier affichage).
- Grille plein écran : les jeux hors de l'écran ne sont plus copiés à chaque image.
- Dialogues « Retirer les introuvables » et « Importer » : plus d'accès disque ni de comparaison à chaque image.
- Retrait groupé des jeux introuvables : une seule écriture de `config.json`.

### Modifié

- Menu XMB : une confirmation s'ouvre sur « Annuler », sous sa question et ce qui sera perdu, toujours affichés. Un appui de trop ne retire et ne supprime plus rien.
- Grille plein écran : le bouton Menu (P au clavier) ouvre le menu XMB, et Retour ramène à la grille. Une grille vide explique quoi faire.
- Nouvelle installation : au bureau, le launcher reste ouvert après une partie. Une installation existante garde son réglage.
- SteamGridDB : choisir un résultat demande avant de remplacer une jaquette ou une bannière déjà là, et peut n'ajouter que l'image manquante.
- Export : un dossier daté contient la bibliothèque et toutes ses images (icônes choisies, jaquettes, bannières). L'import les reprend ; un ancien fichier .json seul reste accepté.
- Menu XMB, bibliothèque vide : le curseur démarre sur « Ajouter un jeu ».
- Menu XMB d'un jeu : chaque ligne montre sa valeur (statut, notes, tags, images, arguments). « Trier la bibliothèque » n'y figure plus ; le tri reste dans Paramètres, Bibliothèque.
- Menu XMB : choisir un fichier ou un dossier commence dans le dernier dossier utilisé. Retour remonte de dossier en dossier jusqu'aux lecteurs.
- Statuts : l'infobulle d'un jeu nomme toujours sa pastille, et « À jouer » n'a plus la même couleur que « Aucun statut ».
- Menu XMB : les lignes qui ouvrent une fenêtre Windows ou le navigateur préviennent qu'il faudra la souris.
- « Jeu au hasard » propose le jeu tiré, avec « Jouer », « Un autre » et « Annuler », au lieu de le lancer aussitôt.
- Un seul mot, « Collections », au lieu de « Tags » et « Collections ». Déplié, le titre « Collections » de la barre latérale n'ouvre plus la première collection.
- Menu XMB : les collections « À finir » et « Terminés » ne doublent plus les listes des statuts « En cours » et « Terminé ».
- Plein écran : avec la taille « Automatique », tout est 25 % plus grand pour être lu de loin (125 % sur un écran 1080p, jusqu'à 250 % en 4K).
- Un seul mot par chose : « Jouer » (plus « Lancer »), « Paramètres » (plus « Réglages » ni « Configuration »), « tuiles » pour leur taille, et « Actions » pour le bouton Y, que les manettes PlayStation ne confondent plus avec leur bouton Options.
- En Grille, les questions (jeu introuvable, retirer, déjà lancé…) et la revue d'un scan s'affichent dans le menu et se répondent à la croix et à A ; Retour demande confirmation avant de quitter le plein écran.
- La récupération des images (SteamGridDB) tourne en tâche de fond : une petite carte en bas à droite remplace la fenêtre qui bloquait tout. Elle s'annule depuis la carte, la palette ou le menu plein écran.

### Corrigé

- Un `config.json` présent mais illisible (verrouillé, mal encodé) n'est plus remplacé par une bibliothèque vide.
- « Supprimer du disque » : si la mise à la corbeille échoue, le jeu reste dans la bibliothèque.
- Une erreur d'enregistrement n'est plus recouverte par le message qui suit.
- En plein écran XMB, les commandes de la palette « tags », « statut et notes », « arguments », « jaquette et bannière » et « renommer un tag » mènent à la page ou au clavier virtuel du menu. Elles ouvraient une page vide ou une fenêtre invisible qui bloquait la palette.
- En plein écran, la taille d'interface « Automatique » n'oscille plus entre plusieurs valeurs sur un écran 1440p.
- Scan : un jeu dont le nom contient par hasard « unins » (RunInShadows), « elevate » ou « reporter » n'est plus écarté. Les fichiers encore ignorés sont listés à part, et on peut les importer.
- Grille plein écran : effacer une lettre dans un champ de texte ne ferme plus la fenêtre.
- Palette en plein écran : les commandes « nom du jeu : … » portent sur le jeu affiché, plus sur celui sélectionné au bureau.
- Palette au menu XMB : « Aller à », les collections, les statistiques, les paramètres, la clé SteamGridDB, renommer un jeu, ajouter, scanner, exporter et importer mènent à la page du menu. En Grille, les commandes sans effet ne sont plus proposées.
- Menu XMB : Échap ou B, hors de toute page, propose de revenir au bureau ou de quitter. L'aide en bas de l'écran l'indique.
- Statut et notes : Échap ou un clic à côté enregistre ce qui a été tapé. « Annuler » ferme sans enregistrer.
- Fiche d'un jeu : « aujourd'hui » et « il y a 11 mois » ne sont plus coupés.
- Un jeu marqué « Introuvable » perd cette marque dès qu'on le lance et que son exécutable est de retour.
- La recherche ignore les accents partout, comme la palette : « pokemon » trouve « Pokémon ».
- Plein écran : une erreur qui reste affichée se ferme avec A ou B (Entrée ou Échap).
- Revue d'un scan au menu XMB : chaque ligne montre le nom du fichier, et la barre d'aide annonce « Renommer ».
- Revue d'un scan au menu XMB : « Importer » n'agit plus quand rien n'est coché.
- Scan : les exécutables laissés décochés à l'import ne reviennent plus cochés ; ils restent consultables dans « Fichiers ignorés ». Un jeu déjà là par un autre de ses exécutables n'est plus proposé en double.
- Glisser-déposer : un message dit ce qui n'a pas été pris (raccourci, autre fichier, dossiers en trop) et quoi déposer à la place.
- Entrée ne lance plus le jeu sélectionné depuis Paramètres ou Statistiques.
- Couleur d'accent : une couleur trop pâle (ou trop sombre) pour le thème choisi est ajustée juste assez pour rester lisible.
- Astuces et README : options, recherche et catégories décrites telles qu'elles sont dans la Grille, et ce qui part vraiment à la corbeille.
- « Jeux trouvés » se ferme avec Échap, en demandant d'abord si des noms ont été corrigés.
- Plein écran : après un ajout, le message ne propose plus un clic droit mais le bouton d'options.
- Renommer un jeu au bureau : un clic ailleurs garde le nom tapé (Échap annule), et la liste défile jusqu'au champ, même depuis la palette pour un jeu caché par la recherche.
- Échap dans un champ (recherche, renommage) ne ferme plus aussi la fiche du jeu.
- Le tri par nom range les noms accentués avec leur lettre : « Élan » parmi les E, et non plus après Z.
- Les collections accentuées se rangent aussi avec leur lettre : « Énigmes » parmi les E, et non plus après Z.
- Un exécutable posé à côté de sous-dossiers de jeux ne reçoit plus le dossier entier comme dossier à supprimer, et un dossier qui réunit plusieurs jeux ne part plus à la corbeille d'un coup.

### Ajouté

- Journal de diagnostic `omni_launcher.log` dans le dossier des données, archivé au-delà de 256 Ko.
- Retirer un jeu : la confirmation liste ce qui sera effacé (temps de jeu, notes, tags, images) et le retrait s'annule, par le bouton du message, par `Ctrl+Z`, par la palette ou dans Paramètres, Bibliothèque en plein écran. Les images ne partent qu'au retrait suivant ou à la fermeture.
- « Changer l'exécutable » sur chaque jeu (clic droit, menu XMB, palette) : le temps de jeu, les tags et les notes sont gardés.
- Plein écran : les gâchettes basses (LT / RT, L2 / R2) ou Page préc. / suiv. sautent de lettre en lettre, ou d'une page quand la liste n'est pas triée par nom. Q et E changent toujours de catégorie.
- « Rescanner » parcourt tous les dossiers de jeux déjà scannés, sur plusieurs disques. Paramètres, Bibliothèque les liste et permet d'en oublier un. Un dossier introuvable est signalé.
- Temps de jeu : il se corrige à la main (fiche, clic droit, palette et options du jeu en plein écran), quand une partie a été mal comptée.
- Recherche d'images : chaque jeu proposé par SteamGridDB montre sa jaquette et son année avant le choix, au bureau comme en plein écran.
- Fiche d'un jeu : ses arguments de lancement sont affichés.
- Bibliothèque vide : « Restaurer ma bibliothèque » reprend une sauvegarde ou un export, au bureau et au menu XMB.
- Un jeu ajouté à la main reçoit aussi sa jaquette et sa bannière, si une clé SteamGridDB est enregistrée.
- Sélection de plusieurs jeux (Ctrl+clic, Maj+clic) pour leur donner un statut ou une collection d'un coup : bandeau au bureau, palette, et « Ajouter à la sélection » dans les options d'un jeu en plein écran.
- Raccourcis du jeu sélectionné au bureau : F2 renommer, Suppr retirer, Ctrl+D favori, Menu ou Maj+F10 ses actions. L'aide F1 les liste tous.
- Historique des parties d'un jeu : les cinq dernières et le temps joué sur 7 et 30 jours dans sa fiche, toutes dans une fenêtre (palette, lien de la fiche) ou dans ses actions au menu XMB.
- Un jeu lancé depuis le launcher est marqué « Lancé » (tuile, liste, fiche, menu XMB, Grille), et le relancer demande d'abord confirmation au lieu d'ouvrir une seconde copie.
- Quand un jeu lancé d'ici est fermé, le bouton Guide ou Select et Start ensemble ramènent le launcher devant sans attendre la fin de la détection.
- docs/ESSAIS_MANETTE.md : liste d'essais à faire à la manette sur la télévision (veille, droits administrateur, manette muette au retour d'un jeu, nouveautés).

### Interne

- `app.rs`, `xmb.rs` et `pages.rs` découpés en modules plus courts ; une fonction par boîte de dialogue.
- Code formaté avec `cargo fmt`.
- Actions communes au bureau et au plein écran écrites une seule fois (restauration, import, tags).
- Polices, rayons et largeurs nommés dans `theme.rs`.
- 41 tests ajoutés, dont le format exact de `config.json`, le contenu des menus du plein écran et les commandes de la palette.

## 3.0.0

Nouvelle interface : mode bureau (barre latérale, palette `Ctrl+K`, panneau de détail) et plein écran XMB utilisable à la manette.

## 2.2.0

Jaquettes et bannières, vue liste, « Joués récemment », notes et statut, vérification des mises à jour.

## 2.1.0

Temps de jeu, statistiques, tags, sauvegardes, mode manette et thèmes.

## 2.0.0

Réécriture complète en Rust.
