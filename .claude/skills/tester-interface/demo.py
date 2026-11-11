"""Prépare une copie de l'application avec une bibliothèque fictive, pour les captures."""
import json, os, shutil, sys, time
from PIL import Image, ImageDraw

racine = sys.argv[1]
affichage = sys.argv[2]
exe_src = sys.argv[3]
os.makedirs(racine, exist_ok=True)
exe = os.path.join(racine, "omni_launcher.exe")
shutil.copy(exe_src, exe)
d = os.path.join(racine, "donnees")
shutil.rmtree(d, ignore_errors=True)
os.makedirs(os.path.join(d, "jaquettes"))

COULEURS = [(190, 70, 60), (60, 120, 190), (70, 160, 100), (170, 120, 50), (120, 80, 170), (50, 150, 150)]
NOMS = ["Aventure Polaire", "Cité Néon", "Forêt Perdue", "Dernier Train", "Station Orbitale", "Royaume Oublié"]
STATUTS = ["EnCours", "Termine", "AJouer", "Abandonne", "Aucun", "Aucun"]
maintenant = int(time.time())
jeux = []
for i, nom in enumerate(NOMS):
    id_ = i + 1
    c = COULEURS[i]
    jaq = None
    ban = None
    if i < 4:
        jaq = f"{id_}_jaquette_1.png"
        img = Image.new("RGB", (600, 900), c)
        ImageDraw.Draw(img).ellipse((100, 250, 500, 650), fill=(240, 240, 240))
        img.save(os.path.join(d, "jaquettes", jaq))
    if i < 2:
        ban = f"{id_}_banniere_1.png"
        img = Image.new("RGB", (1920, 620), c)
        ImageDraw.Draw(img).rectangle((200, 100, 1700, 500), fill=(30, 30, 30))
        img.save(os.path.join(d, "jaquettes", ban))
    jeux.append({
        "id": id_, "nom": nom, "exe": f"C:/Windows/System32/notepad.exe" if i != 5 else "C:/absent/jeu.exe",
        "ajoute_le": maintenant - 1000 * i, "favori": i == 1,
        "dernier_lancement": maintenant - 7200 * (i + 1) if i < 4 else None,
        "temps_jeu": 3600 * (10 - i) if i < 4 else 0, "nb_lancements": 3 if i < 4 else 0,
        "tags": ["Coop", "Rétro"] if i % 2 == 0 else [],
        "statut": STATUTS[i], "notes": "Reprendre au chapitre 3" if i == 0 else "",
        "jaquette": jaq, "banniere": ban,
    })
config = {"version": 4, "taille_tuile": 140.0, "affichage": affichage, "prochain_id": 7, "jeux": jeux,
          "fermer_apres_lancement": False}
json.dump(config, open(os.path.join(d, "config.json"), "w", encoding="utf-8"), ensure_ascii=False)
