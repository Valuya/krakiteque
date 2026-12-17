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
    ("was", "était"),
    ("Undo: back to", "Annuler : revenir à"),
    ("Also show the scans that changed nothing", "Afficher aussi les scans sans changement de stock"),
    ("Undo: take off", "Annuler : retirer"),
    ("Add", "Ajouter"),
    ("to the stock", "au stock"),
    ("Updating the stock…", "Mise à jour du stock…"),
    ("Could not save the journal:", "Impossible d'enregistrer le journal :"),
    (
        "What the scans changed in the stock in Odoo, newest first.",
        "Ce que les scans ont changé au stock dans Odoo, les plus récents en haut.",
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
        "Odoo did not answer: checking whether the stock changed…",
        "Odoo n'a pas répondu : vérification du stock en cours…",
    ),
    ("Odoo did not answer, checking…", "Odoo n'a pas répondu, vérification en cours…"),
    ("checking with Odoo…", "vérification dans Odoo…"),
    ("no warehouse in Odoo", "aucun entrepôt dans Odoo"),
    ("product not found", "produit introuvable"),
    // Product search, barcodes
    (
        "Start of the barcodes Krakiteque makes: digits for standard EAN-13 codes (040, 045 to 049), letters for the shop's own (SHOP)",
        "Début des codes-barres que Krakiteque crée : des chiffres pour des EAN-13 standard (040, 045 à 049), des lettres pour ceux du magasin (SHOP)",
    ),
    (
        "The barcode prefix takes letters and digits only.",
        "Le préfixe des codes-barres ne prend que des lettres et des chiffres.",
    ),
    (
        "A prefix of digits must start with 040 or 045 to 049, with 6 digits at most.",
        "Un préfixe en chiffres doit commencer par 040 ou 045 à 049, 6 chiffres au plus.",
    ),
    ("No barcode number left for this prefix.", "Plus de numéro de code-barres libre pour ce préfixe."),
    ("See Settings, Odoo section.", "Voir Réglages, section Odoo."),
    ("a standard EAN-13, like", "un EAN-13 standard, comme"),
    ("one of the shop's own, like", "un du magasin, comme"),
    ("Krakiteque gives it a new one:", "Krakiteque lui en donne un nouveau :"),
    ("e.g.", "par ex."),
    ("No barcodes made.", "Aucun code-barres créé."),
    ("Search", "Rechercher"),
    ("Search for the product by name", "Chercher le produit par son nom"),
    ("Search by name", "Chercher par nom"),
    (
        "Find a product by its name, brand, reference, category or price",
        "Trouver un produit par son nom, sa marque, sa référence, sa catégorie ou son prix",
    ),
    ("Barcode prefix", "Préfixe des codes-barres"),
    ("which one is it?", "lequel est-ce ?"),
    ("No product has the code", "Aucun produit n'a le code"),
    ("Is it one of these?", "Est-ce l'un de ceux-ci ?"),
    ("Find a product", "Trouver un produit"),
    ("Words of the name, brand, reference or barcode", "Mots du nom, de la marque, de la référence ou du code-barres"),
    ("Brand", "Marque"),
    ("Reference", "Référence"),
    ("Category", "Catégorie"),
    ("All categories", "Toutes les catégories"),
    ("Price", "Prix"),
    ("from", "de"),
    ("to", "à"),
    ("Only products without a barcode", "Seulement les produits sans code-barres"),
    ("Type a few words, then Enter.", "Tapez quelques mots, puis Entrée."),
    ("Searching…", "Recherche…"),
    ("No product found.", "Aucun produit trouvé."),
    ("Products", "Produits"),
    ("add words to narrow the list.", "ajoutez des mots pour affiner la liste."),
    ("click the right one.", "cliquez sur le bon."),
    ("no barcode", "pas de code-barres"),
    ("No barcode: a scan cannot find this product.", "Pas de code-barres : un scan ne peut pas trouver ce produit."),
    ("Generate a barcode", "Générer un code-barres"),
    ("New barcode…", "Nouveau code-barres…"),
    ("Replace the barcode, or add another one", "Remplacer le code-barres, ou en ajouter un autre"),
    ("Barcode", "Code-barres"),
    ("New barcode, saved in Odoo:", "Nouveau code-barres, enregistré dans Odoo :"),
    (
        "The label on show has it: print it and stick it on the product.",
        "L'étiquette affichée le porte : imprimez-la et collez-la sur le produit.",
    ),
    ("This product has no barcode.", "Ce produit n'a pas de code-barres."),
    ("Barcode now:", "Code-barres actuel :"),
    ("Add a second barcode", "Ajouter un deuxième code-barres"),
    ("Both barcodes will find the product.", "Les deux codes-barres trouveront le produit."),
    ("Replace the barcode", "Remplacer le code-barres"),
    ("The old barcode will no longer find the product.", "L'ancien code-barres ne trouvera plus le produit."),
    ("Saving in Odoo…", "Enregistrement dans Odoo…"),
    ("No barcode prefix in the settings.", "Pas de préfixe de code-barres dans les réglages."),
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
    fn refused_prefixes_are_translated() {
        use crate::own_barcode::Refused;
        for refused in [Refused::Empty, Refused::Characters, Refused::Digits] {
            assert!(FRENCH.iter().any(|(english, _)| *english == refused.text()), "{}", refused.text());
        }
    }

    #[test]
    fn every_text_of_the_code_is_translated() {
        let sources = [
            include_str!("app.rs"),
            include_str!("odoo.rs"),
            include_str!("journal.rs"),
            include_str!("printer/mod.rs"),
            include_str!("app/search.rs"),
            include_str!("app/new_barcode.rs"),
        ];
        for source in sources {
            for (_, rest) in source.match_indices("tr(\"").map(|(i, _)| source.split_at(i + 4)) {
                let text = &rest[..rest.find("\")").unwrap()];
                assert!(FRENCH.iter().any(|(english, _)| *english == text), "not translated: {text}");
            }
        }
    }
}
