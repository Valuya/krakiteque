//! Interface texts: English in the code, French or Dutch when the system is in one of them.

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
    ("Detail:", "Détail :"),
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
    ("Type, then pick", "Tapez, puis choisissez"),
    ("since", "du"),
    ("until", "au"),
    ("d", "J"),
    ("The last", "Les"),
    ("days", "derniers jours"),
    ("dd/mm/yyyy", "jj/mm/aaaa"),
    ("Pick in a calendar", "Choisir dans un calendrier"),
    ("Mo", "L"),
    ("Tu", "M"),
    ("We", "M"),
    ("Th", "J"),
    ("Fr", "V"),
    ("Sa", "S"),
    ("Su", "D"),
    ("January", "Janvier"),
    ("February", "Février"),
    ("March", "Mars"),
    ("April", "Avril"),
    ("May", "Mai"),
    ("June", "Juin"),
    ("July", "Juillet"),
    ("August", "Août"),
    ("September", "Septembre"),
    ("October", "Octobre"),
    ("November", "Novembre"),
    ("December", "Décembre"),
    ("More criteria", "Plus de critères"),
    ("Added", "Ajouté"),
    ("Updated", "Mis à jour"),
    ("Stock", "Stock"),
    ("Any", "Tous"),
    ("In stock", "En stock"),
    ("Out of stock", "En rupture"),
    ("Negative", "Négatif"),
    ("Yes", "Oui"),
    ("No", "Non"),
    ("Sold at the till", "En caisse"),
    ("On the website", "Sur le site web"),
    ("Supplier", "Fournisseur"),
    ("Archived", "Archivés"),
    ("Not shown", "Masqués"),
    ("Only them", "Seulement eux"),
    ("Shown too", "Inclus"),
    ("By name", "Par nom"),
    ("Newest first", "Plus récents d'abord"),
    ("Last updated first", "Derniers modifiés d'abord"),
    ("Cheapest first", "Moins chers d'abord"),
    ("Dearest first", "Plus chers d'abord"),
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

