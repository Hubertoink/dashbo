 # DashbO

DashbO ist ein Touchscreen‑optimiertes Familien‑Dashboard mit Kalender, Aufgabenliste und Wetter. Es ist als Self‑Hosted Web‑App gedacht und läuft standardmäßig als Docker‑Compose Stack aus **Postgres + Node/Express Backend + nginx Frontend**.

## Desktop-App für Windows und Linux

Die Desktop-App speichert Kalender und Profile lokal in SQLite. Den Windows-Installer sowie das Debian-Paket und das AppImage für Linux x86_64 findest du unter [GitHub Releases](https://github.com/Hubertoink/dashbo/releases/latest).

Ab Version 0.2.17 kannst du unter **Einstellungen → App-Updates** nach einer neuen stabilen Version suchen und sie direkt installieren. Dashbo prüft die Signatur und die darin gebundene Versionsnummer des Pakets.

Unter **Einstellungen → Dashboard Widgets → Hintergrund** kannst du **Living Field** aus Toolcraft Studio wählen und über **Änderungen speichern** übernehmen. Ein Klick auf die Vorschau oder eine freie Fläche am Dashboardrand öffnet die Eigenschaften. Dort kannst du sechs Wolkenfarben und die Deckkraft einstellen, das Feld über deine Fotos legen oder eine Grundfarbe wählen. Die Farbwolke reagiert auf die Aufnahme und die Wiedergabe der Sprachsteuerung. Die Bildschirmtastatur zeigt ein lokal gespeichertes Standbild derselben Wolke.

Unter **Einstellungen → Dashboard Widgets → Dashboard → Akzentfarbe** kannst du für dieses Gerät eine der fünf Farben oder einen eigenen Farbton wählen. Die Einstellungsseite zeigt die Farbe als Vorschau. Der schwebende Button **Änderungen speichern** links unten übernimmt die ausstehenden Änderungen aus allen Bereichen.

Die **Bildschirmtastatur** im selben Abschnitt öffnet sich in der Desktop-App beim Antippen eines Textfelds. Dort kannst du sie ein- und ausschalten, das deutsche oder englische Layout und die Tastengröße wählen oder das Öffnen per Mausklick aktivieren. Für Uhrzeiten erscheint ein Ziffernblock. Wortvorschläge und Emojis funktionieren offline. Über die Smiley-Taste kannst du auch einen GIPHY-Link einfügen. Für die integrierte GIF-Suche einen eigenen GIPHY-API-Schlüssel unter **Bildschirmtastatur → GIF-Suche mit GIPHY** hinterlegen. Suchbegriffe werden beim Suchen im GIF-Bereich an GIPHY gesendet.

Für die **Sprachsteuerung** in den Einstellungen einen OpenAI-API-Schlüssel für das lokale Profil hinterlegen. Der Schlüssel liegt unter Windows im Anmeldeinformationsmanager und unter Linux im Secret Service des Desktops. Der Status neben **OpenAI** zeigt das Ergebnis der Verbindungsprüfung an. Einen vorhandenen Schlüssel kannst du dort erneut prüfen. Der Pfeil neben der Tagesüberschrift blendet die Agenda-Aktionen ein und aus. Auch ein Tipp auf eine freie Stelle der Tagesagenda schaltet sie um. Ein Tipp auf das Mikrofon startet auf Geräten mit WebRTC standardmäßig ein Live-Gespräch mit GPT-Live-1.2. Warte auf „GPT-Live hört zu“. Mikrofonton wird fortlaufend an OpenAI gesendet, auch während die KI spricht. Ein erneuter Tipp, Escape, das Verlassen des Dashboards oder 60 Sekunden Gesprächspause beenden die Verbindung. GPT-6.2 Sol verarbeitet delegierte Sprachaufträge. Mit „Trage am 24. Dezember um 16 Uhr Essen und am 25. um 10 Uhr Brunch ein“ kannst du mehrere Termine anlegen. Dashbo prüft alle Angaben vorab und speichert die Termine einzeln. Falls das Speichern abbricht, prüfe die bereits eingetragenen Termine vor einem erneuten Versuch.

Unter **Sprachsteuerung → Live-Gespräch mit GPT-Live-1.2** kannst du zur Einzelaufnahme zurückkehren. Das Aktivierungswort verwendet immer die Einzelaufnahme. Nach 1,5 Sekunden Sprechpause sendet Dashbo den Befehl automatisch. Ein zweiter Tipp sendet sofort. Die Pausenerkennung läuft auf diesem Gerät und lässt sich unter **Sprachsteuerung → Nach Sprechpause automatisch senden** ausschalten. Nach spätestens 45 Sekunden endet die Aufnahme. Während der Aufnahme fährt die Wellenform zur Bildschirmmitte und reagiert auf die Stimme. Das Ergebnis erscheint kurz unten und wird mit einer KI-generierten Stimme von OpenAI vorgelesen.

Unter Linux nimmt Dashbo Sprachbefehle und gesprochene Antworten bevorzugt als WAV auf. Dafür genügt der Mikrofonzugriff der App, auch wenn die WebView keinen Aufnahme-Codec für WebM, MP4 oder Ogg anbietet.

Mit „Leg für mich ein To-do an, dass ich den Müll rausbringen muss“ legst du die Aufgabe „Müll rausbringen“ in deiner Standard-Aufgabenquelle an. „Mach für mich eine Notiz: Müll rausbringen“ speichert den Text im Notizen-Widget. Fehlt der Inhalt, fragt Dashbo nach.

Optional reagiert die Desktop-App im geöffneten Dashboard und in der Standby-Ansicht auf **„Dashbow“**. Öffne **Einstellungen → Sprachsteuerung → Stimme einlernen** und sprich das Wort drei- bis achtmal ein. Schalte danach **Mit „Dashbow“ zuhören** ein und speichere die Änderung. Probiere „Dashbow, spiele ein Ambient-Album“. Die lokale Erkennung nutzt [Rustpotter](https://github.com/GiviMAD/rustpotter) und speichert das Sprachmuster pro Profil auf diesem Gerät. Die Beispielaufnahmen werden nach dem Einlernen verworfen. Ein kurzer Audiopuffer im Arbeitsspeicher erhält den Übergang in den Sprachbefehl. Während der Antwort pausiert die Erkennung. Über **Sprachmuster löschen** kannst du sie abschalten und das Muster entfernen.

„Lege morgen um 15 Uhr einen Zahnarzttermin für Nico an“ ordnet Nico als Kalenderperson zu, sofern der Eintrag im Zielkalender vorhanden ist. Eine passende vorhandene Kategorie kann die KI zuordnen. Einen Ort übernimmt sie, wenn er genannt wurde. Für die Erkennung erhält OpenAI die Aufnahme und die Namen der Personen und Kategorien im Zielkalender. Für die Sprachausgabe erhält OpenAI den Antworttext. Termine landen im selben Kalender wie bei manueller Eingabe. „Trage jeden Dienstag im Dezember Tennis um 18 Uhr ein“ legt eine wöchentliche Serie für den genannten Monat an. „Trage Urlaub vom 14. bis 20. Dezember ein“ legt einen zusammenhängenden ganztägigen Termin einschließlich des 20. an. Wöchentliche und monatliche Serien unterstützen einen Abstand von mehreren Wochen oder Monaten und ein optionales Enddatum. Mit „Lösche meine Lesestunde-Termine“ oder „Verschiebe die Lesestunde vom Dienstag auf Donnerstag um 18 Uhr“ suchst du bestehende Termine. Bei mehreren Treffern wählst du den Termin und bei einer Serie den Umfang. Das Sprachfeld zeigt die Änderung zur Bestätigung an. Du kannst Ja oder Nein antippen oder deine Antwort sprechen. Mit „Habe ich Freitag Termine?“ fragst du den nächsten Freitag ab. „Was ist mein nächster Termin?“ sucht den nächsten Beginn innerhalb der kommenden zwölf Monate. „Spiele ein Drum-and-Bass-Album“ und „Spiele Musik von David Sylvian in der Küche“ greifen auf die lokale Muso-Bibliothek zu. Bei „Spiele ein Ambient-Album aus 2025“ berücksichtigt Muso nur Veröffentlichungen mit diesem Jahr in deiner Bibliothek. Bei „Spiele ein Ambient-Album ab“ filtert Muso zuerst deine Bibliothek nach Ambient und wählt aus allen passenden, abspielbaren Alben zufällig aus. Bei wiederholtem Auftrag kommt jedes einmal dran, bevor die nächste Runde beginnt. „Spiele ein anderes Ambient-Album“ wechselt direkt zu einem anderen passenden Album. Das aktuelle Album wird auch während einer Pause übersprungen. Die Bestätigung nennt Album und Interpret. Auch Musikvorschläge stammen aus dieser Bibliothek. Tippe auf einen vorgeschlagenen Titel oder auf „Antwort sprechen“ und sage zum Beispiel „das zweite“. Mit „Spiele etwas aus NEU“ sucht Muso in den Alben, die es in den letzten 28 Tagen erstmals erfasst hat. „Welche Crates habe ich?“ liest deine Sammlungsnamen vor. „Schlage mir ein Album aus meiner Crate Abendmusik vor“ beschränkt die Auswahl auf diese Crate. Die API-Nutzung wird über das eigene OpenAI-Konto abgerechnet.

Bei einer gesprochenen Rückfrage öffnet Dashbo das Mikrofon nach der Sprachausgabe automatisch für deine Antwort. Auswahl und Bestätigung per Touch bleiben möglich. Mit einer gekoppelten Philips-Hue-Bridge kannst du zum Beispiel sagen „Schalte das Licht in der Küche ein“, „Mach es im Wohnzimmer um 20 Prozent heller“ oder „Stell die Stehlampe auf Blau“.

Unter Windows liegt der gemeinsame Installer für Dashbohub und Muso nach dem Build unter `src-tauri/target/release/bundle/nsis/`. Beim ersten Start „Erstes lokales Familienprofil anlegen“ wählen. Ein Klick in die Tagesagenda unter dem Monatskalender blendet den Zugang zu den Einstellungen ein.

- **Musik** wird von Muso gesteuert. Sprachbefehle starten den Player bei Bedarf im Hintergrund. Das Setup installiert Muso 0.1.64 und übernimmt eine vorhandene gleichwertige oder neuere Installation. Über das Erweiterungssymbol oben rechts im Widget öffnest du die Bibliothek. Dort kannst du deinen Musikordner auswählen. Das Widget zeigt links das aktuelle Cover, rechts Interpret, Album und Titel mit Jahr und Genre, soweit in der Bibliothek vorhanden. In der minimalistischen Wochenansicht öffnet das Lautsprecher-Symbol neben „Nächster Titel“ die Audioausgabe. Dort regelst du die Lautstärke, wählst HEOS-Räume, erstellst oder bearbeitest Gruppen und aktivierst die in der HEOS-App gespeicherten Gruppenpresets, sofern die Lautsprecher sie bereitstellen.
- **Handy-Aufgaben** in Super Productivity auf Smartphone und PC mit demselben Sync-Backend einrichten. Auf dem PC die lokale REST-API aktivieren. Der Dashbo-Hauptadmin wählt unter Aufgaben ein Projekt und das freigegebene lokale Profil. Für die ältere 18.12.0 den ausdrücklich bezeichneten Modus ohne Zugriffsschlüssel verwenden. Mit einem neueren Client den API-Zugriffsschlüssel einsetzen. Ein lokaler Entwurf kann nach dem Wiederverbinden aus den Einstellungen gesendet werden.
- **Kalender** funktionieren sofort lokal. Unter **Einstellungen → Kalender → Outlook → Familien-Webkalender und Outlook über dashbohub.de** das eigene Webkonto verbinden. Dieses Profil erstellt neue Termine dann standardmäßig im gemeinsamen Webkalender. Webtermine lassen sich dort bearbeiten, auch einzelne Serienvorkommen. Bereits im Webkalender verbundene Outlook-Termine erscheinen zur Ansicht. Bestehende lokale Termine bleiben auf dem PC. Für eine direkte Veröffentlichung lokaler Termine bei Outlook oder Google eine Desktop-OAuth-Anwendung und ein Sofort-Sync-Ziel einrichten. Der lokale ICS-Abofeed läuft auf Port 3877 (`DASHBO_ICS_PORT`). Für ein öffentliches Abo einen HTTPS-Reverse-Proxy und `DASHBO_ICS_PUBLIC_URL` einrichten.
- **Speicherort** ist unter Windows `%APPDATA%\de.dashbohub.desktop` und unter Linux `$XDG_DATA_HOME/de.dashbohub.desktop` (standardmäßig `~/.local/share/de.dashbohub.desktop`). Für getrennte Testdaten vor dem Start `DASHBO_DATA_DIR` auf ein eigenes Verzeichnis setzen. OpenAI-Schlüssel und Zugangsdaten der nativen Integrationen liegen im Anmeldespeicher des Betriebssystems. Den für direkte Browseranfragen vorgesehenen GIPHY-Schlüssel speichert Dashbo in den lokalen Geräteeinstellungen. Sicherung, Wiederherstellung und Übernahme bestehender Webdaten sind im [Migrationsleitfaden](docs/desktop-migration.md) beschrieben.

### Entwickeln und paketieren

Für den Windows-Build brauchst du Node.js 20.19+ oder 22.12+, Rust mit Cargo, Visual Studio C++ Build Tools, Windows SDK und WebView2. In PowerShell im Repository ausführen.

```powershell
npm ci
npm --prefix frontend ci
npm run desktop:dev
```

`npm run desktop:build` bündelt den gebauten Muso-Installer aus dem benachbarten Muso-Repository. Alternativ kann `MUSO_INSTALLER` auf das Muso-x64-Setup der passenden Version zeigen. `cargo test --manifest-path src-tauri/Cargo.toml` prüft die Rust-Dienste. Desktop und Web haben getrennte Datenbanken. Vor der produktiven Übernahme den führenden Datenbestand und die Veröffentlichung von ICS-Abos festlegen.

Für GitHub Releases alle fertigen Pakete derselben Version in ein Verzeichnis legen und dort mit `npm run desktop:prepare-update -- <Paketverzeichnis>` die Updateinformationen erzeugen. Das Skript signiert Windows-Setup, Debian-Paket und AppImage, soweit sie vorliegen. Die Pakete zusammen mit der erzeugten `latest.json` unter dem passenden Tag `v<Version>` veröffentlichen. Kommt eine Plattform später hinzu, die Datei mit allen Paketen erneut erzeugen. Der private Signaturschlüssel liegt auf dem Build-PC unter `~/.tauri/dashbohub-updater.key`. Für andere Build-Rechner lässt sich sein Pfad über `TAURI_SIGNING_PRIVATE_KEY_PATH` setzen. Eine geschützte Sicherung dieses Schlüssels wird auch für spätere kompatible Releases benötigt.

## Funktionsumfang

- Dashboard‑Ansicht für große Displays (Kalender/Termine, Aufgaben, Wetter)
- Benutzerverwaltung (Login, mehrere Accounts)
- User‑gebundene Daten:
   - Personen
   - Tags (inkl. frei wählbarer Hex‑Farbe)
   - Einstellungen (z.B. Wetter‑Ort, Anzeige‑Optionen)
   - Hintergrundbilder/Uploads (pro User getrennt)
- Termine
   - Einmalige Termine (mit/ohne Endzeit)
   - Wiederholungen (je nach UI/Backend‑Unterstützung in der aktuellen Version)
- Outlook‑Kalender (optional)
   - OAuth‑Login pro User
   - Read‑only Anzeige zusätzlicher Termine
- Wetter (optional)
   - Mit `OWM_API_KEY`: OpenWeatherMap
   - Ohne API Key: Fallback auf Open‑Meteo
- Konfigurierbares Daten‑Refresh‑Intervall per ENV (`DASHBO_DATA_REFRESH_MS`)

## Architektur (Kurz)

- `frontend/`: SvelteKit (adapter-static) → statisches Build, ausgeliefert via nginx
   - nginx proxy’t `/api/*` an das Backend (siehe `frontend/nginx.conf`)
- `backend/`: Node.js/Express API + Auth (JWT) + Postgres
   - DB-Migrationen laufen idempotent beim Start
   - Uploads werden im Volume unter `/data/uploads` gespeichert
- `db`: Postgres 16

## Quick Start (Docker Compose)

**Voraussetzungen:** Docker Desktop (oder Docker Engine) + Docker Compose.

1) Konfig anlegen

- `.env.example` nach `.env` kopieren und Werte anpassen (mindestens `JWT_SECRET` und `POSTGRES_PASSWORD`).

2) Stack starten

