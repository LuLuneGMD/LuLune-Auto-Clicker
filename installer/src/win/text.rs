//! Installer strings, English and French. `{name}` is the product name.

use super::brand::NAME;
use super::sys::Lang;

const EN: &[(&str, &str)] = &[
    ("tagline", "Fast, precise and lightweight auto clicker"),
    ("version", "Version {version}"),
    ("install", "Install"),
    ("update", "Update"),
    ("repair", "Repair"),
    ("reinstall", "Install this version"),
    ("installedSame", "Version {version} is already installed."),
    ("installedOlder", "Version {version} is installed: this updates it, settings stay."),
    ("installedNewer", "A newer version ({version}) is installed."),
    ("options", "Options"),
    ("folder", "Install folder"),
    ("browse", "Browse…"),
    ("folderTitle", "Choose where to install {name}"),
    ("desktop", "Desktop shortcut"),
    ("autostart", "Start with Windows"),
    ("noAdmin", "No administrator rights needed"),
    ("size", "{size} MB"),
    ("installing", "Installing {name}"),
    ("updating", "Updating {name}"),
    ("stepClosing", "Closing {name}…"),
    ("stepExtracting", "Copying files…"),
    ("stepShortcuts", "Creating shortcuts…"),
    ("stepRegistering", "Registering with Windows…"),
    ("stepFinishing", "Finishing…"),
    ("stepRemoving", "Removing files…"),
    ("doneInstall", "{name} is installed"),
    ("doneUpdate", "{name} is up to date"),
    ("doneText", "You will find it in the Start menu."),
    ("restarting", "Restarting {name}…"),
    ("closingSoon", "This window closes by itself."),
    ("launch", "Launch"),
    ("close", "Close"),
    ("minimize", "Minimize"),
    ("uninstallTitle", "Uninstall {name}?"),
    ("uninstallText", "The app, its shortcuts and its entry in Windows will be removed."),
    ("keepSettings", "Keep my settings and statistics"),
    ("uninstall", "Uninstall"),
    ("cancel", "Cancel"),
    ("uninstalling", "Uninstalling {name}"),
    ("doneUninstall", "{name} has been removed"),
    ("doneUninstallKeep", "Your settings are kept for a future install."),
    ("doneUninstallClean", "Nothing was left behind."),
    ("errorTitle", "Something went wrong"),
    ("retry", "Try again"),
    ("noPayload", "This installer is incomplete: it does not contain {name}. Build it with the packaging script."),
    ("webview", "{name} needs the Microsoft Edge WebView2 Runtime, which is part of Windows 11 and of up-to-date Windows 10. Install it from https://go.microsoft.com/fwlink/p/?LinkId=2124703, then run this installer again."),
    ("fallbackInstall", "Install {name} {version} for this user?"),
    ("fallbackUninstall", "Uninstall {name}? Settings are kept."),
    ("fallbackDone", "{name} is installed."),
    ("running", "{name} is running and will be closed."),
];

const FR: &[(&str, &str)] = &[
    ("tagline", "Auto-clicker rapide, précis et léger"),
    ("version", "Version {version}"),
    ("install", "Installer"),
    ("update", "Mettre à jour"),
    ("repair", "Réparer"),
    ("reinstall", "Installer cette version"),
    ("installedSame", "La version {version} est déjà installée."),
    ("installedOlder", "La version {version} est installée : elle sera mise à jour, vos réglages restent."),
    ("installedNewer", "Une version plus récente ({version}) est installée."),
    ("options", "Options"),
    ("folder", "Dossier d'installation"),
    ("browse", "Parcourir…"),
    ("folderTitle", "Choisir où installer {name}"),
    ("desktop", "Raccourci sur le Bureau"),
    ("autostart", "Lancer au démarrage de Windows"),
    ("noAdmin", "Aucun droit administrateur requis"),
    ("size", "{size} Mo"),
    ("installing", "Installation de {name}"),
    ("updating", "Mise à jour de {name}"),
    ("stepClosing", "Fermeture de {name}…"),
    ("stepExtracting", "Copie des fichiers…"),
    ("stepShortcuts", "Création des raccourcis…"),
    ("stepRegistering", "Enregistrement dans Windows…"),
    ("stepFinishing", "Finalisation…"),
    ("stepRemoving", "Suppression des fichiers…"),
    ("doneInstall", "{name} est installé"),
    ("doneUpdate", "{name} est à jour"),
    ("doneText", "Vous le retrouverez dans le menu Démarrer."),
    ("restarting", "Redémarrage de {name}…"),
    ("closingSoon", "Cette fenêtre se ferme toute seule."),
    ("launch", "Lancer"),
    ("close", "Fermer"),
    ("minimize", "Réduire"),
    ("uninstallTitle", "Désinstaller {name} ?"),
    ("uninstallText", "L'application, ses raccourcis et son entrée dans Windows seront supprimés."),
    ("keepSettings", "Conserver mes réglages et statistiques"),
    ("uninstall", "Désinstaller"),
    ("cancel", "Annuler"),
    ("uninstalling", "Désinstallation de {name}"),
    ("doneUninstall", "{name} a été désinstallé"),
    ("doneUninstallKeep", "Vos réglages sont conservés pour une prochaine installation."),
    ("doneUninstallClean", "Rien n'a été laissé derrière."),
    ("errorTitle", "Un problème est survenu"),
    ("retry", "Réessayer"),
    ("noPayload", "Ce programme d'installation est incomplet : il ne contient pas {name}. Construisez-le avec le script de packaging."),
    ("webview", "{name} a besoin de Microsoft Edge WebView2 Runtime, inclus dans Windows 11 et dans Windows 10 à jour. Installez-le depuis https://go.microsoft.com/fwlink/p/?LinkId=2124703, puis relancez ce programme."),
    ("fallbackInstall", "Installer {name} {version} pour cet utilisateur ?"),
    ("fallbackUninstall", "Désinstaller {name} ? Les réglages sont conservés."),
    ("fallbackDone", "{name} est installé."),
    ("running", "{name} est ouvert et va être fermé."),
];

fn table(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => EN,
        Lang::Fr => FR,
    }
}

pub fn get(lang: Lang, key: &str) -> String {
    let raw = table(lang).iter().chain(EN).find(|(k, _)| *k == key).map_or(key, |(_, v)| v);
    raw.replace("{name}", NAME)
}

/// All strings for the page, `{name}` already filled in.
pub fn all(lang: Lang) -> serde_json::Value {
    let map = table(lang).iter().map(|(k, _)| (k.to_string(), serde_json::Value::String(get(lang, k)))).collect();
    serde_json::Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::{EN, FR};

    #[test]
    fn languages_have_the_same_keys() {
        let mut en: Vec<_> = EN.iter().map(|(k, _)| *k).collect();
        let mut fr: Vec<_> = FR.iter().map(|(k, _)| *k).collect();
        en.sort_unstable();
        fr.sort_unstable();
        assert_eq!(en, fr);
    }
}
