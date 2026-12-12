//! Interface texts: English in the code, French when the system is in French.

use std::sync::OnceLock;

const FRENCH: &[(&str, &str)] = &[
    ("Product labels", "Étiquettes produits"),
    ("Scan a product", "Scannez un produit"),
    ("Barcode or reference, then Enter", "Code-barres ou référence, puis Entrée"),
    ("Printer", "Imprimante"),
    ("Refresh the list of printers", "Actualiser la liste des imprimantes"),
    ("Labels per scan", "Étiquettes par scan"),
    ("Settings", "Réglages"),
    ("Odoo address", "Adresse Odoo"),
    ("Database (optional)", "Base de données (facultatif)"),
    ("API key", "Clé API"),
    ("Language of the names (optional)", "Langue des noms (facultatif)"),
    ("Save and test", "Enregistrer et tester"),
    ("Print a test label", "Imprimer une étiquette de test"),
    ("Settings file:", "Fichier de réglages :"),
    ("Waiting for a scan…", "En attente d'un scan…"),
    ("Looking up", "Recherche de"),
    ("Testing the connection…", "Test de la connexion…"),
    ("Printing a test label…", "Impression d'une étiquette de test…"),
    ("Printed", "Imprimé"),
    ("Test label printed on", "Étiquette de test imprimée sur"),
    ("Unknown product", "Produit inconnu"),
    ("Several products have the reference", "Plusieurs produits ont la référence"),
    ("Connected to Odoo", "Connecté à Odoo"),
    ("products", "produits"),
    ("Enter the Odoo address and the API key in the settings.", "Indiquez l'adresse Odoo et la clé API dans les réglages."),
    ("Last labels", "Dernières étiquettes"),
    ("Print again", "Réimprimer"),
    ("no printer selected", "aucune imprimante sélectionnée"),
    ("Odoo refused the API key", "Odoo a refusé la clé API"),
    ("Odoo address or database not found", "Adresse Odoo ou base de données introuvable"),
    ("Odoo error", "Erreur Odoo"),
    ("cannot reach", "impossible de joindre"),
    ("unexpected answer from", "réponse inattendue de"),
    ("cannot run lp (is CUPS installed?)", "impossible de lancer lp (CUPS est-il installé ?)"),
    ("cannot open printer", "impossible d'ouvrir l'imprimante"),
    ("printing failed on", "échec de l'impression sur"),
];

fn french() -> bool {
    static FRENCH_LOCALE: OnceLock<bool> = OnceLock::new();
    // Tests read the English texts whatever the machine's language.
    !cfg!(test)
        && *FRENCH_LOCALE.get_or_init(|| {
            let locale = std::env::var("LABEL_STATION_LANG").ok().or_else(sys_locale::get_locale);
            locale.is_some_and(|l| l.to_lowercase().starts_with("fr"))
        })
}

pub fn tr(text: &'static str) -> &'static str {
    if french() { FRENCH.iter().find(|(english, _)| *english == text).map_or(text, |(_, french)| french) } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_has_one_translation() {
        for (i, (english, french)) in FRENCH.iter().enumerate() {
            assert!(!french.is_empty());
            assert!(FRENCH[..i].iter().all(|(other, _)| other != english), "duplicate: {english}");
        }
    }
}
