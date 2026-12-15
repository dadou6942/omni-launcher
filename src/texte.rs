//! Petits outils pour les textes de l'interface : accord en nombre.

/// Le mot au singulier pour 0 et 1, au pluriel au-delà : en français,
/// « 0 jeu » s'écrit au singulier.
pub fn mot(n: usize, singulier: &str, pluriel: &str) -> String {
    if n > 1 { pluriel } else { singulier }.to_string()
}

/// Nombre suivi du mot accordé : « 1 jeu », « 3 jeux ».
pub fn compte(n: usize, singulier: &str, pluriel: &str) -> String {
    format!("{n} {}", mot(n, singulier, pluriel))
}

/// « 1 jeu », « 12 jeux ».
pub fn nb_jeux(n: usize) -> String {
    compte(n, "jeu", "jeux")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_et_un_sont_au_singulier() {
        assert_eq!(nb_jeux(0), "0 jeu");
        assert_eq!(nb_jeux(1), "1 jeu");
        assert_eq!(nb_jeux(2), "2 jeux");
        assert_eq!(nb_jeux(100), "100 jeux");
    }

    #[test]
    fn le_mot_s_accorde_seul() {
        assert_eq!(mot(1, "ignoré", "ignorés"), "ignoré");
        assert_eq!(mot(3, "ignoré", "ignorés"), "ignorés");
        assert_eq!(compte(1, "favori", "favoris"), "1 favori");
        assert_eq!(compte(4, "favori", "favoris"), "4 favoris");
    }
}
