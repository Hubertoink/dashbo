"""Export Dashbo web data, import a new desktop profile, or back up and restore it."""
import argparse
from collections import Counter
from contextlib import closing, contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import uuid


DATABASE = "dashbo.sqlite3"
USER_PREFS = set("""background background.rotate background.rotateImages weather.location holidays.enabled
    todo.enabled todo.listNames todo.defaultConnectionId hue.enabled news.enabled news.feeds news.linkTarget
    scribble.enabled scribble.standbySeconds scribble.standbyPaperLook clock.style planner.recurringSuggestions.dismissed""".split())
FAMILY_PREFS = {"planner.recurringSuggestions" + suffix for suffix in ("", ".weekly", ".biweekly", ".monthly", ".birthdays")}
TABLES = {
    "calendars": "id name",
    "users": "id email name password_hash calendar_id role is_admin",
    "tags": "id calendar_id name color sort_order created_at updated_at",
    "persons": "id calendar_id name color sort_order created_at updated_at",
    "events": "id calendar_id user_id title description location start_at end_at all_day tag_id person_id recurrence_freq recurrence_interval recurrence_until recurrence_time_zone created_at updated_at",
    "event_persons": "event_id person_id",
    "event_recurrence_exceptions": "id calendar_id event_id occurrence_start_at replacement_event_id created_at updated_at",
    "dashbo_todos": "id user_id list_name title description start_at due_at completed completed_at created_at updated_at",
    "scribbles": "id calendar_id user_id image_data author_name created_at expires_at pinned",
    "settings": "key value",
    "user_settings": "user_id key value",
    "calendar_settings": "calendar_id key value",
    "outlook_connections": "id user_id outlook_user_id email display_name color",
    "google_connections": "id user_id google_user_id email display_name",
    "calendar_sync_feeds": "calendar_id token created_at updated_at disabled_at",
    "calendar_sync_targets": "id calendar_id provider provider_user_id provider_connection_id external_calendar_id external_calendar_name enabled last_synced_at created_at updated_at",
    "calendar_sync_event_mappings": "id target_id sync_key external_event_id payload_hash last_synced_at created_at updated_at",
}


def export_sql():
    sql = ["BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY", "SET LOCAL TIME ZONE 'UTC'"]
    for table, names in TABLES.items():
        columns = names.split()
        prefs = {"settings": USER_PREFS | FAMILY_PREFS, "user_settings": USER_PREFS, "calendar_settings": FAMILY_PREFS}.get(table)
        where = " WHERE key IN (" + ",".join(repr(s) for s in sorted(prefs)) + ")" if prefs else ""
        ordered = [col for col in columns if col in ("id", "user_id", "calendar_id", "event_id", "person_id", "key")]
        # Older PostgreSQL installations have no zone column. Reading the optional
        # field from the row as JSON yields SQL NULL there without a schema migration.
        projection = ["to_jsonb(src)->>'recurrence_time_zone' AS recurrence_time_zone"
                      if col == "recurrence_time_zone" else col for col in columns]
        select = f"SELECT {','.join(projection)} FROM public.{table} AS src{where} ORDER BY {','.join(ordered)}"
        sql.append(f"SELECT json_build_array('{table}',row_to_json(r))::text FROM ({select}) r")
    return ";\n".join([*sql, "COMMIT", ""])


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def files(root):
    """Only copy regular files. Reject junctions and links at any depth."""
    for entry in sorted(root.iterdir()):
        if entry.is_symlink() or entry.is_junction():
            raise ValueError(f"Verknüpfung im Datenordner: {entry}")
        if entry.is_dir():
            yield from files(entry)
        elif entry.is_file():
            yield entry
        else:
            raise ValueError(f"Unbekannter Dateityp: {entry}")


def separate(source, destination):
    source, destination = source.resolve(), destination.resolve()
    if source.is_relative_to(destination) or destination.is_relative_to(source):
        raise ValueError("Quelle und Ziel müssen getrennte Verzeichnisse sein.")