const DUTCH: &[(&str, &str)] = &[
    ("Product labels", "Productetiketten"),
    ("Settings", "Instellingen"),
    (
        "This window does not have the keyboard: click in it before scanning.",
        "Dit venster heeft het toetsenbord niet: klik erin voor u scant.",
    ),
    ("Scan a product", "Scan een product"),
    ("Barcode or reference, then Enter", "Barcode of referentie, dan Enter"),
    ("Printer", "Printer"),
    ("label printer", "etikettenprinter"),
    ("Refresh the list of printers", "De lijst met printers vernieuwen"),
    ("Labels per scan", "Etiketten per scan"),
    ("Print automatically", "Automatisch afdrukken"),
    (
        "Print as soon as a product is scanned. Off: the label is shown first, print it with Enter.",
        "Afdrukken zodra een product gescand is. Uit: het etiket wordt eerst getoond, Enter drukt het af.",
    ),
    ("No printer selected.", "Geen printer gekozen."),
    (
        "Printer not found: is it plugged in and switched on?",
        "Printer niet gevonden: is hij aangesloten en ingeschakeld?",
    ),
    ("Paper from the driver:", "Formaat van het stuurprogramma:"),
    ("Custom paper size", "Aangepast formaat"),
    (
        "The driver has no paper of this size: the label is scaled to the printer's default paper.",
        "Het stuurprogramma heeft dit formaat niet: het etiket wordt geschaald naar het standaardpapier van de printer.",
    ),
    ("For a Dymo, install its driver:", "Voor een Dymo, installeer het stuurprogramma:"),
    ("Ready to scan", "Klaar om te scannen"),
    ("Scan a barcode: the label prints at once.", "Scan een barcode: het etiket wordt meteen afgedrukt."),
    (
        "Scan a barcode: the label shows here, Enter prints it.",
        "Scan een barcode: het etiket verschijnt hier, Enter drukt het af.",
    ),
    ("Odoo is not set up yet.", "Odoo is nog niet ingesteld."),
    ("Open the settings", "Instellingen openen"),
    ("Looking up", "Opzoeken van"),
    ("Printing…", "Afdrukken…"),
    ("Printed", "Afgedrukt"),
    ("label", "etiket"),
    ("labels", "etiketten"),
    ("Ready to print", "Klaar om af te drukken"),
    ("Print", "Afdrukken"),
    ("or press Enter", "of druk op Enter"),
    ("Printing failed", "Afdrukken mislukt"),
    ("Try again", "Opnieuw proberen"),
    ("Test label printed on", "Testetiket afgedrukt op"),
    ("Unknown product", "Onbekend product"),
    ("Several products have the reference", "Meerdere producten hebben de referentie"),
    ("Last labels", "Laatste etiketten"),
    ("Print again", "Opnieuw afdrukken"),
    ("Turn the label a quarter turn", "Het etiket een kwartslag draaien"),
    (
        "When the label comes out sideways and cut off: some drivers feed it the other way round.",
        "Als het etiket schuin en afgesneden uitkomt: sommige stuurprogramma's voeren het andersom in.",
    ),
    ("paper", "papier"),
    ("printer's default", "dat van de printer"),
    ("label turned", "etiket gedraaid"),
    ("roll's", "van de rol:"),
    ("Paper (the roll's)", "Papier (dat van de rol)"),
    ("in the queue", "in de wachtrij"),
    ("Print again:", "Nog eens afdrukken:"),
    ("Shop logo on the label", "Logo van de winkel op het etiket"),
    ("Type to search…", "Typ om te zoeken…"),
    ("Automatic", "Automatisch"),
    ("label not turned", "etiket niet gedraaid"),
    ("Fun label", "Grappig etiket"),
    ("Pick your drawing!", "Kies je tekening!"),
    ("Your name (if you like)", "Je voornaam (als je wilt)"),
    ("Print my label!", "Druk mijn etiket af!"),
    ("Printed, here it comes!", "Afgedrukt, daar komt het!"),
    ("Close", "Sluiten"),
    ("Odoo address", "Odoo-adres"),
    ("API key", "API-sleutel"),
    (
        "In Odoo: My profile → Account security → New API key",
        "In Odoo: Mijn profiel → Accountbeveiliging → Nieuwe API-sleutel",
    ),
    ("Language of the names", "Taal van de namen"),
    ("Language of the Odoo user", "Taal van de Odoo-gebruiker"),
    ("Database (optional)", "Database (optioneel)"),
    ("Test the connection", "De verbinding testen"),
    ("Testing…", "Testen…"),
    ("Connected", "Verbonden"),
    ("products visible", "zichtbare producten"),
    ("Label", "Etiket"),
    ("Width", "Breedte"),
    ("Height", "Hoogte"),
    ("Print a test label", "Een testetiket afdrukken"),
    ("Printing a test label…", "Testetiket afdrukken…"),
    ("Settings file:", "Instellingenbestand:"),
    ("Save", "Opslaan"),
    ("Cancel", "Annuleren"),
    ("no printer selected", "geen printer gekozen"),
    ("Odoo refused the API key", "Odoo weigerde de API-sleutel"),
    ("Odoo address or database not found", "Odoo-adres of database niet gevonden"),
    ("Odoo error", "Odoo-fout"),
    ("cannot reach", "kan niet bereiken:"),
    ("unexpected answer from", "onverwacht antwoord van"),
    ("cannot run lp (is CUPS installed?)", "kan lp niet starten (is CUPS geïnstalleerd?)"),
    ("cannot open printer", "kan de printer niet openen"),
    ("printing failed on", "afdrukken mislukt op"),
    ("Stock journal", "Voorraadjournaal"),
    ("Add to the stock at each scan", "Bij elke scan aan de voorraad toevoegen"),
    ("per scan", "per scan"),
    (
        "For new goods: each scan adds as many items to the stock in Odoo as labels per scan. Off at each start.",
        "Voor nieuwe goederen: elke scan voegt in Odoo zoveel stuks aan de voorraad toe als etiketten per scan. Uit bij elke start.",
    ),
    ("Stock not tracked in Odoo for this product.", "Voorraad niet bijgehouden in Odoo voor dit product."),
    ("Stock not changed:", "Voorraad niet gewijzigd:"),
    ("Stock added:", "Voorraad toegevoegd:"),
    ("Addition undone, stock:", "Toevoeging ongedaan gemaakt, voorraad:"),
    ("Stock:", "Voorraad:"),
    ("stock not tracked", "voorraad niet bijgehouden"),
    ("unchanged", "ongewijzigd"),
    ("Undo: take off", "Ongedaan maken: neem weg"),
    ("Add", "Voeg"),
    ("to the stock", "toe aan de voorraad"),
    ("Updating the stock…", "Voorraad bijwerken…"),
    ("Could not save the journal:", "Kon het journaal niet opslaan:"),
    (
        "What the scans changed in the stock in Odoo, newest first.",
        "Wat de scans aan de voorraad in Odoo veranderden, nieuwste eerst.",
    ),
    ("Also show the scans that changed nothing", "Ook de scans tonen die niets veranderden"),
    ("was", "was"),
    ("Undo: back to", "Ongedaan maken: terug naar"),
    ("Nothing in the journal for this period.", "Niets in het journaal voor deze periode."),
    ("Since:", "Sinds:"),
    ("Detail:", "Detail:"),
    ("Open in Odoo", "Openen in Odoo"),
    ("See in the journal", "Bekijken in het journaal"),
    (
        "The product's form in Odoo (Point of Sale › Products), in the browser",
        "De productfiche in Odoo (Kassa › Producten), in de browser",
    ),
    ("Previous", "Vorige"),
    ("Next", "Volgende"),
    ("Page", "Pagina"),
    ("products", "producten"),
    ("Redo the addition:", "De toevoeging herstellen:"),
    ("scans", "scans"),
    ("scan", "scan"),
    ("For this product, over", "Voor dit product, over"),
    ("1 h", "1 u"),
    ("8 h", "8 u"),
    ("24 h", "24 u"),
    ("7 days", "7 dagen"),
    ("30 days", "30 dagen"),
    ("All", "Alles"),
    ("not changed:", "niet gewijzigd:"),
    ("undo", "ongedaan gemaakt"),
    ("added afterwards", "achteraf toegevoegd"),
    ("undone below", "daarna ongedaan gemaakt"),
    ("added below", "daarna toegevoegd"),
    ("Odoo did not apply the adjustment", "Odoo heeft de aanpassing niet toegepast"),
    ("the stock kept changing in Odoo, try again", "de voorraad bleef veranderen in Odoo, probeer opnieuw"),
    (
        "This line belongs to another Odoo database: nothing was changed.",
        "Deze regel hoort bij een andere Odoo-database: er is niets gewijzigd.",
    ),
    (
        "Odoo did not answer: checking whether the stock changed…",
        "Odoo antwoordde niet: controleren of de voorraad veranderd is…",
    ),
    ("Odoo did not answer, checking…", "Odoo antwoordde niet, controleren…"),
    ("checking with Odoo…", "controleren in Odoo…"),
    ("no warehouse in Odoo", "geen magazijn in Odoo"),
    ("product not found", "product niet gevonden"),
    (
        "Start of the barcodes Krakiteque makes: digits for standard EAN-13 codes (040, 045 to 049), letters for the shop's own (SHOP)",
        "Begin van de barcodes die Krakiteque maakt: cijfers voor standaard EAN-13-codes (040, 045 tot 049), letters voor die van de winkel (SHOP)",
    ),
    ("The barcode prefix takes letters and digits only.", "Het barcodevoorvoegsel neemt alleen letters en cijfers."),
    (
        "A prefix of digits must start with 040 or 045 to 049, with 6 digits at most.",
        "Een voorvoegsel in cijfers moet beginnen met 040 of 045 tot 049, met hoogstens 6 cijfers.",
    ),
    ("No barcode number left for this prefix.", "Geen vrij barcodenummer meer voor dit voorvoegsel."),
    ("See Settings, Odoo section.", "Zie Instellingen, deel Odoo."),
    ("a standard EAN-13, like", "een standaard EAN-13, zoals"),
    ("one of the shop's own, like", "een van de winkel, zoals"),
    ("Krakiteque gives it a new one:", "Krakiteque geeft het een nieuwe:"),
    ("e.g.", "bv."),
    ("No barcodes made.", "Geen barcodes gemaakt."),
    ("Search", "Zoeken"),
    ("Search for the product by name", "Het product op naam zoeken"),
    ("Search by name", "Zoeken op naam"),
    (
        "Find a product by its name, brand, reference, category or price",
        "Een product vinden op naam, merk, referentie, categorie of prijs",
    ),
    ("Barcode prefix", "Barcodevoorvoegsel"),
    ("which one is it?", "welke is het?"),
    ("No product has the code", "Geen product heeft de code"),
    ("Is it one of these?", "Is het een van deze?"),
    ("Find a product", "Een product vinden"),
    ("Words of the name, brand, reference or barcode", "Woorden uit naam, merk, referentie of barcode"),
    ("Brand", "Merk"),
    ("Type, then pick", "Typ en kies"),
    ("since", "van"),
    ("until", "t/m"),
    ("d", "d"),
    ("The last", "De laatste"),
    ("days", "dagen"),
    ("dd/mm/yyyy", "dd/mm/jjjj"),
    ("Pick in a calendar", "Kiezen in een kalender"),
    ("Mo", "ma"),
    ("Tu", "di"),
    ("We", "wo"),
    ("Th", "do"),
    ("Fr", "vr"),
    ("Sa", "za"),
    ("Su", "zo"),
    ("January", "januari"),
    ("February", "februari"),
    ("March", "maart"),
    ("April", "april"),
    ("May", "mei"),
    ("June", "juni"),
    ("July", "juli"),
    ("August", "augustus"),
    ("September", "september"),
    ("October", "oktober"),
    ("November", "november"),
    ("December", "december"),
    ("More criteria", "Meer criteria"),
    ("Added", "Toegevoegd"),
    ("Updated", "Bijgewerkt"),
    ("Stock", "Voorraad"),
    ("Any", "Alle"),
    ("In stock", "Op voorraad"),
    ("Out of stock", "Uitverkocht"),
    ("Negative", "Negatief"),
    ("Yes", "Ja"),
    ("No", "Nee"),
    ("Sold at the till", "Aan de kassa"),
    ("On the website", "Op de website"),
    ("Supplier", "Leverancier"),
    ("Archived", "Gearchiveerd"),
    ("Not shown", "Verborgen"),
    ("Only them", "Alleen die"),
    ("Shown too", "Ook getoond"),
    ("By name", "Op naam"),
    ("Newest first", "Nieuwste eerst"),
    ("Last updated first", "Laatst gewijzigd eerst"),
    ("Cheapest first", "Goedkoopste eerst"),
    ("Dearest first", "Duurste eerst"),
    ("Reference", "Referentie"),
    ("Category", "Categorie"),
    ("All categories", "Alle categorieën"),
    ("Price", "Prijs"),
    ("from", "van"),
    ("to", "tot"),
    ("Only products without a barcode", "Alleen producten zonder barcode"),
    ("Type a few words, then Enter.", "Typ een paar woorden, dan Enter."),
    ("Searching…", "Zoeken…"),
    ("No product found.", "Geen product gevonden."),
    ("Products", "Producten"),
    ("add words to narrow the list.", "voeg woorden toe om de lijst te verfijnen."),
    ("click the right one.", "klik op het juiste."),
    ("no barcode", "geen barcode"),
    ("No barcode: a scan cannot find this product.", "Geen barcode: een scan kan dit product niet vinden."),
    ("Generate a barcode", "Een barcode aanmaken"),
    ("New barcode…", "Nieuwe barcode…"),
    ("Replace the barcode, or add another one", "De barcode vervangen, of er nog een toevoegen"),
    ("Barcode", "Barcode"),
    ("New barcode, saved in Odoo:", "Nieuwe barcode, opgeslagen in Odoo:"),
    (
        "The label on show has it: print it and stick it on the product.",
        "Het getoonde etiket draagt hem: druk het af en kleef het op het product.",
    ),
    ("This product has no barcode.", "Dit product heeft geen barcode."),
    ("Barcode now:", "Huidige barcode:"),
    ("Add a second barcode", "Een tweede barcode toevoegen"),
    ("Both barcodes will find the product.", "Beide barcodes vinden het product."),
    ("Replace the barcode", "De barcode vervangen"),
    ("The old barcode will no longer find the product.", "De oude barcode vindt het product niet meer."),
    ("Saving in Odoo…", "Opslaan in Odoo…"),
    ("No barcode prefix in the settings.", "Geen barcodevoorvoegsel in de instellingen."),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    English,
    French,
    Dutch,
}