- `docker compose up --build`

3) Öffnen

- Frontend: http://localhost:8080
- Backend Health: http://localhost:3000/health (oder via Proxy: http://localhost:8080/api/health)
- Settings UI: http://localhost:8080/settings

## Erster Admin (Bootstrap)

Beim allerersten Start (solange noch **keine** User existieren) kann ein Admin automatisch angelegt werden:

- In `.env` setzen: `BOOTSTRAP_ADMIN_EMAIL`, `BOOTSTRAP_ADMIN_PASSWORD` (optional `BOOTSTRAP_ADMIN_NAME`)
- Dann Backend neu starten (oder nur Backend rebuilden): `docker compose up -d --build backend`

Der Bootstrap-Admin (`BOOTSTRAP_ADMIN_EMAIL`) ist gleichzeitig der **Mainadmin/Superadmin**:

- nur dieser darf weitere **Admins** einladen
- jede Admin-Einladung erzeugt einen **eigenen Familienkalender**
- eingeladene normale User bleiben im Kalender des einladenden Admins

## Konfiguration (ENV)

Alle Compose‑relevanten Variablen sind in `.env.example` dokumentiert.

Eine vollständige Übersicht inkl. Erklärung, Defaults und Beispielen findest du in `docs/docker-variablen.md`.

