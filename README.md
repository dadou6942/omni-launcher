# Omni Launcher

Un lanceur de jeux léger pour Windows : vos `.exe` dans une bibliothèque claire à la souris, et un carrousel de jaquettes à la manette.

Écrit en Rust avec [egui](https://github.com/emilk/egui) : un seul exécutable autonome, sans rien à installer.

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)
![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-lightgrey?logo=windows)
![Version](https://img.shields.io/badge/version-3.1.0-blue)

## Captures

Prises sur une bibliothèque fictive, avec la skill `tester-interface`.

**Vue jaquettes avec le panneau de détail**

![Vue jaquettes](docs/captures/bureau-jaquettes.png)

**Vue liste**

![Vue liste](docs/captures/bureau-liste.png)

**Palette de commandes (`Ctrl+K`)**

![Palette de commandes](docs/captures/palette.png)

**Carrousel du plein écran**

![Plein écran](docs/captures/plein-ecran.png)

**Clavier virtuel**

![Clavier virtuel](docs/captures/clavier-virtuel.png)

## Fonctionnalités

- **Mode bureau** : barre latérale repliable, recherche toujours visible, palette de commandes `Ctrl+K`, panneau de détail du jeu.
- **Plein écran à la manette** : carrousel de jaquettes, catégories, clavier virtuel, navigateur de dossiers, boutons Xbox ou PlayStation selon la manette. Un style en grille est aussi proposé : lancement, favoris et filtres, avec le menu complet à un bouton.
- **Scan de dossier** : propose les exécutables trouvés, pré-coche le plus probable, écarte désinstalleurs et redistribuables, reconnaît les bibliothèques Steam (`steamapps\common`) et les dossiers qui regroupent plusieurs jeux.
- **Trois vues** : icônes, jaquettes ou liste détaillée. Tri par nom, dernier lancement, date d'ajout ou temps de jeu.
- **Organisation** : favoris, collections, statut et notes par jeu, recherche sur le nom et les collections.
- **Jaquettes et bannières** : téléchargées depuis [SteamGridDB](https://www.steamgriddb.com) avec votre clé d'API, ou choisies parmi vos images.
- **Temps de jeu** : mesuré automatiquement, avec statistiques (total, 7 jours, activité des 14 derniers jours, jeux les plus joués, temps par collection), et l'historique des parties de chaque jeu dans sa fiche.
- **Sauvegardes** : une copie par jour (10 conservées), restauration, export et import, images comprises.
- **Suppression sécurisée** : le jeu part à la corbeille, avec des garde-fous.
- **Apparence** : 7 thèmes, couleur d'accent libre, taille des tuiles réglable.
- **Mises à jour** : le launcher signale une nouvelle version publiée. Il ne télécharge et n'installe rien de lui-même.

La liste complète est dans [FEATURES.md](FEATURES.md).

## Installation

Téléchargez `omni_launcher.exe` depuis la [dernière release](https://github.com/dadou6942/omni-launcher/releases/latest) et lancez-le. L'exécutable est autonome et peut être placé n'importe où, clé USB comprise.

Pour mettre à jour, remplacez l'ancien exécutable sans toucher au dossier `donnees` à côté de lui : votre bibliothèque est reprise telle quelle.

## Utilisation

| Action | Geste |
|---|---|
| Jouer à un jeu | Double-clic sur sa tuile |
| Voir le détail d'un jeu | Clic sur sa tuile |
| Ouvrir le menu d'un jeu | Clic droit sur sa tuile |
| Donner un statut ou une collection à plusieurs jeux | `Ctrl+clic` ou `Maj+clic` sur les jeux, puis le bandeau au-dessus de la liste |
| Ajouter un jeu | **+ Ajouter un jeu**, ou glisser-déposer un `.exe` |
| Importer un dossier de jeux | **Scanner un dossier**, ou glisser-déposer le dossier |
| Trouver n'importe quelle action | `Ctrl+K`, puis taper son nom |
| Changer de vue ou de tri | Menus à droite de la recherche |
| Ouvrir une collection | Barre latérale, sous **Collections** |
| Passer en plein écran | `F11`, ou **Start** sur la manette |
| Ramener le launcher quand le jeu est fermé | **Guide**, ou **Select** + **Start** sur la manette |

### Raccourcis clavier

| Touche | Effet |
|---|---|
| `Ctrl+K` | Palette de commandes |
| `Ctrl+F` | Rechercher un jeu |
| `Entrée` | Jouer au jeu sélectionné ou au premier résultat |
| `Échap` | Tout désélectionner, effacer la recherche ou fermer le panneau |
| Flèches | Passer d'un jeu à l'autre |
| `F2` | Renommer le jeu sélectionné |
| `Suppr` | Retirer le jeu sélectionné du launcher |
| `Ctrl+D` | Ajouter le jeu sélectionné aux favoris, ou l'en retirer |
| `Menu` ou `Maj+F10` | Actions du jeu sélectionné |
| `Ctrl+clic` | Ajouter un jeu à la sélection, ou l'en retirer |
| `Maj+clic` | Sélectionner tous les jeux jusqu'à celui-ci |
| `Ctrl+N` | Ajouter un jeu |
| `Ctrl+O` | Scanner un dossier |
| `Ctrl+B` | Replier la barre latérale |
| `Ctrl+Z` | Annuler le dernier retrait d'un jeu |
| `F1` | Afficher les raccourcis |
| `F11` | Mode plein écran |

### Plein écran

Le style par défaut (XMB) se pilote entièrement à la manette, paramètres, scan et saisie de texte compris. La catégorie **Quitter** ramène au mode bureau ou ferme le launcher.

Le style en grille sert à jouer, à filtrer et à ouvrir les actions d'un jeu (Y : favori, statut, notes…). Le bouton Menu y ouvre le menu XMB pour le reste (paramètres, scan, recherche, actions d'un jeu), et Retour ramène à la grille. Les questions s'y répondent aussi à la croix et à A, et Retour sur la grille demande confirmation avant de quitter le plein écran.

| Action | Xbox | PlayStation | Clavier |
|---|---|---|---|
| Parcourir les jeux | Gauche / droite | Gauche / droite | Flèches gauche et droite |
| Parcourir un menu | Haut / bas | Haut / bas | Flèches haut et bas |
| Jouer ou valider | A | Croix | `Entrée` |
| Retour | B | Rond | `Échap` |
| Actions du jeu (favori, statut, notes…) | Y | Triangle | `F` |
| Recherche (menu XMB) | X | Carré | `R` |
| Changer de catégorie ou de filtre | LB / RB | L1 / R1 | `Q` / `E` |
| Sauter à la lettre suivante | LT / RT | L2 / R2 | `Page préc.` / `Page suiv.` |
| Paramètres (menu XMB depuis la grille) | Menu | Options | `P` |

Sur le clavier virtuel : le bouton de validation tape la touche, Recherche efface, le bouton d'actions ajoute un espace, les gâchettes passent en majuscule, Paramètres valide et Retour annule.

### Jaquettes et bannières

Créez un compte sur [SteamGridDB](https://www.steamgriddb.com), récupérez votre [clé d'API](https://www.steamgriddb.com/profile/preferences/api) et collez-la dans **Paramètres**, **Jaquettes et bannières**. Sans clé, vous pouvez choisir vos propres images (PNG, JPG ou WebP).

La clé est enregistrée en clair dans `donnees\cle_steamgriddb.txt`, hors de `config.json` : elle ne figure ni dans les sauvegardes ni dans les exports. Pensez-y si vous copiez ce dossier.

### Temps de jeu

Au lancement, le launcher se réduit et repère les processus dont l'exécutable se trouve dans le dossier du jeu. À la fin de la partie, la durée est enregistrée, puis le launcher se ferme ou réapparaît selon le réglage. En plein écran, il revient toujours sur le jeu. Si le jeu n'apparaît pas dans les 90 secondes, le temps n'est pas mesuré.

### Suppression

« Supprimer le jeu du disque » envoie à la corbeille le dossier du jeu s'il vient d'un scan, ou le seul `.exe` s'il a été ajouté à la main. La suppression est refusée pour un dossier racine, le dossier utilisateur, `Program Files`, le dossier scanné lui-même ou un dossier partagé par plusieurs jeux.

## Données

Tout est rangé dans `donnees\` à côté de l'exécutable, ou dans `%APPDATA%\OmniLauncher` si ce dossier n'est pas accessible en écriture (en dernier recours, `%TEMP%\OmniLauncher`) :

```
donnees/
├── config.json          Bibliothèque, temps de jeu et paramètres
├── cle_steamgriddb.txt  Clé d'API SteamGridDB, si vous en avez ajouté une
├── omni_launcher.log    Journal de diagnostic
├── icones/              Icônes personnalisées
├── jaquettes/           Jaquettes et bannières
├── sauvegardes/         Copies quotidiennes de config.json
└── cache_icones/        Images réduites, recréées au besoin
```

Le dossier s'ouvre depuis **Paramètres**, **Données**.

## Compiler

Prérequis : [Rust](https://rustup.rs) 1.88 ou plus récent, et les [Build Tools de Visual Studio](https://visualstudio.microsoft.com/fr/visual-cpp-build-tools/) avec le composant « Développement Desktop en C++ ».

```powershell
git clone https://github.com/dadou6942/omni-launcher.git
cd omni-launcher
cargo build --release
```

L'exécutable est `target\release\omni_launcher.exe`. Le fichier `omni_launcher.ico` à la racine est intégré à l'exécutable et à la fenêtre.

```powershell
cargo test
```

Les tests qui interrogent les vrais services et les mesures de performance sont ignorés par défaut. L'organisation du code est décrite dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), l'historique dans [CHANGELOG.md](CHANGELOG.md).

## Licence

Aucune licence n'est définie pour l'instant : tous droits réservés par défaut.