/// The language from a locale such as "fr-BE" or "nl_NL.UTF-8"; English for anything else.
pub fn lang_of(locale: &str) -> Lang {
    match locale.to_lowercase().get(..2) {
        Some("fr") => Lang::French,
        Some("nl") => Lang::Dutch,
        _ => Lang::English,
    }
}

/// KRAKITEQUE_LANG first (fr, nl, en), then the system's language.
pub fn lang() -> Lang {
    static LANG: OnceLock<Lang> = OnceLock::new();
    // Tests read the English texts whatever the machine's language.
    if cfg!(test) {
        return Lang::English;
    }
    *LANG.get_or_init(|| {
        std::env::var("KRAKITEQUE_LANG").ok().or_else(sys_locale::get_locale).map_or(Lang::English, |l| lang_of(&l))
    })
}

fn table(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::English => &[],
        Lang::French => FRENCH,
        Lang::Dutch => DUTCH,
    }
}

pub fn tr(text: &'static str) -> &'static str {
    table(lang()).iter().find(|(english, _)| *english == text).map_or(text, |(_, translated)| translated)
}

/// For tests of texts given to `tr` from elsewhere than a literal: French
/// has it (and Dutch, another test sees to it).
#[cfg(test)]
pub fn is_translated(text: &str) -> bool {
    FRENCH.iter().any(|(english, _)| *english == text)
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
        for table in [FRENCH, DUTCH] {
            for (i, (english, translated)) in table.iter().enumerate() {
                assert!(!translated.is_empty());
                assert!(table[..i].iter().all(|(other, _)| other != english), "duplicate: {english}");
            }
        }
    }

    #[test]
    fn french_and_dutch_have_the_same_texts() {
        assert_eq!(FRENCH.len(), DUTCH.len());
        for (english, _) in FRENCH {
            assert!(DUTCH.iter().any(|(other, _)| other == english), "no Dutch: {english}");
        }
    }

    #[test]
    fn locales_pick_the_language() {
        assert_eq!(lang_of("fr-BE"), Lang::French);
        assert_eq!(lang_of("nl_BE.UTF-8"), Lang::Dutch);
        assert_eq!(lang_of("en-US"), Lang::English);
        assert_eq!(lang_of("de-DE"), Lang::English);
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
            include_str!("app/search/pickers.rs"),
            include_str!("app/search/suggest.rs"),
        ];
        for source in sources {
            for (_, rest) in source.match_indices("tr(\"").map(|(i, _)| source.split_at(i + 4)) {
                let text = &rest[..rest.find("\")").unwrap()];
                assert!(FRENCH.iter().any(|(english, _)| *english == text), "not translated: {text}");
                assert!(DUTCH.iter().any(|(english, _)| *english == text), "no Dutch: {text}");
            }
        }
    }
}