### Wichtig (Production)

- `JWT_SECRET`: unbedingt ändern
- `POSTGRES_PASSWORD`: unbedingt ändern
- `CORS_ORIGIN`: muss zur finalen Frontend‑Domain passen (z.B. `https://dashbo.example.com`)

### Wetter

- Standard: Open‑Meteo (kein Key nötig)
- Optional OpenWeatherMap:
   - `OWM_API_KEY` setzen → OpenWeatherMap wird genutzt
   - `OWM_LANG` / `OWM_UNITS` steuern Sprache/Einheiten

**Hinweis:** Der Wetter‑Ort wird pro User in den Settings gespeichert (z.B. `weather.location`).

### Outlook / Google Kalender (optional)

In `/settings` kann jeder User Outlook und optional Google Calendar verbinden. Der Webcal/ICS-Feed ist fuer abonnierende Kalender-Apps gedacht; der Sofort-Sync schreibt Termine direkt in einen eigenen `Dashbo`-Kalender beim jeweiligen Provider.

Outlook:

- Redirect URI (Docker/nginx): `http://localhost:8080/api/outlook/callback`
- API Permissions (delegated): `Calendars.ReadWrite`, `offline_access`, `User.Read`
- ENV:
   - `OUTLOOK_CLIENT_ID`
   - `OUTLOOK_CLIENT_SECRET`
   - `OUTLOOK_REDIRECT_URI`
   - optional `OUTLOOK_SCOPES`

