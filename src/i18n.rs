//! Interface texts: English in the code, French when the system is in French.

use std::sync::OnceLock;

const FRENCH: &[(&str, &str)] = &[
    // Window
    ("Product labels", "Étiquettes produits"),
    ("Settings", "Réglages"),
    (
        "This window does not have the keyboard: click in it before scanning.",
        "Cette fenêtre n'a pas le clavier : cliquez dedans avant de scanner.",
    ),
    ("Scan a product", "Scannez un produit"),
    ("Barcode or reference, then Enter", "Code-barres ou référence, puis Entrée"),
    ("Printer", "Imprimante"),
    ("label printer", "imprimante d'étiquettes"),
    ("Refresh the list of printers", "Actualiser la liste des imprimantes"),
    ("Labels per scan", "Étiquettes par scan"),
    ("Print automatically", "Impression automatique"),
    (
        "Print as soon as a product is scanned. Off: the label is shown first, print it with Enter.",
        "Imprimer dès qu'un produit est scanné. Décoché : l'étiquette s'affiche d'abord, Entrée l'imprime.",
    ),
    ("No printer selected.", "Aucune imprimante sélectionnée."),
    ("Printer not found: is it plugged in and switched on?", "Imprimante introuvable : est-elle branchée et allumée ?"),
    ("Paper from the driver:", "Format du pilote :"),
    ("Custom paper size", "Format personnalisé"),
    (
        "The driver has no paper of this size: the label is scaled to the printer's default paper.",
        "Le pilote n'a pas ce format : l'étiquette est mise à l'échelle du papier par défaut de l'imprimante.",
    ),
    ("For a Dymo, install its driver:", "Pour une Dymo, installez son pilote :"),
    // What happened
    ("Ready to scan", "Prêt à scanner"),
    ("Scan a barcode: the label prints at once.", "Scannez un code-barres : l'étiquette s'imprime aussitôt."),
    (
        "Scan a barcode: the label shows here, Enter prints it.",
        "Scannez un code-barres : l'étiquette s'affiche ici, Entrée l'imprime.",
    ),
    ("Odoo is not set up yet.", "Odoo n'est pas encore configuré."),
    ("Open the settings", "Ouvrir les réglages"),
    ("Looking up", "Recherche de"),
    ("Printing…", "Impression…"),
    ("Printed", "Imprimé"),
    ("label", "étiquette"),
    ("labels", "étiquettes"),
    ("Ready to print", "Prêt à imprimer"),
    ("Print", "Imprimer"),
    ("or press Enter", "ou appuyez sur Entrée"),
    ("Printing failed", "L'impression a échoué"),
    ("Try again", "Réessayer"),
    ("Test label printed on", "Étiquette de test imprimée sur"),
    ("Unknown product", "Produit inconnu"),
    ("Several products have the reference", "Plusieurs produits ont la référence"),
    ("Last labels", "Dernières étiquettes"),
    ("Print again", "Réimprimer"),
    // Orientation
    ("Turn the label a quarter turn", "Tourner l'étiquette d'un quart de tour"),
    (
        "When the label comes out sideways and cut off: some drivers feed it the other way round.",
        "Si l'étiquette sort de travers et coupée : certains pilotes la font avancer dans l'autre sens.",
    ),
    ("paper", "papier"),
    ("printer's default", "celui de l'imprimante"),
    ("label turned", "étiquette tournée"),
    ("roll's", "du rouleau :"),
    ("Paper (the roll's)", "Papier (celui du rouleau)"),
    ("in the queue", "en file d'attente"),
    ("Print again:", "Imprimer encore"),
    ("Shop logo on the label", "Logo du magasin sur l'étiquette"),
    ("Type to search…", "Tapez pour chercher…"),
    ("Automatic", "Automatique"),
    ("label not turned", "étiquette non tournée"),
    // Fun labels
    ("Fun label", "Étiquette rigolote"),
    ("Pick your drawing!", "Choisis ton dessin !"),
    ("Your name (if you like)", "Ton prénom (si tu veux)"),
    ("Print my label!", "Imprimer mon étiquette !"),
    ("Printed, here it comes!", "C'est imprimé, la voilà !"),
    ("Close", "Fermer"),
    // Settings
    ("Odoo address", "Adresse Odoo"),
    ("API key", "Clé API"),
    (
        "In Odoo: My profile → Account security → New API key",
        "Dans Odoo : Mon profil → Sécurité du compte → Nouvelle clé API",
    ),
    ("Language of the names", "Langue des noms"),
    ("Language of the Odoo user", "Langue de l'utilisateur Odoo"),
    ("Database (optional)", "Base de données (facultatif)"),
    ("Test the connection", "Tester la connexion"),
    ("Testing…", "Test en cours…"),
    ("Connected", "Connecté"),
    ("products visible", "produits visibles"),
    ("Label", "Étiquette"),
    ("Width", "Largeur"),
    ("Height", "Hauteur"),
    ("Print a test label", "Imprimer une étiquette de test"),
    ("Printing a test label…", "Impression d'une étiquette de test…"),
    ("Settings file:", "Fichier de réglages :"),
    ("Save", "Enregistrer"),
    ("Cancel", "Annuler"),
    // Errors
    ("no printer selected", "aucune imprimante sélectionnée"),
    ("Odoo refused the API key", "Odoo a refusé la clé API"),
    ("Odoo address or database not found", "Adresse Odoo ou base de données introuvable"),
    ("Odoo error", "Erreur Odoo"),
    ("cannot reach", "impossible de joindre"),
    ("unexpected answer from", "réponse inattendue de"),
    ("cannot run lp (is CUPS installed?)", "impossible de lancer lp (CUPS est-il installé ?)"),
    ("cannot open printer", "impossible d'ouvrir l'imprimante"),
    ("printing failed on", "échec de l'impression sur"),
    // Stock
    ("Stock journal", "Journal du stock"),
    ("Add to the stock at each scan", "Ajouter au stock à chaque scan"),
    ("per scan", "par scan"),
    (
        "For new goods: each scan adds as many items to the stock in Odoo as labels per scan. Off at each start.",
        "Pour la nouvelle marchandise : chaque scan ajoute au stock dans Odoo autant d'articles que d'étiquettes par scan. Décoché à chaque démarrage.",
    ),
    ("Stock not tracked in Odoo for this product.", "Stock non suivi dans Odoo pour ce produit."),
    ("Stock not changed:", "Stock pas modifié :"),
    ("Stock added:", "Stock ajouté :"),
    ("Addition undone, stock:", "Ajout annulé, stock :"),
    ("Stock:", "Stock :"),
    ("stock not tracked", "stock non suivi"),
    ("unchanged", "pas modifié"),
    ("Undo: take off", "Annuler : retirer"),
    ("Add", "Ajouter"),
    ("to the stock", "au stock"),
    ("Updating the stock…", "Mise à jour du stock…"),
    ("Could not save the journal:", "Impossible d'enregistrer le journal :"),
    (
        "Every scan and what it did to the stock in Odoo, newest first.",
        "Chaque scan et ce qu'il a fait au stock dans Odoo, les plus récents en haut.",
    ),
    ("Nothing in the journal for this period.", "Rien dans le journal pour cette période."),
    ("Since:", "Depuis :"),
    ("Detail", "Détail"),
    ("Open in Odoo", "Ouvrir dans Odoo"),
    ("See in the journal", "Voir dans le journal"),
    (
        "The product's form in Odoo (Point of Sale › Products), in the browser",
        "La fiche du produit dans Odoo (Point de vente › Produits), dans le navigateur",
    ),
    ("Previous", "Précédent"),
    ("Next", "Suivant"),
    ("Page", "Page"),
    ("products", "produits"),
    ("Redo the addition:", "Rétablir l'ajout :"),
    ("scans", "scans"),
    ("scan", "scan"),
    ("For this product, over", "Pour ce produit, sur"),
    ("1 h", "1 h"),
    ("8 h", "8 h"),
    ("24 h", "24 h"),
    ("7 days", "7 jours"),
    ("30 days", "30 jours"),
    ("All", "Tout"),
    ("not changed:", "pas modifié :"),
    ("undo", "annulation"),
    ("added afterwards", "ajouté après coup"),
    ("undone below", "annulé ensuite"),
    ("added below", "ajouté ensuite"),
    ("Odoo did not apply the adjustment", "Odoo n'a pas appliqué l'ajustement"),
    ("the stock kept changing in Odoo, try again", "le stock n'arrêtait pas de changer dans Odoo, réessayez"),
    (
        "This line belongs to another Odoo database: nothing was changed.",
        "Cette ligne appartient à une autre base Odoo : rien n'a été modifié.",
    ),
    (
        "Odoo did not answer: the stock may have changed. Check it in Odoo before trying again.",
        "Odoo n'a pas répondu : le stock a peut-être changé. Vérifiez dans Odoo avant de recommencer.",
    ),
    ("maybe changed, check in Odoo", "peut-être modifié, vérifiez dans Odoo"),
    ("no warehouse in Odoo", "aucun entrepôt dans Odoo"),
    ("product not found", "produit introuvable"),
];