@contextmanager
def new_directory(destination):
    if destination.exists() or destination.is_symlink():
        raise ValueError(f"Ziel existiert bereits: {destination}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent, prefix=".dashbo-") as work:
        stage = Path(work) / "data"
        stage.mkdir(mode=0o700)
        yield stage
        if destination.exists():
            raise ValueError(f"Ziel wurde inzwischen angelegt: {destination}")
        stage.rename(destination)


def copy_tree(source, destination):
    if source.is_symlink() or source.is_junction():
        raise ValueError(f"Verknüpfung als Medienquelle: {source}")
    for item in files(source):
        target = destination / item.relative_to(source)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(item, target)


def manifest(directory, kind):
    sums = {p.relative_to(directory).as_posix(): digest(p) for p in files(directory) if p != directory / "manifest.json"}
    return {"format": 1, "type": kind, "sha256": sums}


def seal(directory, kind):
    result = manifest(directory, kind)
    (directory / "manifest.json").write_text(json.dumps(result, indent=2, sort_keys=True), encoding="utf-8")


def verify(directory, kind):
    file = directory / "manifest.json"
    if directory.is_symlink() or directory.is_junction() or file.is_symlink() or file.is_junction():
        raise ValueError("Paket und Manifest müssen reguläre lokale Pfade sein.")
    saved = json.loads(file.read_text(encoding="utf-8"))
    if saved != manifest(directory, kind):
        raise ValueError("Manifest, Format oder Dateiprüfsummen stimmen nicht überein.")
    return hashlib.sha256(json.dumps(saved, sort_keys=True).encode()).hexdigest()


def export_web(args):
    separate(args.uploads, args.to)
    psql = ["psql", "-X", "-qAt", "-w", "-v", "ON_ERROR_STOP=1"]
    if args.db_user:
        psql.extend(["-U", args.db_user])
    if args.database:
        psql.extend(["-d", args.database])
    if args.compose_service:
        psql = ["docker", "compose", "exec", "-T", "-e", "PGCLIENTENCODING=UTF8", args.compose_service, *psql]
    with new_directory(args.to) as stage:
        with (stage / "rows.jsonl").open("xb") as out:
            subprocess.run(psql, input=export_sql().encode(), stdout=out, check=True,
                           env={**os.environ, "PGCLIENTENCODING": "UTF8"})
        copy_tree(args.uploads, stage / "uploads")
        seal(stage, "web-export")


def insert(db, table, row):
    names = list(row)
    sql = f"INSERT INTO {table} ({','.join(names)}) VALUES ({','.join('?' for _ in names)})"
    return db.execute(sql, list(row.values())).lastrowid


def import_rows(db, source, admins):
    counts, matched, accounts = Counter(), set(), {}
    globals_ = {}
    known_users = set()
    for line in source:
        table, row = json.loads(line)
        if table == "events" and isinstance(row, dict):
            # Version 1 archives written before wall-clock recurrence used UTC.
            row.setdefault("recurrence_time_zone", None)
        if table not in TABLES or not isinstance(row, dict) or set(row) != set(TABLES[table].split()):
            raise ValueError(f"Unbekanntes Tabellenformat: {table}")
        counts[table] += 1
        if table == "users":
            email = row["email"].casefold()
            if email in admins:
                if not row["is_admin"] or not row["password_hash"]:
                    raise ValueError("Ausgewählter Hauptadmin benötigt einen aktiven Admin-Account.")
                matched.add(email)
            row["super_admin"] = int(email in admins)
            row["role"] = row["role"] or ("admin" if row["is_admin"] else "member")
            known_users.add(row["id"])
        elif table == "events" and row["user_id"] not in known_users:
            # The web DB permits deletion of an author while retaining a family event.
            row["user_id"] = None
        elif table == "scribbles" and row["user_id"] not in known_users:
            author = row["user_id"]
            if not isinstance(author, int) or not row["calendar_id"]:
                raise ValueError(f"Notiz {row['id']} hat keine zuordenbare Familie.")
            existing = db.execute("SELECT calendar_id FROM users WHERE id=?", (author,)).fetchone()
            if existing and existing[0] != row["calendar_id"]:
                raise ValueError(f"Ehemaliger Autor {author} ist mehreren Familien zugeordnet.")
            if not existing:
                insert(db, "users", {"id": author, "calendar_id": row["calendar_id"], "email": f"deleted-{author}@invalid.invalid",
                                      "name": row["author_name"] or "Ehemaliges Mitglied", "role": "member", "is_admin": 0})
        elif table == "dashbo_todos" and row["user_id"] not in known_users:
            raise ValueError(f"Aufgabe {row['id']} hat keinen vorhandenen Besitzer.")
        elif table in ("outlook_connections", "google_connections"):
            provider = table.split("_")[0]
            key = (provider, row["user_id"], row["id"])
            accounts[key] = insert(db, "desktop_calendar_accounts", {
                "provider": provider, "user_id": row["user_id"], "account_id": row[provider + "_user_id"],
                "email": row["email"], "display_name": row["display_name"], "color": row.get("color", "cyan"),
                "secret_key": str(uuid.uuid4()),
            })
            continue
        elif table == "calendar_sync_targets":
            key = (row["provider"], row["provider_user_id"], row["provider_connection_id"])
            if key not in accounts:
                raise ValueError(f"Kalenderziel {row['id']} hat kein zuordenbares {row['provider']}-Konto.")
            row.update(enabled=0, provider_connection_id=accounts[key])
        elif table == "settings":
            globals_[row["key"]] = row["value"]
            continue
        if table == "user_settings" and row["key"] == "todo.defaultConnectionId" and row["value"] != "-1":
            row["value"] = "-1"
        insert(db, table, row)
    if matched != admins:
        raise ValueError("Mindestens ein angegebener Hauptadmin fehlt im Export.")
    for key, value in globals_.items():
        if key in USER_PREFS:
            value = "-1" if key == "todo.defaultConnectionId" else value
            db.execute("INSERT OR IGNORE INTO user_settings SELECT id,?,? FROM users", (key, value))
        if key == "planner.recurringSuggestions":
            db.execute("INSERT OR IGNORE INTO calendar_settings SELECT id,?,? FROM calendars", (key, value))
    return counts


def normalize_media(db, stage):
    uploads = stage / "uploads"
    for owner, key, value in db.execute("SELECT user_id,key,value FROM user_settings WHERE key IN ('background','background.rotateImages')").fetchall():
        names = json.loads(value or "[]") if key.endswith("Images") else [value]
        if not isinstance(names, list):
            raise ValueError(f"Ungültige Bildliste bei Profil {owner}.")
        updated = []
        for name in names:
            if not name:
                continue
            if not isinstance(name, str) or not re.fullmatch(rf"(u{owner}/)?[^/\\:\x00]+", name) or ".." in name:
                raise ValueError(f"Ungültige Bildreferenz bei Profil {owner}.")
            leaf = Path(name).name
            dest = uploads / f"u{owner}" / leaf
            if not dest.is_file() and "/" not in name and (uploads / name).is_file():
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(uploads / name, dest)
            if not dest.is_file():
                raise ValueError(f"Bilddatei fehlt: u{owner}/{leaf}")
            updated.append(f"u{owner}/{leaf}")
        text = json.dumps(updated) if key.endswith("Images") else (updated[0] if updated else "")
        db.execute("UPDATE user_settings SET value=? WHERE user_id=? AND key=?", (text, owner, key))


def check_calendar_links(db):
    joins = [
        ("Termin/Tag", "events e JOIN tags p ON p.id=e.tag_id"),
        ("Termin/Person", "events e JOIN persons p ON p.id=e.person_id"),
        ("Termin/Teilnehmer", "events e JOIN event_persons a ON a.event_id=e.id JOIN persons p ON p.id=a.person_id"),
        ("Serienausnahme", "event_recurrence_exceptions e JOIN events p ON p.id=e.event_id"),
        ("Ersatztermin", "event_recurrence_exceptions e JOIN events p ON p.id=e.replacement_event_id"),
    ]
    for kind, joined in joins:
        invalid = db.execute(f"SELECT e.id FROM {joined} WHERE e.calendar_id<>p.calendar_id LIMIT 1").fetchone()
        if invalid:
            raise ValueError(f"{kind} {invalid[0]} verweist auf eine andere Familie.")


def check_db(db):
    result = db.execute("PRAGMA integrity_check").fetchone()
    if result != ("ok",):
        raise ValueError(f"SQLite-Prüfung fehlgeschlagen: {result}")
    bad = db.execute("PRAGMA foreign_key_check").fetchone()
    if bad:
        raise ValueError(f"Ungültiger SQLite-Fremdschlüssel: {bad}")


def readonly(path):
    return sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)


