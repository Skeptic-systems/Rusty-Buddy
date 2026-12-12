//! English source strings with German translations. Unknown keys fall back to English.

use crate::config::Language;

pub fn tr(lang: Language, en: &'static str) -> &'static str {
    if lang != Language::De {
        return en;
    }
    match en {
        // tray
        "Settings…" => "Einstellungen…",
        "Refresh now" => "Jetzt aktualisieren",
        "Display on" => "Display an",
        "Check for updates" => "Nach Updates suchen",
        "Quit" => "Beenden",
        "Display: connected" => "Display: verbunden",
        "Display: not found" => "Display: nicht gefunden",
        "Display: needs firmware" => "Display: Firmware fehlt",
        "no AI tools found" => "keine KI-Tools gefunden",
        "Update available" => "Update verfügbar",
        // notifications
        "Open the tray menu or the settings to install it." => {
            "Öffne das Tray-Menü oder die Einstellungen, um es zu installieren."
        }
        "New display found" => "Neues Display gefunden",
        "Open the settings to install the Rusty Buddy firmware." => {
            "Öffne die Einstellungen, um die Rusty-Buddy-Firmware aufzuspielen."
        }
        // device-facing short errors
        "Login expired" => "Login abgelaufen",
        "Offline" => "Offline",
        "Error" => "Fehler",
        // settings window
        "Display" => "Display",
        "General" => "Allgemein",
        "Firmware" => "Firmware",
        "Update firmware" => "Firmware aktualisieren",
        "Brightness" => "Helligkeit",
        "Orientation" => "Ausrichtung",
        "Landscape" => "Quer",
        "Portrait" => "Hochkant",
        "The display stays on while the PC is running and turns off when it shuts down or sleeps." => {
            "Das Display bleibt an, solange der PC läuft, und geht aus, wenn er herunterfährt oder schläft."
        }
        "Also turn off when the PC turns its monitors off" => "Auch ausschalten, wenn der PC die Monitore ausschaltet",
        "Quiet hours (display off)" => "Ruhezeit (Display aus)",
        "from" => "von",
        "to" => "bis",
        "Display is on" => "Display ist an",
        "Display is off" => "Display ist aus",
        "Turn on" => "Einschalten",
        "Turn off" => "Ausschalten",
        "Language" => "Sprache",
        "Automatic" => "Automatisch",
        "Check usage every" => "Nutzung abfragen alle",
        "minutes" => "Minuten",
        "Look for app updates automatically" => "Automatisch nach App-Updates suchen",
        "Update display firmware automatically" => "Display-Firmware automatisch aktualisieren",
        "Open log folder" => "Log-Ordner öffnen",
        "Version" => "Version",
        "You are up to date." => "Du bist auf dem neuesten Stand.",
        "Installing update…" => "Update wird installiert…",
        "The tray app is not running." => "Die Tray-App läuft nicht.",
        "Start it" => "Starten",
        "Checking…" => "Prüfe…",
        "quiet hours" => "Ruhezeit",
        "PC asleep" => "PC schläft",
        "monitors off" => "Monitore aus",
        "turned off by you" => "von dir ausgeschaltet",
        "busy right now, trying again soon" => "gerade ausgelastet, versuche es gleich nochmal",
        "Busy, retrying" => "Ausgelastet, versuche erneut",
        // setup, costs
        "30 days" => "30 Tage",
        "All set! Your buddy is up and running." => "Fertig! Dein Buddy läuft.",
        "Allow access" => "Zugriff erlauben",
        "Almost there…" => "Gleich geschafft…",
        "Costs" => "Kosten",
        "Display connected" => "Display verbunden",
        "Find your AI tools" => "KI-Tools finden",
        "Found your display!" => "Display gefunden!",
        "Getting ready" => "Einen Moment",
        "Install Rusty Buddy on it" => "Rusty Buddy aufspielen",
        "Install update" => "Update installieren",
        "Installed! Your display is starting" => "Installiert! Dein Display startet",
        "Installing Rusty Buddy on your display" => "Rusty Buddy wird auf dein Display gespielt",
        "It needs the Rusty Buddy software once. One click and it's done." => "Es braucht einmalig die Rusty-Buddy-Software. Ein Klick und fertig.",
        "Keep the cable plugged in. This takes about a minute." => "Lass das Kabel stecken. Das dauert etwa eine Minute.",
        "Linux needs your permission once before apps may talk to the display." => "Linux braucht einmalig deine Erlaubnis, damit Apps mit dem Display sprechen dürfen.",
        "Looking for your display" => "Suche dein Display",
        "Not installed" => "Nicht installiert",
        "Nothing happens? Try another cable, some cables only charge." => "Passiert nichts? Probier ein anderes Kabel, manche laden nur.",
        "One more step" => "Noch ein Schritt",
        "Plug in the display" => "Display anstecken",
        "Plug it into a USB port of this PC." => "Steck es an einen USB-Port dieses PCs.",
        "Saying hello" => "Sage Hallo",
        "Saying hello to the board…" => "Verbinde mit dem Board…",
        "Set up display" => "Display einrichten",
        "Starting…" => "Starte…",
        "That did not work" => "Das hat nicht geklappt",
        "This replaces the demo software the board came with." => "Das ersetzt die Demo-Software, die auf dem Board war.",
        "Three quick steps, most of them happen by themselves." => "Drei kurze Schritte, die meisten passieren von selbst.",
        "Today" => "Heute",
        "Try again" => "Nochmal versuchen",
        "Unplug the display, plug it back in and try again." => "Zieh das Display ab, steck es wieder an und versuch es nochmal.",
        "Welcome! Let's set up your buddy." => "Willkommen! Lass uns deinen Buddy einrichten.",
        "What's new" => "Was ist neu",
        "Writing the firmware…" => "Firmware wird geschrieben…",
        "You will be asked for your password." => "Du wirst nach deinem Passwort gefragt.",
        "AI tools" => "KI-Tools",
        "Advanced" => "Erweitert",
        "Appearance" => "Darstellung",
        "Checking" => "Abfrage",
        "Dark" => "Dunkel",
        "Display firmware" => "Display-Firmware",
        "Found" => "gefunden",
        "Light" => "Hell",
        "Look" => "Aussehen",
        "Not shown on the display" => "Wird auf dem Display nicht angezeigt",
        "Picture" => "Bild",
        "Power" => "Strom",
        "Quit Rusty Buddy" => "Rusty Buddy beenden",
        "Rusty Buddy uses the logins these tools already have. Turned-off tools are not asked and not shown." => {
            "Rusty Buddy nutzt die Logins, die diese Tools schon haben. Ausgeschaltete Tools werden weder abgefragt noch angezeigt."
        }
        "Send fresh data to the display" => "Frische Daten ans Display schicken",
        "Serial port" => "Serieller Port",
        "Setup" => "Einrichtung",
        "Shows a red dot where the display senses your finger and logs every tap." => {
            "Zeigt einen roten Punkt, wo das Display deinen Finger erkennt, und schreibt jeden Tipp ins Log."
        }
        "Signed in" => "angemeldet",
        "Status" => "Status",
        "System" => "System",
        "The display follows the app's language." => "Das Display übernimmt die Sprache der App.",
        "Touch debug" => "Touch-Debug",
        "Updates" => "Updates",
        "flipped" => "gedreht",
        "Gauges" => "Anzeigen",
        "Gauges show" => "Anzeigen zeigen",
        "What's left" => "Was übrig ist",
        "What's used" => "Was verbraucht ist",
        "Full when a limit is fresh, empty when nothing is left." => "Voll, wenn ein Limit frisch ist, leer, wenn nichts mehr übrig ist.",
        "Empty when a limit is fresh, full when it is used up." => "Leer, wenn ein Limit frisch ist, voll, wenn es aufgebraucht ist.",
        "left" => "übrig",
        "Autostart" => "Autostart",
        "Start Rusty Buddy automatically" => "Rusty Buddy automatisch starten",
        "Starts with your computer, so the display shows your limits right away." => {
            "Startet mit deinem Computer, damit das Display deine Limits gleich anzeigt."
        }
        // fuel prices
        "Fuel" => "Tanken",
        "Fuel prices" => "Spritpreise",
        "Pick your place below." => "Wähle unten deinen Standort.",
        "Add your free price key below." => "Trag unten deinen kostenlosen Preis-Schlüssel ein.",
        "The price key was not accepted." => "Der Preis-Schlüssel wurde nicht angenommen.",
        "No prices right now" => "Gerade keine Preise",
        "Reading prices…" => "Lese Preise…",
        "No station within this radius." => "Keine Tankstelle in diesem Umkreis.",
        "stations within" => "Tankstellen im Umkreis von",
        "updated" => "Stand",
        "On the display: swipe up from the bottom edge and tap Fuel. Prices update every five minutes." => {
            "Auf dem Display: vom unteren Rand nach oben wischen und Tanken antippen. Die Preise kommen alle fünf Minuten neu."
        }
        "Location" => "Standort",
        "Change" => "Ändern",
        "Cancel" => "Abbrechen",
        "Radius" => "Umkreis",
        "Petrol" => "Benzin",
        "The display shows diesel and this petrol for the stations around you." => {
            "Das Display zeigt Diesel und diese Benzinsorte für die Tankstellen um dich herum."
        }
        "Price key" => "Preis-Schlüssel",
        "Hide" => "Verbergen",
        "Show" => "Zeigen",
        "Get a free key" => "Kostenlosen Schlüssel holen",
        "It arrives by email within minutes." => "Er kommt in wenigen Minuten per Mail.",
        "Prices come from the German Markttransparenzstelle für Kraftstoffe through Tankerkönig (CC BY 4.0). Germany only." => {
            "Die Preise kommen von der Markttransparenzstelle für Kraftstoffe über Tankerkönig (CC BY 4.0). Nur Deutschland."
        }
        "Street, number, town" => "Straße, Hausnummer, Ort",
        "The address search is not reachable right now." => "Die Adresssuche ist gerade nicht erreichbar.",
        "No address found. Try the street with the town." => "Keine Adresse gefunden. Versuch es mit Straße und Ort.",
        "Type your address; pick it from the list." => "Tipp deine Adresse ein und wähl sie aus der Liste.",
        "API key missing" => "Schlüssel fehlt",
        "API key refused" => "Schlüssel ungültig",
        "No station nearby" => "Keine Tankstelle",
        "Demo prices" => "Demo-Preise",
        "Test key: the prices are only examples. Get your own key below." => {
            "Test-Schlüssel: Die Preise sind nur Beispiele. Hol dir unten einen eigenen Schlüssel."
        }
        _ => en,
    }
}
