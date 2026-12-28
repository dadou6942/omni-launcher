//! Calculs de statistiques de jeu, indépendants de l'interface.

use crate::config::{Jeu, Session, memes_tags};
use chrono::{DateTime, Datelike, Duration as JourDuree, Local, NaiveDate, TimeZone, Timelike};

/// Mois abrégés, pour dater une partie.
const MOIS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];

/// Durée lisible : « 2 h 05 », « 45 min », « < 1 min ».
pub fn duree(secs: u64) -> String {
    let minutes = secs / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) if secs > 0 => "< 1 min".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

/// Lit une durée tapée à la main : « 12 h 30 », « 2h05 », « 3:20 », « 45 min ».
/// Un nombre seul est refusé : heures ou minutes, rien ne le dit.
pub fn lire_duree(texte: &str) -> Option<u64> {
    const HEURES_MAX: u64 = 100_000;
    let texte: String = texte.to_lowercase().split_whitespace().collect();
    let (heures, minutes): (u64, u64) = match texte.split_once([':', 'h']) {
        Some((heures, reste)) => (heures.parse().ok()?, lire_minutes(reste)?),
        None if texte == "0" => (0, 0),
        None => {
            let nombre = sans_unite(&texte);
            let unite_presente = nombre.len() < texte.len();
            (0, nombre.parse().ok().filter(|_| unite_presente)?)
        }
    };
    (heures <= HEURES_MAX && minutes <= HEURES_MAX * 60).then(|| heures * 3600 + minutes * 60)
}

/// Ce qui suit les heures : rien, la fin du mot « heures », ou des minutes.
fn lire_minutes(reste: &str) -> Option<u64> {
    let fin_du_mot = ["eures", "eure"].iter().find_map(|f| reste.strip_prefix(f));
    match sans_unite(fin_du_mot.unwrap_or(reste)) {
        "" => Some(0),
        minutes => minutes.parse().ok().filter(|m| *m < 60),
    }
}

/// Retire l'unité « min », « mn » ou « minutes » à la fin d'un nombre.
fn sans_unite(texte: &str) -> &str {
    ["minutes", "minute", "min", "mn"]
        .iter()
        .find_map(|unite| texte.strip_suffix(unite))
        .unwrap_or(texte)
}

/// « aujourd'hui », « hier », « il y a 3 jours »… en heure locale.
pub fn il_y_a(ts: u64, maintenant: u64) -> String {
    let (Some(jour), Some(auj)) = (date_locale(ts), date_locale(maintenant)) else {
        return "jamais".into();
    };
    let jours = (auj - jour).num_days();
    match jours {
        ..=0 => "aujourd'hui".into(),
        1 => "hier".into(),
        2..=30 => format!("il y a {jours} jours"),
        31..=364 => format!("il y a {} mois", jours / 30),
        _ => format!("il y a {} an(s)", jours / 365),
    }
}

pub fn date_locale(ts: u64) -> Option<NaiveDate> {
    heure_locale(ts).map(|d| d.date_naive())
}

fn heure_locale(ts: u64) -> Option<DateTime<Local>> {
    Local.timestamp_opt(ts as i64, 0).single()
}

/// Début d'une partie : « aujourd'hui, 21 h 04 », « hier, 9 h 30 »,
/// « 5 mars, 18 h 00 », et l'année en plus si ce n'est pas la même.
pub fn date_partie(debut: u64, maintenant: u64) -> String {
    let (Some(quand), Some(aujourdhui)) = (heure_locale(debut), date_locale(maintenant)) else {
        return "date inconnue".into();
    };
    let jour = quand.date_naive();
    let mois = MOIS[jour.month0() as usize];
    let date = match (aujourdhui - jour).num_days() {
        0 => "aujourd'hui".to_string(),
        1 => "hier".to_string(),
        _ if jour.year() == aujourdhui.year() => format!("{} {mois}", jour.day()),
        _ => format!("{} {mois} {}", jour.day(), jour.year()),
    };
    format!("{date}, {} h {:02}", quand.hour(), quand.minute())
}

/// Les `n` dernières parties d'un jeu, la plus récente d'abord.
pub fn parties_recentes(jeu: &Jeu, n: usize) -> Vec<Session> {
    let mut parties = jeu.sessions.clone();
    parties.sort_unstable_by_key(|s| std::cmp::Reverse(s.debut));
    parties.truncate(n);
    parties
}

