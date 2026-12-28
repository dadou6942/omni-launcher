//! Fonctions dépendantes du système : lancement, explorateur, icônes d'exe.
//! Sous Windows on passe par l'API native (plus de pywin32 ni de .lnk) ;
//! ailleurs, des équivalents simples permettent de tester l'interface.

use std::path::{Path, PathBuf};

/// Un processus en cours. Windows réutilise vite les numéros : le PID seul ne
/// désigne pas un processus, il faut y joindre l'instant de sa création.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Processus {
    pub pid: u32,
    pub chemin: PathBuf,
    /// Instant de création, en unités propres au système (comparé seulement à
    /// lui-même) ; 0 si inconnu.
    pub creation: u64,
}

/// Dossier dans lequel démarre un jeu : celui que l'utilisateur a choisi, sinon
/// celui de l'exécutable, comme un double-clic dans l'Explorateur.
pub fn dossier_de_lancement(exe: &Path, travail: Option<&Path>) -> PathBuf {
    match travail {
        Some(dossier) => dossier.to_path_buf(),
        None => exe.parent().unwrap_or(exe).to_path_buf(),
    }
}

/// Verbe de l'Explorateur : « runas » demande l'élévation (invite UAC).
pub fn verbe_de_lancement(administrateur: bool) -> &'static str {
    if administrateur { "runas" } else { "open" }
}

/// Ce qu'on écrit dans un raccourci de jeu.
pub struct ModeleRaccourci<'a> {
    pub cible: &'a Path,
    pub arguments: &'a str,
    /// Dossier dans lequel la cible démarre.
    pub dossier: &'a Path,
    /// Programme dont le raccourci prend l'icône.
    pub icone: &'a Path,
}

/// Image RGBA brute (largeur, hauteur, pixels).
pub struct ImageRgba {
    pub largeur: u32,
    pub hauteur: u32,
    pub pixels: Vec<u8>,
}

pub use imp::jouer_wav;

/// Boîte de message d'erreur. Sans console (`windows_subsystem`), c'est le seul
/// moyen de dire à l'utilisateur pourquoi le launcher se ferme au démarrage.
pub fn boite_erreur(titre: &str, texte: &str) {
    imp::boite_erreur(titre, texte);
}

/// Ouvre une page web. Seules les adresses HTTPS sont acceptées.
pub fn ouvrir_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Adresse refusée par sécurité.".into());
    }
    imp::ouvrir_navigateur(url)
}

