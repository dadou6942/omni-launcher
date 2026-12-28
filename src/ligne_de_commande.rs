//! Ce que le launcher comprend de sa ligne de commande : lancer un jeu choisi,
//! par exemple depuis un raccourci du Bureau.

/// Option qui désigne le jeu à lancer, suivie de son numéro.
const OPTION_LANCER: &str = "--lancer";

/// Ce qu'on demande au launcher au moment où on l'ouvre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demande {
    /// Lancer le jeu de ce numéro.
    Lancer(u64),
}

/// Lit les arguments (sans le nom du programme). Ce qu'on ne comprend pas est
/// ignoré : le launcher s'ouvre alors comme d'habitude.
pub fn lire(args: &[String]) -> Option<Demande> {
    let mut suivants = args.iter();
    while let Some(arg) = suivants.next() {
        let numero = match arg.strip_prefix(OPTION_LANCER) {
            Some("") => suivants.next().map(String::as_str),
            Some(reste) => reste.strip_prefix('='),
            None => None,
        };
        if let Some(id) = numero.and_then(|n| n.parse().ok()) {
            return Some(Demande::Lancer(id));
        }
    }
    None
}

/// `true` si le launcher vient d'être relancé après une mise à jour : le
/// précédent se ferme encore, il faut lui laisser le temps.
pub fn apres_mise_a_jour(args: &[String]) -> bool {
    args.iter()
        .any(|a| a == crate::installation::OPTION_APRES_MAJ)
}

/// Arguments d'un raccourci qui lance le jeu de ce numéro.
pub fn argument_du_raccourci(id: u64) -> String {
    format!("{OPTION_LANCER} {id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(texte: &[&str]) -> Vec<String> {
        texte.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn l_option_de_relance_est_reconnue() {
        assert!(apres_mise_a_jour(&args(&["--apres-maj"])));
        assert!(!apres_mise_a_jour(&args(&["--lancer", "3"])));
        assert!(!apres_mise_a_jour(&[]));
    }

    #[test]
    fn lancer_suivi_d_un_numero_demande_ce_jeu() {
        assert_eq!(lire(&args(&["--lancer", "12"])), Some(Demande::Lancer(12)));
        assert_eq!(lire(&args(&["--lancer=7"])), Some(Demande::Lancer(7)));
    }

    #[test]
    fn le_reste_est_ignore_sans_erreur() {
        assert_eq!(lire(&[]), None);
        assert_eq!(lire(&args(&["--lancer"])), None, "numéro manquant");
        assert_eq!(lire(&args(&["--lancer", "abc"])), None);
        assert_eq!(lire(&args(&["--lancer", "-3"])), None);
        assert_eq!(lire(&args(&["--autre", "1"])), None);
        assert_eq!(lire(&args(&["C:\\jeux\\a.exe"])), None);
    }

    #[test]
    fn l_argument_du_raccourci_se_relit() {
        let texte = argument_du_raccourci(42);
        let morceaux: Vec<String> = texte.split_whitespace().map(String::from).collect();
        assert_eq!(lire(&morceaux), Some(Demande::Lancer(42)));
    }
}