pub fn french() -> bool {
    static FRENCH_LOCALE: OnceLock<bool> = OnceLock::new();
    // Tests read the English texts whatever the machine's language.
    !cfg!(test)
        && *FRENCH_LOCALE.get_or_init(|| {
            let locale = std::env::var("KRAKITEQUE_LANG").ok().or_else(sys_locale::get_locale);
            locale.is_some_and(|l| l.to_lowercase().starts_with("fr"))
        })
}

pub fn tr(text: &'static str) -> &'static str {
    if french() { FRENCH.iter().find(|(english, _)| *english == text).map_or(text, |(_, french)| french) } else { text }
}

/// "1 label", "3 labels".
pub fn labels(count: u32) -> String {
    format!("{count} {}", if count == 1 { tr("label") } else { tr("labels") })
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

    #[test]
    fn every_text_of_the_code_is_translated() {
        let sources = [
            include_str!("app.rs"),
            include_str!("odoo.rs"),
            include_str!("journal.rs"),
            include_str!("printer/mod.rs"),
        ];
        for source in sources {
            for (_, rest) in source.match_indices("tr(\"").map(|(i, _)| source.split_at(i + 4)) {
                let text = &rest[..rest.find("\")").unwrap()];
                assert!(FRENCH.iter().any(|(english, _)| *english == text), "not translated: {text}");
            }
        }
    }
}