/// Temps joué à un jeu sur les `nb_jours` derniers jours, aujourd'hui compris.
pub fn temps_recent(jeu: &Jeu, aujourdhui: NaiveDate, nb_jours: usize) -> u64 {
    activite_par_jour(std::slice::from_ref(jeu), aujourdhui, nb_jours)
        .into_iter()
        .fold(0u64, |total, (_, temps)| total.saturating_add(temps))
}

/// Temps joué dans les sessions commencées depuis `depuis`.
pub fn temps_depuis(jeux: &[Jeu], depuis: u64) -> u64 {
    jeux.iter()
        .flat_map(|j| &j.sessions)
        .filter(|s| s.debut >= depuis)
        .fold(0u64, |total, s| total.saturating_add(s.duree))
}

/// Marge couvrant un changement d'heure autour du premier jour compté.
const MARGE_FUSEAU: u64 = 86_400;

/// Horodatage de minuit, heure locale. Zéro si ce minuit n'existe pas
/// (changement d'heure) : rien n'est alors écarté d'avance.
fn debut_du_jour(jour: NaiveDate) -> u64 {
    jour.and_hms_opt(0, 0, 0)
        .and_then(|minuit| Local.from_local_datetime(&minuit).earliest())
        .map_or(0, |d| d.timestamp().max(0) as u64)
}

/// Temps joué par jour sur les `nb_jours` derniers jours (le plus ancien
/// d'abord, aujourd'hui en dernier). Une session compte pour son jour de début.
pub fn activite_par_jour(
    jeux: &[Jeu],
    aujourdhui: NaiveDate,
    nb_jours: usize,
) -> Vec<(NaiveDate, u64)> {
    let premier = aujourdhui - JourDuree::days(nb_jours as i64 - 1);
    let mut jours: Vec<(NaiveDate, u64)> = (0..nb_jours)
        .map(|i| (premier + JourDuree::days(i as i64), 0))
        .collect();
    // Convertir une date en heure locale coûte cher : les sessions nettement
    // antérieures à la période sont écartées sur leur seul horodatage.
    let seuil = debut_du_jour(premier).saturating_sub(MARGE_FUSEAU);
    for s in jeux
        .iter()
        .flat_map(|j| &j.sessions)
        .filter(|s| s.debut >= seuil)
    {
        if let Some(d) = date_locale(s.debut)
            && d >= premier
            && d <= aujourdhui
        {
            let jour = &mut jours[(d - premier).num_days() as usize].1;
            *jour = jour.saturating_add(s.duree);
        }
    }
    jours
}