Google Calendar:

- Redirect URI (Docker/nginx): `http://localhost:8080/api/google/callback`
- OAuth Scope: `https://www.googleapis.com/auth/calendar`
- ENV:
   - `GOOGLE_CLIENT_ID`
   - `GOOGLE_CLIENT_SECRET`
   - `GOOGLE_REDIRECT_URI`
   - optional `GOOGLE_SCOPES`

Wichtig:

- Bestehende Outlook-Verbindungen aus aelteren Versionen muessen einmal getrennt und neu verbunden werden, damit `Calendars.ReadWrite` wirklich im Token enthalten ist.
- Fuer Outlook/Google Web sollte beim ICS-Abo die `https://...ics`-URL verwendet werden. `webcal://` ist eher fuer Apple Calendar und lokale Kalender-Apps gedacht.

### Spotify (optional, Now Playing)

Wenn du möchtest, dass das Musik‑Widget auch Spotify‑Wiedergabe (z.B. am PC) anzeigen kann, kann das Backend optional den aktuellen Spotify‑Player‑Status abfragen.

- Spotify Developer App anlegen und einen `refresh_token` erzeugen (Authorization Code Flow).
- Empfohlene Scopes: `user-read-currently-playing`, `user-read-playback-state`
- ENV:
   - `SPOTIFY_CLIENT_ID`
   - `SPOTIFY_CLIENT_SECRET`
   - `SPOTIFY_REFRESH_TOKEN`