/// Envoie un fichier ou un dossier à la corbeille (récupérable).
pub fn mettre_a_la_corbeille(chemin: &Path) -> Result<(), String> {
    trash::delete(chemin).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use super::{ImageRgba, Processus};
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
    };
    use windows::Win32::UI::Shell::{SHDefExtractIconW, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, HICON, ICONINFO, MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    pub fn boite_erreur(titre: &str, texte: &str) {
        let (titre, texte) = (HSTRING::from(titre), HSTRING::from(texte));
        // SAFETY: les deux HSTRING vivent jusqu'au retour de l'appel, qui est
        // bloquant ; aucune fenêtre parente.
        unsafe {
            MessageBoxW(None, &texte, &titre, MB_OK | MB_ICONERROR);
        }
    }

    /// Lance l'exécutable comme un double-clic dans l'Explorateur :
    /// gère l'élévation UAC et le dossier de travail.
    pub fn lancer(
        exe: &Path,
        arguments: &str,
        travail: Option<&Path>,
        administrateur: bool,
    ) -> Result<(), String> {
        let dossier = super::dossier_de_lancement(exe, travail);
        let exe_h = HSTRING::from(exe.as_os_str());
        let dossier_h = HSTRING::from(dossier.as_os_str());
        let args_h = HSTRING::from(arguments);
        let verbe_h = HSTRING::from(super::verbe_de_lancement(administrateur));

        // SAFETY: `exe_h`, `args_h` et `dossier_h` sont des HSTRING terminées par un
        // zéro qui vivent jusqu'au retour de l'appel ; les autres pointeurs sont des
        // constantes ou nuls, ce que ShellExecuteW accepte.
        let resultat =
            unsafe { ShellExecuteW(None, &verbe_h, &exe_h, &args_h, &dossier_h, SW_SHOWNORMAL) };
        let code = resultat.0 as isize;
        if code > 32 {
            return Ok(());
        }
        Err(match code {
            2 | 3 => "Fichier introuvable.".to_string(),
            5 => "Accès refusé (ou élévation annulée).".to_string(),
            8 => "Mémoire insuffisante.".to_string(),
            11 => "Ce fichier n'est pas un exécutable valide.".to_string(),
            _ => format!("Erreur de lancement (code {code})."),
        })
    }

    /// Ouvre l'Explorateur avec l'exe sélectionné.
    pub fn ouvrir_dans_explorateur(chemin: &Path) -> Result<(), String> {
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", chemin.display()))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn ouvrir_dossier(dossier: &Path) -> Result<(), String> {
        std::process::Command::new("explorer.exe")
            .arg(dossier)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Joue un WAV en mémoire sans bloquer. Le son est un simple agrément :
    /// un échec est ignoré.
    pub fn jouer_wav(wav: &'static [u8]) {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        // SAFETY: avec SND_MEMORY, le pointeur désigne les octets du WAV, et ils
        // sont `'static` : ils restent valides pendant toute la lecture asynchrone.
        let _ = unsafe {
            PlaySoundW(
                PCWSTR(wav.as_ptr().cast()),
                None,
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
    }

    pub fn ouvrir_navigateur(url: &str) -> Result<(), String> {
        let url_h = HSTRING::from(url);
        // SAFETY: `url_h` vit jusqu'au retour de l'appel, les autres pointeurs
        // sont des constantes ou nuls, ce que ShellExecuteW accepte.
        let resultat = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &url_h,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        let code = resultat.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(format!("Impossible d'ouvrir le navigateur (code {code})."))
        }
    }

    /// Extrait l'icône principale d'un exe en haute définition (jusqu'à 256 px).
    pub fn extraire_icone(exe: &Path, taille: u32) -> Option<ImageRgba> {
        let chemin = HSTRING::from(exe.as_os_str());
        let mut hicon = HICON::default();
        // SAFETY: `chemin` est une HSTRING valide pendant l'appel et `hicon` une
        // destination qui nous appartient ; en cas d'échec elle reste invalide.
        unsafe {
            SHDefExtractIconW(&chemin, 0, 0, Some(&mut hicon), None, taille & 0xFFFF)
                .ok()
                .ok()?;
        }
        if hicon.is_invalid() {
            return None;
        }
        // SAFETY: `hicon` vient d'être créée et vérifiée non invalide ; elle n'est
        // détruite qu'après la conversion, et une seule fois.
        let image = unsafe { hicon_vers_rgba(hicon) };
        // SAFETY: `hicon` nous appartient (créée par SHDefExtractIconW) et plus
        // personne ne s'en sert après cette ligne.
        unsafe {
            let _ = DestroyIcon(hicon);
        }
        image
    }

    /// # Safety
    /// `hicon` doit être une icône valide, que l'appelant détruit ensuite.
    unsafe fn hicon_vers_rgba(hicon: HICON) -> Option<ImageRgba> {
        let mut info = ICONINFO::default();
        // SAFETY: `hicon` est valide (contrat de la fonction) et `info` est une
        // destination écrite par l'appel ; les bitmaps reçus sont libérés plus bas.
        unsafe { GetIconInfo(hicon, &mut info).ok()? };

        // SAFETY: un contexte compatible avec l'écran, que l'on supprime plus bas.
        let dc = unsafe { CreateCompatibleDC(None) };
        let resultat = (|| {
            if info.hbmColor.is_invalid() {
                return None;
            }
            // SAFETY: `hbmColor` est un bitmap valide (testé ci-dessus), non
            // sélectionné dans un contexte, et libéré seulement après la fermeture.
            let (l, h) = unsafe { dimensions(info.hbmColor)? };
            // SAFETY: `dc` et `hbmColor` sont valides, `l` et `h` viennent du bitmap.
            let mut pixels = unsafe { lire_bits(dc, info.hbmColor, l, h)? };

            // BGRA → RGBA
            for px in pixels.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }

            // Anciennes icônes sans canal alpha : on se sert du masque.
            if pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
                // SAFETY: même contrat ; un masque absent ou invalide fait renvoyer
                // `None` à GetDIBits, jamais d'écriture hors du tampon.
                if let Some(masque) = unsafe { lire_bits(dc, info.hbmMask, l, h) } {
                    for (px, m) in pixels
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(masque.as_chunks::<4>().0)
                    {
                        px[3] = if m[0] == 0 { 255 } else { 0 };
                    }
                } else {
                    for px in pixels.as_chunks_mut::<4>().0 {
                        px[3] = 255;
                    }
                }
            }
            Some(ImageRgba {
                largeur: l,
                hauteur: h,
                pixels,
            })
        })();

        // SAFETY: `dc` et les bitmaps de `info` sont à nous (créés plus haut, par
        // CreateCompatibleDC et GetIconInfo) et plus utilisés après le calcul.
        unsafe {
            let _ = DeleteDC(dc);
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor.into());
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(info.hbmMask.into());
            }
        }
        resultat
    }

    /// # Safety
    /// `bmp` doit être un bitmap valide.
    unsafe fn dimensions(bmp: HBITMAP) -> Option<(u32, u32)> {
        let mut b = BITMAP::default();
        // SAFETY: on passe la taille exacte de `BITMAP` et l'adresse de `b`, qui
        // vit pendant l'appel.
        let n = unsafe {
            GetObjectW(
                bmp.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut b as *mut BITMAP as *mut _),
            )
        };
        if n == 0 || b.bmWidth <= 0 || b.bmHeight <= 0 {
            return None;
        }
        Some((b.bmWidth as u32, b.bmHeight as u32))
    }

    /// Lit un bitmap en 32 bits, lignes de haut en bas.
    ///
    /// # Safety
    /// `dc` et `bmp` doivent être valides, `l` et `h` les dimensions de `bmp`.
    unsafe fn lire_bits(dc: HDC, bmp: HBITMAP, l: u32, h: u32) -> Option<Vec<u8>> {
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: l as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (l * h * 4) as usize];
        // SAFETY: le tampon fait exactement `l * h * 4` octets, ce que GetDIBits
        // écrit pour `h` lignes de `l` pixels en 32 bits ; `bmi` décrit ce format.
        let lignes = unsafe {
            GetDIBits(
                dc,
                bmp,
                0,
                h,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        (lignes as u32 == h).then_some(pixels)
    }

    /// Dossiers connus de Windows (profil, Documents, Bureau, Program Files…) à
    /// leur emplacement réel : l'utilisateur peut les avoir déplacés, vers
    /// OneDrive ou un autre disque, et les chemins usuels ne les retrouveraient pas.
    pub fn dossiers_connus() -> Vec<PathBuf> {
        use windows::Win32::UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
            FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_ProgramData,
            FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Public,
            FOLDERID_RoamingAppData, FOLDERID_SavedGames, FOLDERID_Videos, FOLDERID_Windows,
        };

        let identifiants = [
            FOLDERID_Profile,
            FOLDERID_Desktop,
            FOLDERID_Documents,
            FOLDERID_Downloads,
            FOLDERID_Pictures,
            FOLDERID_Music,
            FOLDERID_Videos,
            FOLDERID_SavedGames,
            FOLDERID_ProgramFiles,
            FOLDERID_ProgramFilesX86,
            FOLDERID_ProgramData,
            FOLDERID_RoamingAppData,
            FOLDERID_LocalAppData,
            FOLDERID_Public,
            FOLDERID_Windows,
        ];
        identifiants.iter().filter_map(chemin_connu).collect()
    }

    /// Le Bureau de l'utilisateur, à son emplacement réel (il peut être sous
    /// OneDrive).
    pub fn dossier_bureau() -> Option<PathBuf> {
        chemin_connu(&windows::Win32::UI::Shell::FOLDERID_Desktop)
    }

    /// Écrit un raccourci `.lnk` par l'API du système : Windows y range lui-même
    /// ce qu'il faut pour retrouver la cible, ce qu'un fichier écrit à la main
    /// ne garantit pas.
    pub fn ecrire_raccourci(modele: &super::ModeleRaccourci, fichier: &Path) -> Result<(), String> {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::Interface;

        let texte = |chemin: &Path| HSTRING::from(chemin.as_os_str());
        // SAFETY: l'appel n'a pas de pointeur en entrée. L'interface graphique
        // a déjà initialisé COM sur ce fil (S_FALSE) : seul un succès, qui
        // s'apparie à `CoUninitialize` plus bas, est compté.
        let initialise = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let resultat = (|| -> windows::core::Result<()> {
            // SAFETY: `ShellLink` est la classe standard du système ; l'objet
            // créé appartient à `lien` et est libéré à sa destruction.
            let lien: IShellLinkW =
                unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
            // SAFETY: les HSTRING passées vivent jusqu'au retour de chaque appel.
            unsafe {
                lien.SetPath(&texte(modele.cible))?;
                lien.SetArguments(&HSTRING::from(modele.arguments))?;
                lien.SetWorkingDirectory(&texte(modele.dossier))?;
                lien.SetIconLocation(&texte(modele.icone), 0)?;
            }
            let fichier_h = texte(fichier);
            let sur_disque: IPersistFile = lien.cast()?;
            // SAFETY: `fichier_h` vit jusqu'au retour de l'appel.
            unsafe { sur_disque.Save(&fichier_h, true) }
        })();
        if initialise {
            // SAFETY: apparié au `CoInitializeEx` réussi plus haut.
            unsafe { CoUninitialize() };
        }
        resultat.map_err(|e| e.to_string())
    }

    /// Chemin réel d'un dossier connu de Windows.
    fn chemin_connu(id: &windows::core::GUID) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};

        // `CoTaskMemFree` vit dans ole32, toujours présent : on le déclare ici
        // plutôt que d'activer une fonctionnalité de plus de la dépendance.
        #[link(name = "ole32")]
        unsafe extern "system" {
            fn CoTaskMemFree(pv: *const std::ffi::c_void);
        }

        // SAFETY: `id` pointe vers un GUID valide ; en cas de succès la
        // chaîne renvoyée est terminée par un zéro et nous appartient.
        let chaine = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
        // SAFETY: `chaine` est valide jusqu'au `CoTaskMemFree` plus bas ;
        // `as_wide` s'arrête au zéro final.
        let chemin = PathBuf::from(std::ffi::OsString::from_wide(unsafe { chaine.as_wide() }));
        // SAFETY: la mémoire vient de SHGetKnownFolderPath, qui demande
        // de la libérer ainsi ; `chaine` n'est plus utilisé ensuite.
        unsafe { CoTaskMemFree(chaine.0 as *const _) };
        Some(chemin)
    }

    /// Les processus en cours d'exécution, hors celui-ci.
    /// Les processus protégés (système, anti-triche…) sont simplement ignorés.
    pub fn processus_actifs() -> Vec<Processus> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        let moi = std::process::id();
        let mut chemins = Vec::new();
        // SAFETY: aucun pointeur en entrée ; la poignée reçue est fermée plus bas.
        let Ok(instantane) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
            return chemins;
        };
        let mut entree = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: `instantane` est une poignée valide et `entree` a sa taille
        // `dwSize` renseignée, comme l'exige l'API.
        if unsafe { Process32FirstW(instantane, &mut entree) }.is_ok() {
            loop {
                let pid = entree.th32ProcessID;
                if pid != 0
                    && pid != moi
                    && let Some((chemin, creation)) = chemin_processus(pid)
                {
                    chemins.push(Processus {
                        pid,
                        chemin,
                        creation,
                    });
                }
                // SAFETY: mêmes conditions que Process32FirstW ci-dessus.
                if unsafe { Process32NextW(instantane, &mut entree) }.is_err() {
                    break;
                }
            }
        }
        // SAFETY: `instantane` nous appartient et n'est plus utilisé ensuite.
        unsafe {
            let _ = CloseHandle(instantane);
        }
        chemins
    }

    /// Chemin de l'exécutable et instant de création du processus.
    fn chemin_processus(pid: u32) -> Option<(PathBuf, u64)> {
        use std::os::windows::ffi::OsStringExt;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        };
        use windows::core::PWSTR;

        // SAFETY: aucun pointeur en entrée ; un processus protégé fait échouer
        // l'appel, ce que `.ok()?` traduit en `None`.
        let processus =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut tampon = [0u16; 1024];
        let mut taille = tampon.len() as u32;
        // SAFETY: `processus` est une poignée valide ; `tampon` fait `taille`
        // caractères et l'API ne dépasse pas la capacité indiquée par `taille`.
        let ok = unsafe {
            QueryFullProcessImageNameW(
                processus,
                PROCESS_NAME_WIN32,
                PWSTR(tampon.as_mut_ptr()),
                &mut taille,
            )
        }
        .is_ok();
        let (mut creation, mut sortie, mut noyau, mut utilisateur) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: `processus` est une poignée valide et les quatre FILETIME sont
        // des sorties locales initialisées.
        let temps = unsafe {
            GetProcessTimes(
                processus,
                &mut creation,
                &mut sortie,
                &mut noyau,
                &mut utilisateur,
            )
        }
        .is_ok();
        // SAFETY: `processus` nous appartient (OpenProcess) et n'est plus utilisé.
        unsafe {
            let _ = CloseHandle(processus);
        }
        let instant = if temps {
            (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime)
        } else {
            0
        };
        ok.then(|| {
            let chemin = PathBuf::from(std::ffi::OsString::from_wide(&tampon[..taille as usize]));
            (chemin, instant)
        })
    }
}