/// Les jeux les plus joués : (id, temps), du plus joué au moins joué.
pub fn plus_joues(jeux: &[Jeu], n: usize) -> Vec<(u64, u64)> {
    let mut v: Vec<(u64, u64)> = jeux
        .iter()
        .filter(|j| j.temps_jeu > 0)
        .map(|j| (j.id, j.temps_jeu))
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

/// Temps par tag. Un jeu avec plusieurs tags compte dans chacun.
pub fn temps_par_tag(jeux: &[Jeu]) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = Vec::new();
    for j in jeux.iter().filter(|j| j.temps_jeu > 0) {
        for t in &j.tags {
            match v.iter_mut().find(|(n, _)| memes_tags(n, t)) {
                Some((_, s)) => *s = s.saturating_add(j.temps_jeu),
                None => v.push((t.clone(), j.temps_jeu)),
            }
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// Ce qui s'est joué pendant une année civile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BilanAnnee {
    pub annee: i32,
    /// Temps joué dans les parties de l'année, en secondes.
    pub temps: u64,
    pub parties: usize,
    /// Jeux avec au moins une partie dans l'année.
    pub jeux_joues: usize,
    /// Le jeu le plus joué : (id, temps).
    pub jeu_prefere: Option<(u64, u64)>,
    /// Le mois le plus joué : (numéro de 1 à 12, temps).
    pub mois_actif: Option<(u32, u64)>,
}

/// Bilan d'une année civile, heure locale. Une partie compte pour son jour de
/// début ; seules les parties encore retenues dans la bibliothèque y figurent.
pub fn bilan_annee(jeux: &[Jeu], annee: i32) -> BilanAnnee {
    let mut bilan = BilanAnnee {
        annee,
        temps: 0,
        parties: 0,
        jeux_joues: 0,
        jeu_prefere: None,
        mois_actif: None,
    };
    let bornes = NaiveDate::from_ymd_opt(annee, 1, 1).zip(NaiveDate::from_ymd_opt(annee + 1, 1, 1));
    let Some((premier, suivant)) = bornes else {
        return bilan;
    };
    // Comme pour l'activité par jour : l'horodatage seul écarte d'avance
    // les parties nettement hors de l'année.
    let depuis = debut_du_jour(premier).saturating_sub(MARGE_FUSEAU);
    let jusqu_a = debut_du_jour(suivant).saturating_add(MARGE_FUSEAU);
    let mut par_mois = [0u64; 12];
    for jeu in jeux {
        let mut temps_du_jeu = 0u64;
        let mut parties_du_jeu = 0usize;
        let dans_l_annee = jeu
            .sessions
            .iter()
            .filter(|s| s.debut >= depuis && s.debut < jusqu_a);
        for s in dans_l_annee {
            let Some(jour) = date_locale(s.debut).filter(|d| d.year() == annee) else {
                continue;
            };
            temps_du_jeu = temps_du_jeu.saturating_add(s.duree);
            parties_du_jeu += 1;
            let mois = &mut par_mois[jour.month0() as usize];
            *mois = mois.saturating_add(s.duree);
        }
        if parties_du_jeu == 0 {
            continue;
        }
        bilan.temps = bilan.temps.saturating_add(temps_du_jeu);
        bilan.parties += parties_du_jeu;
        bilan.jeux_joues += 1;
        let meilleur = match bilan.jeu_prefere {
            Some((id, temps)) => temps_du_jeu > temps || (temps_du_jeu == temps && jeu.id < id),
            None => true,
        };
        if meilleur {
            bilan.jeu_prefere = Some((jeu.id, temps_du_jeu));
        }
    }
    bilan.mois_actif = par_mois
        .iter()
        .enumerate()
        .filter(|(_, temps)| **temps > 0)
        .fold(
            None,
            |meilleur: Option<(u32, u64)>, (i, temps)| match meilleur {
                Some((_, max)) if max >= *temps => meilleur,
                _ => Some((i as u32 + 1, *temps)),
            },
        );
    bilan
}

/// Année civile en cours, heure locale.
pub fn annee_en_cours() -> i32 {
    Local::now().year()
}

/// Le bilan en lignes (titre, valeur), pour le bureau comme pour le plein
/// écran. Vide quand rien n'a été joué. `nom_prefere` est le nom du jeu le
/// plus joué, que le bilan ne connaît que par son numéro.
pub fn lignes_du_bilan(
    bilan: &BilanAnnee,
    nom_prefere: Option<&str>,
) -> Vec<(&'static str, String)> {
    if bilan.temps == 0 {
        return Vec::new();
    }
    let mut lignes = vec![
        ("Temps joué", duree(bilan.temps)),
        ("Parties", bilan.parties.to_string()),
        ("Jeux joués", bilan.jeux_joues.to_string()),
    ];
    if let (Some((_, temps)), Some(nom)) = (bilan.jeu_prefere, nom_prefere) {
        lignes.push(("Jeu de l'année", format!("{nom}\u{a0}: {}", duree(temps))));
    }
    if let Some((mois, temps)) = bilan.mois_actif {
        let valeur = format!("{}\u{a0}: {}", nom_du_mois(mois), duree(temps));
        lignes.push(("Mois le plus actif", valeur));
    }
    lignes
}

/// Nom entier d'un mois (1 à 12).
pub fn nom_du_mois(mois: u32) -> &'static str {
    const NOMS: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    NOMS.get(mois.wrapping_sub(1) as usize)
        .copied()
        .unwrap_or("")
}

/// Libellé court d'un jour pour l'axe : « lun. 3 ».
pub fn libelle_jour(d: NaiveDate) -> String {
    let jour = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."]
        [d.weekday().num_days_from_monday() as usize];
    format!("{jour} {}", d.day())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn une_duree_tapee_se_lit_dans_toutes_ses_ecritures() {
        for (texte, minutes) in [
            ("2 h 05", 125),
            ("2h5", 125),
            ("12\u{a0}h", 720),
            ("12 heures", 720),
            ("1 h 30 min", 90),
            ("3:20", 200),
            ("45 min", 45),
            ("45 MN", 45),
            ("0", 0),
            (" 0 min ", 0),
        ] {
            assert_eq!(lire_duree(texte), Some(minutes * 60), "« {texte} »");
        }
        for refuse in [
            "",
            "12",
            "h",
            "1 h 75",
            "-3 h",
            "douze",
            "1:2:3",
            "99999999 h",
        ] {
            assert_eq!(lire_duree(refuse), None, "« {refuse} »");
        }
    }

    #[test]
    fn une_duree_affichee_se_relit() {
        for secs in [60, 45 * 60, 3600, 2 * 3600 + 5 * 60, 1234 * 3600] {
            assert_eq!(lire_duree(&duree(secs)), Some(secs));
        }
    }

    #[test]
    fn des_durees_demesurees_saturent_dans_les_statistiques() {
        let a = jeu(1, &[(1000, u64::MAX - 1), (2000, u64::MAX - 1)], &["Coop"]);
        let b = jeu(2, &[(3000, u64::MAX)], &["coop"]);
        let jeux = [a, b];
        assert_eq!(temps_depuis(&jeux, 0), u64::MAX);
        assert_eq!(temps_par_tag(&jeux), vec![("Coop".to_string(), u64::MAX)]);
    }

    fn jeu(id: u64, sessions: &[(u64, u64)], tags: &[&str]) -> Jeu {
        let mut j = Jeu::nouveau(
            id,
            format!("J{id}"),
            PathBuf::from(format!("C:/{id}.exe")),
            None,
        );
        for &(d, s) in sessions {
            j.ajouter_session(d, s);
        }
        for t in tags {
            j.ajouter_tag(t);
        }
        j
    }

    #[test]
    fn durees_aux_limites() {
        assert_eq!(duree(1), "< 1 min");
        assert_eq!(duree(59), "< 1 min");
        assert_eq!(duree(60), "1 min");
        assert_eq!(duree(3599), "59 min");
        assert_eq!(duree(3600), "1 h");
        assert_eq!(duree(100 * 3600 + 60), "100 h 01");
    }

    #[test]
    fn il_y_a_a_chaque_palier() {
        // Midi, pour qu'un changement d'heure ne décale pas le jour.
        let midi = Local
            .with_ymd_and_hms(2024, 6, 15, 12, 0, 0)
            .unwrap()
            .timestamp() as u64;
        let avant = |jours: u64| il_y_a(midi - jours * 86400, midi);
        assert_eq!(il_y_a(midi + 86400, midi), "aujourd'hui");
        assert_eq!(avant(1), "hier");
        assert_eq!(avant(2), "il y a 2 jours");
        assert_eq!(avant(30), "il y a 30 jours");
        assert_eq!(avant(31), "il y a 1 mois");
        assert_eq!(avant(364), "il y a 12 mois");
        assert_eq!(avant(365), "il y a 1 an(s)");
        assert_eq!(avant(800), "il y a 2 an(s)");
    }

    #[test]
    fn libelles_des_jours() {
        let jour = |j| libelle_jour(NaiveDate::from_ymd_opt(2024, 1, j).unwrap());
        assert_eq!(jour(1), "lun. 1");
        assert_eq!(jour(7), "dim. 7");
        assert_eq!(jour(31), "mer. 31");
    }

    #[test]
    fn classements_a_egalite() {
        let jeux = vec![
            jeu(5, &[(1, 100)], &["b", "A"]),
            jeu(2, &[(1, 100)], &["a"]),
            jeu(9, &[], &["a"]),
        ];
        // Égalité de temps : identifiant croissant ; tag : première écriture gardée.
        assert_eq!(plus_joues(&jeux, 10), vec![(2, 100), (5, 100)]);
        assert_eq!(
            temps_par_tag(&jeux),
            vec![("A".to_string(), 200), ("b".to_string(), 100)]
        );
    }

    #[test]
    fn format_duree() {
        assert_eq!(duree(0), "0 min");
        assert_eq!(duree(30), "< 1 min");
        assert_eq!(duree(45 * 60), "45 min");
        assert_eq!(duree(2 * 3600), "2 h");
        assert_eq!(duree(2 * 3600 + 5 * 60), "2 h 05");
    }

    #[test]
    fn classement_et_tags() {
        let jeux = vec![
            jeu(1, &[(100, 600)], &["Coop"]),
            jeu(2, &[(100, 3600), (200, 60)], &["Coop", "Rétro"]),
            jeu(3, &[], &["Rétro"]),
        ];
        assert_eq!(plus_joues(&jeux, 10), vec![(2, 3660), (1, 600)]);
        assert_eq!(plus_joues(&jeux, 1).len(), 1);
        assert_eq!(
            temps_par_tag(&jeux),
            vec![("Coop".to_string(), 4260), ("Rétro".to_string(), 3660)]
        );
        assert_eq!(temps_depuis(&jeux, 150), 60);
    }

    #[test]
    fn activite_sur_la_periode() {
        let maintenant = Local::now();
        let auj = maintenant.date_naive();
        let ts = maintenant.timestamp() as u64;
        let jeux = vec![jeu(1, &[(ts, 120), (ts - 86400 * 30, 999)], &[])];
        let a = activite_par_jour(&jeux, auj, 14);
        assert_eq!(a.len(), 14);
        assert_eq!(a.last().unwrap(), &(auj, 120));
        assert_eq!(a.iter().map(|(_, s)| s).sum::<u64>(), 120);
    }

    #[test]
    fn activite_aux_bords_de_la_periode() {
        let jour = |j| NaiveDate::from_ymd_opt(2024, 6, j).unwrap();
        let a_midi = |j| {
            Local
                .with_ymd_and_hms(2024, 6, j, 12, 0, 0)
                .unwrap()
                .timestamp() as u64
        };
        let dans_la_nuit = Local
            .with_ymd_and_hms(2024, 6, 2, 0, 0, 30)
            .unwrap()
            .timestamp() as u64;
        // Période du 2 au 15 juin : le 1er est juste avant, le 16 juste après.
        let jeux = vec![jeu(
            1,
            &[
                (a_midi(1), 1),
                (dans_la_nuit, 10),
                (a_midi(2), 100),
                (a_midi(15), 1000),
                (a_midi(16), 10_000),
                (0, 100_000),
            ],
            &[],
        )];
        let a = activite_par_jour(&jeux, jour(15), 14);
        assert_eq!(a.first().unwrap(), &(jour(2), 110));
        assert_eq!(a.last().unwrap(), &(jour(15), 1000));
        assert_eq!(a.iter().map(|(_, s)| s).sum::<u64>(), 1110);
    }

    #[test]
    fn il_y_a_relatif() {
        let n = Local::now().timestamp() as u64;
        assert_eq!(il_y_a(n, n), "aujourd'hui");
        assert_eq!(il_y_a(n - 86400 * 5, n), "il y a 5 jours");
    }

    /// Horodatage d'une heure locale.
    fn a(annee: i32, mois: u32, jour: u32, heure: u32, minute: u32) -> u64 {
        Local
            .with_ymd_and_hms(annee, mois, jour, heure, minute, 0)
            .unwrap()
            .timestamp() as u64
    }

    #[test]
    fn les_parties_recentes_commencent_par_la_derniere() {
        let j = jeu(1, &[(1000, 60), (3000, 120), (2000, 180)], &[]);
        let debuts: Vec<u64> = parties_recentes(&j, 2).iter().map(|s| s.debut).collect();
        assert_eq!(debuts, [3000, 2000]);
        assert_eq!(parties_recentes(&j, 10).len(), 3);
    }

    #[test]
    fn la_date_d_une_partie_depend_de_son_anciennete() {
        let maintenant = a(2026, 12, 17, 22, 0);
        let date = |ts| date_partie(ts, maintenant);
        assert_eq!(date(a(2026, 12, 17, 21, 4)), "aujourd'hui, 21 h 04");
        assert_eq!(date(a(2026, 12, 16, 9, 30)), "hier, 9 h 30");
        assert_eq!(date(a(2026, 3, 5, 18, 0)), "5 mars, 18 h 00");
        assert_eq!(date(a(2025, 12, 14, 21, 4)), "14 déc. 2025, 21 h 04");
    }

    #[test]
    fn le_temps_recent_d_un_jeu_compte_ses_derniers_jours() {
        let midi = |jour| a(2026, 12, jour, 12, 0);
        let j = jeu(
            1,
            &[(midi(17), 600), (midi(11), 1200), (midi(1), 3600)],
            &[],
        );
        let aujourdhui = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(temps_recent(&j, aujourdhui, 7), 1800);
        assert_eq!(temps_recent(&j, aujourdhui, 30), 5400);
    }
    /// Midi, heure locale, du jour donné.
    fn midi(annee: i32, mois: u32, jour: u32) -> u64 {
        let jour = Local.with_ymd_and_hms(annee, mois, jour, 12, 0, 0);
        jour.unwrap().timestamp() as u64
    }

    #[test]
    fn le_bilan_de_l_annee_ne_compte_que_les_parties_de_cette_annee() {
        let a = jeu(
            1,
            &[
                (midi(2025, 3, 10), 3600),
                (midi(2025, 3, 20), 7200),
                (midi(2025, 7, 1), 1800),
                (midi(2024, 12, 31), 99_000),
                (midi(2026, 1, 1), 99_000),
            ],
            &[],
        );
        let b = jeu(2, &[(midi(2025, 7, 2), 3600)], &[]);
        let jamais = jeu(3, &[(midi(2024, 5, 5), 600)], &[]);
        let bilan = bilan_annee(&[a, b, jamais], 2025);
        assert_eq!(bilan.annee, 2025);
        assert_eq!(bilan.temps, 3600 + 7200 + 1800 + 3600);
        assert_eq!(bilan.parties, 4);
        assert_eq!(bilan.jeux_joues, 2);
        assert_eq!(bilan.jeu_prefere, Some((1, 12_600)));
        assert_eq!(bilan.mois_actif, Some((3, 10_800)));
    }

    #[test]
    fn une_annee_sans_partie_n_a_ni_jeu_prefere_ni_mois_actif() {
        let a = jeu(1, &[(midi(2024, 3, 10), 3600)], &[]);
        let bilan = bilan_annee(&[a], 2025);
        assert_eq!(bilan.temps, 0);
        assert!(bilan.jeu_prefere.is_none() && bilan.mois_actif.is_none());
    }

    #[test]
    fn a_egalite_le_plus_ancien_mois_et_le_plus_petit_id_l_emportent() {
        let a = jeu(
            2,
            &[(midi(2025, 5, 1), 3600), (midi(2025, 2, 1), 3600)],
            &[],
        );
        let b = jeu(
            1,
            &[(midi(2025, 5, 2), 3600), (midi(2025, 2, 2), 3600)],
            &[],
        );
        let bilan = bilan_annee(&[a, b], 2025);
        assert_eq!(bilan.jeu_prefere, Some((1, 7200)));
        assert_eq!(bilan.mois_actif, Some((2, 7200)));
    }

    #[test]
    fn les_mois_ont_leur_nom_entier() {
        assert_eq!(nom_du_mois(1), "janvier");
        assert_eq!(nom_du_mois(8), "août");
        assert_eq!(nom_du_mois(12), "décembre");
    }
    #[test]
    fn le_bilan_se_lit_ligne_par_ligne() {
        let a = jeu(
            1,
            &[(midi(2025, 3, 10), 3600), (midi(2025, 3, 20), 7200)],
            &[],
        );
        let bilan = bilan_annee(&[a], 2025);
        let lignes = lignes_du_bilan(&bilan, Some("Cité Néon"));
        assert_eq!(
            lignes,
            vec![
                ("Temps joué", "3 h".to_string()),
                ("Parties", "2".to_string()),
                ("Jeux joués", "1".to_string()),
                ("Jeu de l'année", "Cité Néon\u{a0}: 3 h".to_string()),
                ("Mois le plus actif", "mars\u{a0}: 3 h".to_string()),
            ]
        );
        let vide = bilan_annee(&[], 2025);
        assert!(lignes_du_bilan(&vide, None).is_empty(), "rien à dire");
    }
}