Endpoint (auth‑geschützt): `GET /api/spotify/now-playing`

### Refresh‑Intervall

- `DASHBO_DATA_REFRESH_MS` (Default `60000`) steuert, wie oft das Dashboard Daten nachlädt.

## Persistenz (Volumes)

Compose legt Volumes an:

- `db_data`: Postgres Daten
- `backend_data`: Uploads/Medien unter `/data/uploads`

## Backup & Restore

Siehe `docs/backup-restore.md`.

Hinweis: `docker-compose.yml` enthält optional einen automatischen DB-Backup-Service (`db_backup`).
Aktivieren: `docker compose --profile backup up -d`

## Development (ohne Docker)

**Voraussetzungen:** Node.js 20+, lokale Postgres‑Instanz.

### Backend

- `cd backend`
- `backend/.env.example` nach `backend/.env` kopieren
- `npm install`
- `npm run dev`

### Frontend

- `cd frontend`
- `npm install`
- `npm run dev`

## API (Kurzüberblick)

Siehe auch `backend/src/routes/README.md`. Typische Endpoints:

- `GET /health`
- `GET /events?from=ISO&to=ISO`
- `POST /events`, `PUT /events/:id`, `DELETE /events/:id`
- `GET /weather`
- `GET /holidays?from=ISO&to=ISO`

## Deployment

Für Mittwald (Container Hosting) gibt es eine Schritt‑für‑Schritt Anleitung: `DEPLOY_MITTWALD.md`.
