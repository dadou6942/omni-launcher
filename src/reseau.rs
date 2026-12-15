//! Requêtes HTTP bloquantes, à n'appeler que depuis un thread de travail.

use std::time::Duration;

const DELAI_MAX: Duration = Duration::from_secs(30);
const TAILLE_MAX_TEXTE: u64 = 4 * 1024 * 1024;

/// Agent HTTP. En production, `https_seulement` vaut toujours vrai : une
/// redirection vers http:// serait refusée au lieu d'être suivie. Seuls les
/// tests, qui parlent à un serveur local sans TLS, le désactivent.
fn agent(https_seulement: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(https_seulement)
        .timeout_global(Some(DELAI_MAX))
        .http_status_as_error(false)
        .user_agent(concat!("OmniLauncher/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// GET textuel. Renvoie le statut HTTP et le corps de la réponse.
pub fn lire_texte(url: &str, jeton: Option<&str>) -> Result<(u16, String), String> {
    lire_texte_avec(&agent(true), url, jeton)
}

fn lire_texte_avec(
    agent: &ureq::Agent,
    url: &str,
    jeton: Option<&str>,
) -> Result<(u16, String), String> {
    let mut requete = agent.get(url);
    if let Some(j) = jeton {
        requete = requete.header("Authorization", format!("Bearer {j}"));
    }
    let mut reponse = requete
        .call()
        .map_err(|e| format!("Connexion impossible : {e}"))?;
    let statut = reponse.status().as_u16();
    let texte = reponse
        .body_mut()
        .with_config()
        .limit(TAILLE_MAX_TEXTE)
        .read_to_string()
        .map_err(|e| format!("Réponse illisible : {e}"))?;
    Ok((statut, texte))
}

/// Télécharge un fichier d'au plus `taille_max` octets.
pub fn telecharger(url: &str, taille_max: u64) -> Result<Vec<u8>, String> {
    telecharger_avec(&agent(true), url, taille_max)
}

fn telecharger_avec(agent: &ureq::Agent, url: &str, taille_max: u64) -> Result<Vec<u8>, String> {
    let mut reponse = agent
        .get(url)
        .call()
        .map_err(|e| format!("Connexion impossible : {e}"))?;
    if !reponse.status().is_success() {
        return Err(format!(
            "Téléchargement refusé (code {}).",
            reponse.status().as_u16()
        ));
    }
    reponse
        .body_mut()
        .with_config()
        // `limit` refuse un corps qui atteint la limite : +1 pour que
        // « d'au plus `taille_max` octets » le soit vraiment.
        .limit(taille_max.saturating_add(1))
        .read_to_vec()
        .map_err(|e| format!("Téléchargement interrompu : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serveur HTTP minimal : répond une fois, et renvoie la requête reçue.
    fn serveur(reponse: &'static [u8]) -> (String, std::thread::JoinHandle<String>) {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", ecoute.local_addr().unwrap());
        let fil = std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let mut tampon = [0u8; 4096];
            let n = flux.read(&mut tampon).unwrap();
            flux.write_all(reponse).unwrap();
            String::from_utf8_lossy(&tampon[..n]).into_owned()
        });
        (url, fil)
    }

    fn local() -> ureq::Agent {
        agent(false)
    }

    #[test]
    fn la_production_refuse_le_http_simple() {
        let (url, _) = serveur(
            b"HTTP/1.1 200 OK
Content-Length: 2
Connection: close

ok",
        );
        assert!(lire_texte(&url, None).is_err(), "http:// refusé");
        assert!(telecharger(&url, 10).is_err(), "http:// refusé");
    }

    #[test]
    fn lire_texte_renvoie_statut_corps_et_jeton() {
        let (url, requete) =
            serveur(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nbonjo");
        let (statut, texte) = lire_texte_avec(&local(), &url, Some("secret")).unwrap();
        assert_eq!((statut, texte.as_str()), (200, "bonjo"));
        let requete = requete.join().unwrap().to_lowercase();
        assert!(
            requete.contains("authorization: bearer secret"),
            "{requete}"
        );
        assert!(requete.contains("user-agent: omnilauncher/"), "{requete}");
    }

    #[test]
    fn un_statut_d_erreur_n_est_pas_une_erreur_de_connexion_pour_lire_texte() {
        let (url, _) =
            serveur(b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno");
        assert_eq!(
            lire_texte_avec(&local(), &url, None).unwrap(),
            (404, "no".to_string())
        );
    }

    #[test]
    fn telecharger_refuse_un_code_d_erreur() {
        let (url, _) =
            serveur(b"HTTP/1.1 500 Oops\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let erreur = telecharger_avec(&local(), &url, 1024).unwrap_err();
        assert!(erreur.contains("500"), "{erreur}");
    }

    #[test]
    fn telecharger_refuse_un_fichier_plus_gros_que_la_limite() {
        let (url, _) = serveur(
            b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\nConnection: close\r\n\r\n01234567890123456789",
        );
        assert!(telecharger_avec(&local(), &url, 10).is_err());
        let (url, _) = serveur(
            b"HTTP/1.1 200 OK
Content-Length: 11
Connection: close

01234567890",
        );
        assert!(
            telecharger_avec(&local(), &url, 10).is_err(),
            "un octet de trop est refusé"
        );
        let (url, _) = serveur(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789",
        );
        assert_eq!(telecharger_avec(&local(), &url, 10).unwrap(), b"0123456789");
    }

    #[test]
    fn un_serveur_absent_donne_une_erreur_claire() {
        // Port fermé : on réserve un port puis on le libère.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let erreur =
            lire_texte_avec(&local(), &format!("http://127.0.0.1:{port}/"), None).unwrap_err();
        assert!(erreur.starts_with("Connexion impossible"), "{erreur}");
    }
}