def import_web(args):
    separate(args.source, args.to)
    fingerprint = verify(args.source, "web-export")
    admins = {s.strip().casefold() for s in (args.super_admin or [])}
    key = json.dumps([fingerprint, sorted(admins)])
    if (args.to / DATABASE).is_file():
        with closing(readonly(args.to / DATABASE)) as db:
            exists = db.execute("SELECT 1 FROM sqlite_master WHERE name='desktop_import_receipt'").fetchone()
            if exists and db.execute("SELECT 1 FROM desktop_import_receipt WHERE source=?", (key,)).fetchone():
                print("Dieser Export wurde bereits importiert.")
                return
        raise ValueError("Das Ziel enthält bereits andere Desktop-Daten.")
    with new_directory(args.to) as stage:
        subprocess.run([str(args.app.resolve()), "--init-data-dir", str(stage.resolve())], check=True)
        if not (stage / DATABASE).is_file():
            raise ValueError("Der Desktop-Host hat keine Datenbank initialisiert.")
        if (args.source / "uploads").exists():
            copy_tree(args.source / "uploads", stage / "uploads")
        with closing(sqlite3.connect(stage / DATABASE)) as db, db, (args.source / "rows.jsonl").open(encoding="utf-8") as rows:
            db.execute("PRAGMA foreign_keys=ON")
            counts = import_rows(db, rows, admins)
            check_calendar_links(db)
            normalize_media(db, stage)
            check_db(db)
            db.execute("CREATE TABLE desktop_import_receipt(source TEXT PRIMARY KEY)")
            db.execute("INSERT INTO desktop_import_receipt VALUES(?)", (key,))
            families = db.execute("""SELECT c.id,(SELECT count(*) FROM users WHERE calendar_id=c.id),
                  (SELECT count(*) FROM events WHERE calendar_id=c.id),
                  (SELECT count(*) FROM dashbo_todos t JOIN users u ON u.id=t.user_id WHERE u.calendar_id=c.id)
                  FROM calendars c ORDER BY c.id""").fetchall()
        if fingerprint != verify(args.source, "web-export"):
            raise ValueError("Export wurde während des Imports verändert.")
    print(json.dumps({"importierteQuellzeilen": counts, "familien_Id_Profile_Termine_Aufgaben": families}, ensure_ascii=False))


