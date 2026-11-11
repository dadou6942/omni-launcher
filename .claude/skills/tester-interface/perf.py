"""Mesure le démarrage et la charge processeur avec une très grande bibliothèque."""
import json
import os
import shutil
import subprocess
import sys
import time

racine, exe_src, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
os.makedirs(racine, exist_ok=True)
exe = os.path.join(racine, 'omni_launcher.exe')
shutil.copy(exe_src, exe)
d = os.path.join(racine, 'donnees')
shutil.rmtree(d, ignore_errors=True)
os.makedirs(d)
maintenant = int(time.time())
jeux = [{
    'id': i + 1, 'nom': f'Jeu numéro {i:04d}', 'exe': f'C:/absent/jeu{i}.exe', 'ajoute_le': maintenant - i,
    'tags': ['Coop'] if i % 3 == 0 else [], 'temps_jeu': i * 60,
    'dernier_lancement': maintenant - i * 100 if i % 2 == 0 else None,
    'sessions': [{'debut': maintenant - k * 1000, 'duree': 600} for k in range(200)],
} for i in range(n)]
config = {'version': 5, 'taille_tuile': 140.0, 'affichage': 'Grille', 'prochain_id': n + 1, 'jeux': jeux,
          'verifier_maj': False, 'demarrer_plein_ecran': len(sys.argv) > 4}
json.dump(config, open(os.path.join(d, 'config.json'), 'w', encoding='utf-8'), ensure_ascii=False)

ps = (
    "$p=Start-Process '%s' -PassThru; $t=[Diagnostics.Stopwatch]::StartNew();"
    "while($p.MainWindowHandle -eq 0 -and $t.ElapsedMilliseconds -lt 15000){Start-Sleep -Milliseconds 20;$p.Refresh()};"
    "$f=$t.ElapsedMilliseconds; Start-Sleep 3; $p.Refresh(); $a=$p.TotalProcessorTime.TotalMilliseconds;"
    "Start-Sleep 5; $p.Refresh(); $b=$p.TotalProcessorTime.TotalMilliseconds;"
    "$m=[int]($p.WorkingSet64/1MB); Stop-Process -Id $p.Id -Force;"
    "Write-Output \"fenetre=${f}ms cpu=$([int](($b-$a)/50))pct memoire=${m}Mo\""
) % exe
print(subprocess.run(['powershell', '-NoProfile', '-Command', ps], capture_output=True, text=True).stdout.strip())
