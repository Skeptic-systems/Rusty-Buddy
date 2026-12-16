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
        "Not signed in" => "Nicht angemeldet",
        "Offline" => "Offline",
        "Error" => "Fehler",
        // settings window
        "Display" => "Display",
        "Live view" => "Live-Ansicht",
        "Live bridge" => "Live-Bridge",
        "Shows here what the display shows right now. Click the picture to tap the display." => {
            "Zeigt hier, was gerade auf dem Display zu sehen ist. Ein Klick aufs Bild tippt aufs Display."
        }
        "The display is not connected." => "Das Display ist nicht verbunden.",
        "Waiting for the display…" => "Warte aufs Display …",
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
        "Checking" => "Abfrage",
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
        "The display follows the app's language and theme." => "Das Display übernimmt Sprache und Theme der App.",
        "Theme" => "Theme",
        "Claude only" => "nur Claude",
        "Codex only" => "nur Codex",
        "Session" => "Sitzung",
        "Weekly" => "Woche",
        "remaining" => "übrig",
        "Warm and cozy, with the little robot." => "Warm und gemütlich, mit dem kleinen Roboter.",
        "Big numbers in Claude orange and a pixel critter." => "Große Zahlen in Claude-Orange und ein Pixel-Wesen.",
        "Green on black, like a terminal." => "Grün auf Schwarz, wie ein Terminal.",
        "Every limit is a battery." => "Jedes Limit ist eine Batterie.",
        "Neon pink and violet for late nights." => "Neonpink und Violett für lange Nächte.",
        "A lined notebook page and a panda." => "Eine linierte Heftseite und ein Panda.",
        "Colours the display and this window. The display restarts once to switch." => {
            "Färbt das Display und dieses Fenster. Zum Wechseln startet das Display einmal neu."
        }
        "Claude is turned off under AI tools, so this theme has nothing to show." => {
            "Claude ist unter KI-Tools ausgeschaltet, dieses Theme hat also nichts zu zeigen."
        }
        "Codex is turned off under AI tools, so this theme has nothing to show." => {
            "Codex ist unter KI-Tools ausgeschaltet, dieses Theme hat also nichts zu zeigen."
        }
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
        "Street, number, town" => "Straße, Hausnummer, Ort",
        "The address search is not reachable right now." => "Die Adresssuche ist gerade nicht erreichbar.",
        "No address found. Try the street with the town." => "Keine Adresse gefunden. Versuch es mit Straße und Ort.",
        "Type your address; pick it from the list." => "Tipp deine Adresse ein und wähl sie aus der Liste.",
        "No station nearby" => "Keine Tankstelle",
        "Germany only." => "Nur Deutschland.",
        "API key" => "API-Schlüssel",
        "Enter your Tankerkönig API key below." => "Trag unten deinen API-Schlüssel von Tankerkönig ein.",
        "That is not a Tankerkönig key yet (8-4-4-4-12 characters)." => {
            "Das ist noch kein Tankerkönig-Schlüssel (8-4-4-4-12 Zeichen)."
        }
        "Free from Tankerkönig: register once and the key comes by e-mail." => {
            "Kostenlos bei Tankerkönig: einmal registrieren, der Schlüssel kommt per E-Mail."
        }
        "Get a key" => "Schlüssel holen",
        "No API key" => "Kein API-Schlüssel",
        "API key invalid" => "API-Schlüssel ungültig",
        "Prices:" => "Preise:",
        // time tracking
        "Time" => "Zeit",
        "Timer" => "Timer",
        "Stop timer" => "Timer stoppen",
        "since" => "seit",
        "AI access (MCP)" => "KI-Zugriff (MCP)",
        "Add" => "Hinzufügen",
        "Add a time" => "Zeit nachtragen",
        "Add customer" => "Kunde anlegen",
        "Another customer?" => "Noch ein Kunde?",
        "Archive" => "Archivieren",
        "Archived" => "Archiviert",
        "Bill" => "Abrechnen",
        "Bill copied." => "Abrechnung kopiert.",
        "Bill now" => "Jetzt abrechnen",
        "Billed" => "Abgerechnet",
        "Billed and copied to the clipboard:" => "Abgerechnet und in die Zwischenablage kopiert:",
        "Billing" => "Abrechnung",
        "Billing takes a customer's open times off the list; the bill keeps them and can be undone." => {
            "Abrechnen nimmt die offenen Zeiten eines Kunden von der Liste; die Abrechnung behält sie und lässt sich rückgängig machen."
        }
        "Claude Code, Codex and other MCP clients can read and run your time tracking: list customers, start and stop the timer, add times, bill. They also see your usage limits and costs." => {
            "Claude Code, Codex und andere MCP-Clients können deine Zeiterfassung lesen und bedienen: Kunden auflisten, Timer starten und stoppen, Zeiten nachtragen, abrechnen. Sie sehen auch deine Nutzungslimits und Kosten."
        }
        "Connect" => "Verbinden",
        "Copies the bill with all its times, for your invoice." => {
            "Kopiert die Abrechnung mit allen Zeiten, für deine Rechnung."
        }
        "Copy" => "Kopieren",
        "Customers" => "Kunden",
        "Delete" => "Löschen",
        "Delete customer" => "Kunde löschen",
        "Delete with its open times" => "Mit offenen Zeiten löschen",
        "Details" => "Details",
        "Earlier bills" => "Frühere Abrechnungen",
        "Edit customer" => "Kunde bearbeiten",
        "Hides the customer; its bills stay." => "Blendet den Kunden aus; seine Abrechnungen bleiben.",
        "Icon" => "Symbol",
        "Icon on the display" => "Symbol auf dem Display",
        "Last 14 days" => "Letzte 14 Tage",
        "Name" => "Name",
        "New customer" => "Neuer Kunde",
        "No customers yet." => "Noch keine Kunden.",
        "No open times." => "Keine offenen Zeiten.",
        "Note" => "Notiz",
        "Nothing running" => "Nichts läuft",
        "Open" => "Offen",
        "Open times" => "Offene Zeiten",
        "Other clients: start this command (stdio)" => "Andere Clients: diesen Befehl starten (stdio)",
        "Puts the billed times back on the open list." => "Legt die abgerechneten Zeiten zurück auf die offene Liste.",
        "Restore" => "Wiederherstellen",
        "Round each bill up to" => "Jede Abrechnung aufrunden auf",
        "Rusty Buddy is connected. Start a new session to use it." => {
            "Rusty Buddy ist verbunden. Starte eine neue Sitzung, um es zu nutzen."
        }
        "Save" => "Speichern",
        "Start" => "Start",
        "Start a timer below, on the display (apps button, Time) or ask Claude or Codex." => {
            "Starte einen Timer hier unten, am Display (Apps-Knopf, Zeit) oder frag Claude oder Codex."
        }
        "Stop" => "Stopp",
        "The open time starts from zero again; the bill keeps the times." => {
            "Die offene Zeit fängt wieder bei null an; die Abrechnung behält die Zeiten."
        }
        "This week" => "Diese Woche",
        "Total" => "Gesamt",
        "Undo" => "Rückgängig",
        "Write the times like 09:00 and the date like 2026-12-12." => {
            "Schreib die Zeiten wie 09:00 und das Datum wie 2026-12-12."
        }
        "connected" => "verbunden",
        "display" => "Display",
        "exact" => "genau",
        "more" => "weitere",
        "recorded" => "erfasst",
        "rounded up to" => "aufgerundet auf",
        "times" => "Zeiten",
        _ => en,
    }
}