def backup(args):
    separate(args.source, args.to)
    with new_directory(args.to) as stage:
        with closing(readonly(args.source / DATABASE)) as source, closing(sqlite3.connect(stage / DATABASE)) as target:
            source.backup(target)
            check_db(target)
        if (args.source / "uploads").exists():
            copy_tree(args.source / "uploads", stage / "uploads")
        seal(stage, "desktop-backup")


def restore(args):
    separate(args.source, args.to)
    fingerprint = verify(args.source, "desktop-backup")
    with new_directory(args.to) as stage:
        shutil.copyfile(args.source / DATABASE, stage / DATABASE)
        if (args.source / "uploads").exists():
            copy_tree(args.source / "uploads", stage / "uploads")
        if fingerprint != verify(args.source, "desktop-backup"):
            raise ValueError("Sicherung wurde während der Wiederherstellung verändert.")
        with closing(sqlite3.connect(stage / DATABASE)) as db, db:
            check_db(db)
            db.execute("DELETE FROM sessions")
            db.execute("UPDATE calendar_sync_targets SET enabled=0")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest="action", required=True)
    for name in ("export", "import", "backup", "restore"):
        sub = subs.add_parser(name)
        sub.add_argument("--to", required=True, type=Path)
        if name == "export":
            sub.add_argument("--uploads", required=True, type=Path)
            sub.add_argument("--compose-service")
            sub.add_argument("--db-user")
            sub.add_argument("--database")
        else:
            sub.add_argument("--source", required=True, type=Path)
        if name == "import":
            sub.add_argument("--app", required=True, type=Path)
            group = sub.add_mutually_exclusive_group(required=True)
            group.add_argument("--super-admin", action="append", metavar="EMAIL")
            group.add_argument("--no-super-admin", action="store_true")
    args = parser.parse_args()
    {"export": export_web, "import": import_web, "backup": backup, "restore": restore}[args.action](args)


if __name__ == "__main__":
    try:
        main()
    except (OSError, sqlite3.Error, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"Dashbo-Daten: {error}")
