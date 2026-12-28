//! Contrôles d'un fichier de configuration importé. Un fichier venu d'ailleurs
//! ne doit pas pouvoir faire exécuter n'importe quel programme au premier clic
//! sur « Lancer » : les jeux dont le programme n'est pas un `.exe` sont écartés,
//! et ceux qui lancent un interpréteur de commandes ou passent des arguments
//! sont signalés à l'utilisateur avant l'import.

use crate::config::{Config, Jeu};
use std::path::Path;

/// Programmes qui exécutent une commande ou un script reçu en argument.
const INTERPRETEURS: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "rundll32.exe",
    "regsvr32.exe",
    "msiexec.exe",
    "wmic.exe",
    "certutil.exe",
    "bitsadmin.exe",
    "bash.exe",
    "wsl.exe",
];

/// Nombre de caractères des arguments repris dans le message.
const ARGUMENTS_AFFICHES: usize = 60;

/// Un jeu importé à vérifier avant de le lancer, et pourquoi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Risque {
    pub nom: String,
    pub motif: String,
}

/// Nom du fichier en minuscules, quel que soit le séparateur du chemin.
fn nom_fichier(exe: &Path) -> String {
    let texte = exe.to_string_lossy();
    texte
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

fn est_exe(exe: &Path) -> bool {
    nom_fichier(exe).ends_with(".exe")
}

/// Retire de la configuration les jeux dont le programme n'est pas un `.exe`
/// (script, raccourci, installateur…) et renvoie leurs noms.
pub fn ecarter_non_exe(config: &mut Config) -> Vec<String> {
    let mut ecartes = Vec::new();
    config.jeux.retain(|j| {
        let garde = est_exe(&j.exe);
        if !garde {
            ecartes.push(j.nom.clone());
        }
        garde
    });
    ecartes
}

/// Un chemin qui désigne une ressource réseau ou un périphérique :
/// `\\serveur\partage`, `//serveur/partage`, `\\?\UNC\…` ou `\\.\…`.
/// Interroger un tel chemin (même pour savoir s'il existe) fait contacter le
/// serveur, auquel Windows peut présenter les identifiants de l'utilisateur.
pub fn est_chemin_reseau(chemin: &Path) -> bool {
    let texte = chemin.to_string_lossy().replace('/', "\\");
    if let Some(reste) = texte.strip_prefix(r"\\?\") {
        return reste
            .get(..4)
            .is_some_and(|debut| debut.eq_ignore_ascii_case(r"UNC\"));
    }
    texte.starts_with(r"\\")
}

/// Jeux qui lancent un interpréteur de commandes, passent des arguments ou
/// pointent vers le réseau.
pub fn jeux_a_risque(config: &Config) -> Vec<Risque> {
    config
        .jeux
        .iter()
        .filter_map(|j| {
            let motifs = motifs_de_risque(j);
            (!motifs.is_empty()).then(|| Risque {
                nom: j.nom.clone(),
                motif: motifs.join(" ; "),
            })
        })
        .collect()
}

fn motifs_de_risque(jeu: &Jeu) -> Vec<String> {
    let nom_exe = nom_fichier(&jeu.exe);
    let arguments = jeu.arguments.trim();
    let mut motifs = Vec::new();
    match (
        INTERPRETEURS.contains(&nom_exe.as_str()),
        arguments.is_empty(),
    ) {
        (true, true) => motifs.push(format!("lance {nom_exe}")),
        (true, false) => motifs.push(format!("lance {nom_exe} avec : {}", abreger(arguments))),
        (false, false) => motifs.push(format!("arguments : {}", abreger(arguments))),
        (false, true) => {}
    }
    if est_chemin_reseau(&jeu.exe) {
        motifs.push("programme sur le réseau".into());
    }
    if jeu
        .cible_suppression
        .as_deref()
        .is_some_and(est_chemin_reseau)
    {
        motifs.push("dossier à supprimer sur le réseau".into());
    }
    motifs
}

fn abreger(texte: &str) -> String {
    if texte.chars().count() <= ARGUMENTS_AFFICHES {
        return texte.to_string();
    }
    let debut: String = texte.chars().take(ARGUMENTS_AFFICHES).collect();
    format!("{debut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(jeux: &str) -> Config {
        Config::depuis_json(&format!(r#"{{"version":6,"jeux":[{jeux}]}}"#)).unwrap()
    }

    #[test]
    fn un_script_ou_un_raccourci_n_est_pas_importe() {
        let mut c = config(
            r#"{"id":1,"nom":"Vrai","exe":"C:/Jeux/vrai.exe"},
               {"id":2,"nom":"Majuscules","exe":"C:/Jeux/GRAND.EXE"},
               {"id":3,"nom":"Script","exe":"C:/Jeux/lance.bat"},
               {"id":4,"nom":"Raccourci","exe":"C:/Jeux/jeu.lnk"},
               {"id":5,"nom":"Powershell","exe":"C:/Jeux/x.ps1"},
               {"id":6,"nom":"Sans extension","exe":"C:/Jeux/jeu"}"#,
        );
        let ecartes = ecarter_non_exe(&mut c);
        assert_eq!(
            ecartes,
            ["Script", "Raccourci", "Powershell", "Sans extension"]
        );
        let restes: Vec<&str> = c.jeux.iter().map(|j| j.nom.as_str()).collect();
        assert_eq!(restes, ["Vrai", "Majuscules"]);
    }

    #[test]
    fn un_interpreteur_de_commandes_est_signale() {
        let c = config(
            r#"{"id":1,"nom":"Piege","exe":"C:/Windows/System32/WindowsPowerShell/v1.0/PowerShell.exe",
                "arguments":"-enc AAAA"},
               {"id":2,"nom":"Nu","exe":"C:/Windows/System32/cmd.exe"}"#,
        );
        assert_eq!(
            jeux_a_risque(&c),
            [
                Risque {
                    nom: "Piege".into(),
                    motif: "lance powershell.exe avec : -enc AAAA".into()
                },
                Risque {
                    nom: "Nu".into(),
                    motif: "lance cmd.exe".into()
                },
            ]
        );
    }

    #[test]
    fn des_arguments_sont_signales_et_un_jeu_ordinaire_ne_l_est_pas() {
        let c = config(
            r#"{"id":1,"nom":"Fenetre","exe":"C:/Jeux/a.exe","arguments":"-windowed"},
               {"id":2,"nom":"Ordinaire","exe":"C:/Jeux/b.exe"},
               {"id":3,"nom":"Espaces","exe":"C:/Jeux/c.exe","arguments":"   "}"#,
        );
        let risques = jeux_a_risque(&c);
        assert_eq!(risques.len(), 1);
        assert_eq!(risques[0].motif, "arguments : -windowed");
    }

    #[test]
    fn de_longs_arguments_sont_abreges() {
        let c = config(&format!(
            r#"{{"id":1,"nom":"Long","exe":"C:/Jeux/a.exe","arguments":"{}"}}"#,
            "x".repeat(200)
        ));
        let motif = &jeux_a_risque(&c)[0].motif;
        assert!(motif.ends_with('…'));
        assert!(motif.chars().count() < 100, "{motif}");
    }

    #[test]
    fn les_chemins_reseau_sont_reconnus() {
        for reseau in [
            r"\\nas\jeux\a.exe",
            "//nas/jeux/a.exe",
            r"\\?\UNC\nas\jeux\a.exe",
            r"\\.\pipe\a",
        ] {
            assert!(est_chemin_reseau(Path::new(reseau)), "{reseau}");
        }
        for local in [
            r"C:\Jeux\a.exe",
            "C:/Jeux/a.exe",
            r"\\?\C:\Jeux\a.exe",
            "a.exe",
        ] {
            assert!(!est_chemin_reseau(Path::new(local)), "{local}");
        }
    }

    #[test]
    fn un_programme_sur_le_reseau_est_signale() {
        let c = config(
            r#"{"id":1,"nom":"Distant","exe":"\\\\attaquant\\partage\\a.exe"},
               {"id":2,"nom":"Local","exe":"C:/Jeux/b.exe"},
               {"id":3,"nom":"Suppression","exe":"C:/Jeux/c.exe",
                "cible_suppression":"//attaquant/partage"}"#,
        );
        let risques = jeux_a_risque(&c);
        let noms: Vec<&str> = risques.iter().map(|r| r.nom.as_str()).collect();
        assert_eq!(noms, ["Distant", "Suppression"]);
        assert!(risques[0].motif.contains("réseau"), "{}", risques[0].motif);
        assert!(risques[1].motif.contains("réseau"), "{}", risques[1].motif);
    }

    #[test]
    fn plusieurs_motifs_se_cumulent() {
        let c = config(r#"{"id":1,"nom":"Double","exe":"\\\\nas\\jeux\\a.exe","arguments":"-x"}"#);
        let motif = &jeux_a_risque(&c)[0].motif;
        assert!(
            motif.contains("arguments : -x") && motif.contains("réseau"),
            "{motif}"
        );
    }

    #[test]
    fn les_separateurs_windows_sont_compris() {
        let c = config(r#"{"id":1,"nom":"Win","exe":"C:\\Windows\\System32\\cmd.exe"}"#);
        assert_eq!(jeux_a_risque(&c).len(), 1);
    }
}