// ---------------------------------------------------------------------------
// Autres systèmes (développement / tests)
// ---------------------------------------------------------------------------

#[cfg(not(windows))]
mod imp {
    use super::{ImageRgba, Processus};
    use std::path::Path;

    pub fn lancer(
        exe: &Path,
        arguments: &str,
        travail: Option<&Path>,
        _administrateur: bool,
    ) -> Result<(), String> {
        std::process::Command::new(exe)
            .args(arguments.split_whitespace())
            .current_dir(super::dossier_de_lancement(exe, travail))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn ouvrir_dans_explorateur(chemin: &Path) -> Result<(), String> {
        ouvrir_dossier(chemin.parent().unwrap_or(chemin))
    }

    pub fn ouvrir_dossier(dossier: &Path) -> Result<(), String> {
        std::process::Command::new("xdg-open")
            .arg(dossier)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn jouer_wav(_wav: &'static [u8]) {}

    pub fn boite_erreur(titre: &str, texte: &str) {
        eprintln!("{titre} : {texte}");
    }

    pub fn ouvrir_navigateur(url: &str) -> Result<(), String> {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn extraire_icone(_exe: &Path, _taille: u32) -> Option<ImageRgba> {
        None
    }

    /// Pas de dossiers connus hors de Windows.
    pub fn dossiers_connus() -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    pub fn dossier_bureau() -> Option<std::path::PathBuf> {
        None
    }

    pub fn ecrire_raccourci(_: &super::ModeleRaccourci, _: &Path) -> Result<(), String> {
        Err("Les raccourcis ne se créent que sous Windows.".to_string())
    }

    /// Sous Linux, via `/proc` ; ailleurs, liste vide.
    pub fn processus_actifs() -> Vec<Processus> {
        let moi = std::process::id();
        let Ok(entrees) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        entrees
            .flatten()
            .filter_map(|e| {
                let pid: u32 = e.file_name().to_string_lossy().parse().ok()?;
                (pid != moi).then_some(())?;
                let creation = std::fs::metadata(e.path())
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                Some(Processus {
                    pid,
                    chemin: std::fs::read_link(e.path().join("exe")).ok()?,
                    creation,
                })
            })
            .collect()
    }
}

pub use imp::{
    dossier_bureau, dossiers_connus, ecrire_raccourci, extraire_icone, lancer,
    ouvrir_dans_explorateur, ouvrir_dossier, processus_actifs,
};

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn processus_actifs_contient_cargo() {
        let liste = super::processus_actifs();
        assert!(liste.iter().all(|p| p.chemin.is_absolute()));
        assert!(
            liste.iter().any(|p| p
                .chemin
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("cargo.exe"))),
            "cargo.exe devrait être visible pendant les tests"
        );
    }

    #[test]
    fn processus_actifs_exclut_le_launcher_lui_meme() {
        let moi = std::process::id();
        assert!(super::processus_actifs().iter().all(|p| p.pid != moi));
    }

    #[test]
    fn chaque_processus_porte_son_instant_de_creation() {
        let liste = super::processus_actifs();
        let cargo = liste
            .iter()
            .find(|p| {
                p.chemin
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("cargo.exe"))
            })
            .expect("cargo.exe tourne pendant les tests");
        assert!(cargo.creation > 0, "instant de création absent");
        // Deux relevés successifs donnent le même instant pour le même processus.
        let encore = super::processus_actifs();
        assert!(
            encore
                .iter()
                .any(|p| p.pid == cargo.pid && p.creation == cargo.creation)
        );
    }

    #[cfg(windows)]
    #[test]
    fn l_icone_d_un_programme_windows_s_extrait_en_rgba() {
        let windir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap());
        let image = super::extraire_icone(&windir.join("System32\notepad.exe"), 64)
            .or_else(|| super::extraire_icone(&windir.join("explorer.exe"), 64))
            .expect("un programme de Windows a une icône");
        assert!(image.largeur > 0 && image.hauteur > 0);
        assert_eq!(image.pixels.len() as u32, image.largeur * image.hauteur * 4);
        assert!(
            image.pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0),
            "icône entièrement transparente"
        );
    }

    #[test]
    fn une_adresse_non_https_est_refusee_sans_ouvrir_le_navigateur() {
        assert!(super::ouvrir_url("http://exemple.test").is_err());
        assert!(super::ouvrir_url("file:///C:/Windows/notepad.exe").is_err());
    }
}

#[cfg(test)]
mod tests_options {
    use super::*;

    #[test]
    fn le_dossier_de_travail_choisi_remplace_celui_de_l_exe() {
        let exe = Path::new("C:/jeux/a/bin/a.exe");
        assert_eq!(
            dossier_de_lancement(exe, None),
            PathBuf::from("C:/jeux/a/bin")
        );
        let choisi = Path::new("C:/jeux/a/donnees");
        assert_eq!(dossier_de_lancement(exe, Some(choisi)), choisi);
    }

    #[test]
    fn le_verbe_demande_les_droits_administrateur_seulement_si_voulu() {
        assert_eq!(verbe_de_lancement(false), "open");
        assert_eq!(verbe_de_lancement(true), "runas");
    }
}
