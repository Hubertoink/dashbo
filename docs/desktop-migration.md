# Dashbo-Daten auf den Desktop übernehmen

Das Werkzeug `scripts/desktop_data.py` benötigt Python 3.12 oder neuer. Für den Import braucht es außerdem die gebaute Dashbohub-EXE. Jeder Durchlauf schreibt in ein neues Zielverzeichnis. Die Beispiele verwenden PowerShell im Dashbo-Repository.

## Export aus PostgreSQL

Für den Probelauf eine Wiederherstellung von PostgreSQL und dem zugehörigen Upload-Volume verwenden. Vor einem finalen Export die Web-Schreiber anhalten, damit Datenbank und Bilder denselben Stand haben. Der PostgreSQL-Prozess bleibt zum Lesen erreichbar. Der Export verwendet eine einzige schreibgeschützte Transaktion mit festem Datenstand.

```powershell
python scripts/desktop_data.py export --compose-service db --db-user dashbo --database dashbo --uploads D:/Dashbo-Backup/uploads --to D:/Umzug/web-export
```

`--uploads` bezeichnet das Verzeichnis mit den Unterordnern `u1`, `u2` usw. aus dem bisherigen Backend-Volume. Bei einer regulären PostgreSQL-Installation `--compose-service db` weglassen. Dann verwendet das Werkzeug das lokale `psql` mit dessen üblichen Verbindungsvariablen und Passwortdatei. Beim Compose-Beispiel den Projektkontext auf die vorgesehene Wiederherstellung setzen.

Der Ordner enthält zeilenweise JSON-Datensätze, Bilder und ein SHA-256-Manifest. Die Daten umfassen persönliche Termine, Medien, Passwort-Hashes und gegebenenfalls Zugriffstokens für ICS-Feeds. Den Ordner entsprechend schützen. Kalender-OAuth-Tokens und Hue-Schlüssel liegen außerhalb des Exports.

## Import in ein neues Profilverzeichnis

```powershell
python scripts/desktop_data.py import --source D:/Umzug/web-export --to D:/Umzug/probelauf --app .\src-tauri\target\release\dashbohub.exe --super-admin admin@example.org
```

Die Hauptadmin-Rolle kommt im Webbetrieb aus Umgebungsvariablen. Hier die dort konfigurierten Adressen bestehender Admins mit aktivem Passwort einzeln als `--super-admin` angeben. Für einen Betrieb ohne Hauptadmin explizit `--no-super-admin` wählen. Kalender- und Profil-IDs sowie bcrypt-Passwort-Hashes bleiben erhalten. Ausstehende Web-Einladungen, Bestätigungslinks, Resetlinks und Sessions sind an den alten Webbetrieb gebunden. Gerätebezogene UI-Einstellungen aus dem Browser lassen sich erneut in der Desktop-App setzen.

Der Import initialisiert das aktuelle SQLite-Schema mit `--init-data-dir`, prüft Fremdschlüssel, die Familienzugehörigkeit von Terminverweisen, Datenbankintegrität und Dateien und veröffentlicht erst dann den fertigen Ordner. Er meldet Zeilen pro Quelltabelle und Benutzer-, Termin- und Aufgabenanzahl je Familie. Ein wiederholter Import derselben Quelle mit denselben Hauptadmins wird als erledigt erkannt. Ein veränderter Export braucht ein anderes leeres Ziel. Bei Verweisen auf fehlende Bilder oder auf ein fehlendes Providerkonto nennt die Fehlermeldung den erforderlichen Abgleich im Quellexport.

Outlook und Google können in PostgreSQL dieselbe numerische Verbindungs-ID haben. Deshalb ordnet der Import nach Anbieter, Profil und alter ID zu und behält die externe Kalender-ID, Ereignis-ID sowie den bisherigen Sync-Schlüssel. Die Schreibziele starten deaktiviert. Vor dem Aktivieren die jeweilige Desktop-OAuth-Anmeldung mit demselben Providerkonto abschließen, den bislang schreibenden Synchronisierer anhalten und einen Testtermin abgleichen. Bereits abonnierte öffentliche ICS-Adressen brauchen weiterhin einen passenden Veröffentlichungsweg.

Für die Übernahme auf dem Gerät Dashbo schließen und den vollständigen geprüften Profilordner als `%APPDATA%\de.dashbohub.desktop` bereitstellen. Einen bereits verwendeten Desktop-Datenordner zuvor sichern. Dann mit einem bestehenden Profil anmelden und Termine, Serienausnahmen, Aufgaben, Bilder und Familienzugriffe anhand der Ausgabe prüfen.

## Desktop sichern und wiederherstellen

Während der Dateikopie Dashbo schließen. SQLite wird über seine Backup-API einschließlich bestätigter WAL-Änderungen gesichert. Die Sicherung enthält die Datenbank und den Upload-Ordner. Anmeldedaten im Betriebssystem-Tresor sind gerätegebunden. Auf einem neuen Gerät die Konten erneut verbinden.

```powershell
python scripts/desktop_data.py backup --source "$env:APPDATA\de.dashbohub.desktop" --to D:/Umzug/desktop-sicherung
python scripts/desktop_data.py restore --source D:/Umzug/desktop-sicherung --to D:/Umzug/wiederhergestellt
```

Die Wiederherstellung prüft das Manifest und die SQLite-Datenbank. Sie schließt alte Dashbo-Sitzungen und deaktiviert die Kalender-Schreibziele, damit eine Testkopie keine Providerdaten verändert. Nach einer produktiven Wiederherstellung die Schreibziele gezielt wieder aktivieren. Für den Rückweg auf die Web-App den letzten Export und beide ursprünglichen Volumes aufbewahren. Nach dem Wechsel entstandene Desktop-Änderungen vor einer Rückkehr separat abgleichen.

## Migrationstest mit Beispieldaten

Der Test erzeugt zwei Familien in temporären Ordnern. Er prüft die Datenübernahme einschließlich Medien, Kalenderkonten und Wiederherstellung sowie den Abbruch bei beschädigten Dateien und familienfremden Terminverweisen.

```powershell
$env:DASHBO_TEST_APP = (Resolve-Path .\src-tauri\target\release\dashbohub.exe).Path
python -B scripts/desktop_data_test.py -v
```
