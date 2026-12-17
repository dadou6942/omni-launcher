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

/// Clé d'un tri alphabétique : « Élan » se range avec les E, comme la
/// recherche et le saut de lettre l'entendent. La casse et les accents
/// départagent ensuite deux noms qui ne diffèrent que par eux.
pub fn cle_de_tri(texte: &str) -> (String, String) {
    (sans_accents(texte), texte.to_lowercase())
}

/// Minuscules sans accents, pour comparer des noms avec ce que l'utilisateur
/// tape : « pokemon » trouve « Pokémon ».
pub fn sans_accents(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    for c in texte.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => sortie.push('a'),
            'é' | 'è' | 'ê' | 'ë' => sortie.push('e'),
            'ì' | 'í' | 'î' | 'ï' => sortie.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => sortie.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => sortie.push('u'),
            'ý' | 'ÿ' => sortie.push('y'),
            'ç' => sortie.push('c'),
            'ñ' => sortie.push('n'),
            'œ' => sortie.push_str("oe"),
            'æ' => sortie.push_str("ae"),
            // Accent séparé de sa lettre, comme dans certains noms de fichiers.
            '\u{300}'..='\u{36f}' => {}
            autre => sortie.push(autre),
        }
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_accents_et_la_casse_disparaissent() {
        assert_eq!(sans_accents("ÉLÉPHANT Cœur"), "elephant coeur");
        assert_eq!(sans_accents("Señor Ångström"), "senor angstrom");
        assert_eq!(sans_accents("e\u{301}te\u{301}"), "ete");
        assert_eq!(sans_accents("Portal 2"), "portal 2");
    }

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
