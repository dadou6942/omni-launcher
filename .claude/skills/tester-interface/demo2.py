"""Complète la bibliothèque fictive : dossier à scanner et jeu court à lancer."""
import json
import os
import shutil
import sys

d = sys.argv[1]
j = os.path.join(d, 'jeux').replace(os.sep, '/')
for n in ['Alpha', 'Beta', 'Gamma']:
    os.makedirs(f'{j}/{n}', exist_ok=True)
    with open(f'{j}/{n}/{n}.exe', 'wb') as f:
        f.write(b'x' * 5000)
# Un vrai exécutable qui se ferme seul : il joue le rôle du jeu.
shutil.copy(os.path.join(os.environ['WINDIR'], 'System32', 'PING.EXE'), f'{j}/Gamma/Gamma.exe')
p = d + '/donnees/config.json'
c = json.load(open(p, encoding='utf-8'))
c['dernier_dossier_scan'] = j
c['jeux'][4]['exe'] = f'{j}/Gamma/Gamma.exe'
c['jeux'][4]['arguments'] = '-n 8 127.0.0.1'
c['jeux'][4]['cible_suppression'] = f'{j}/Gamma'
json.dump(c, open(p, 'w', encoding='utf-8'), ensure_ascii=False)
