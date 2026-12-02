"""Run with DASHBO_TEST_APP pointing to a built Dashbohub executable."""
import json
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest
from types import SimpleNamespace

import desktop_data as data


class MigrationTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.export = self.root / "web"
        self.export.mkdir()
        self.app = Path(os.environ.get("DASHBO_TEST_APP", "src-tauri/target/debug/dashbohub.exe"))
        self.dest = self.root / "desktop"
        self.stamp = "2026-03-29T08:00:00+00:00"
        rows = []

        def row(table, **fields):
            fields = {k: fields.get(k, self.stamp if k in ("created_at", "updated_at") else None)
                      for k in data.TABLES[table].split()}
            rows.append(json.dumps([table, fields], ensure_ascii=False))

        row("calendars", id=11, name="Testfamilie")
        row("calendars", id=12, name="Zweite Familie")
        row("users", id=5, email="a@example.test", name="A", password_hash="fixture", role="admin", is_admin=True, calendar_id=11)
        row("users", id=6, email="b@example.test", name="B", password_hash="fixture", role="admin", is_admin=True, calendar_id=12)
        row("persons", id=17, calendar_id=12, name="B", color="blue", sort_order=0)
        row("events", id=10, calendar_id=11, user_id=5, title="Übermorgen", start_at=self.stamp, all_day=False,
            recurrence_freq="weekly", recurrence_interval=2, recurrence_until="2026-12-31T22:59:59.999Z", recurrence_time_zone="Europe/Berlin")
        row("event_recurrence_exceptions", id=4, calendar_id=11, event_id=10, occurrence_start_at=self.stamp)
        row("dashbo_todos", id=9, user_id=5, list_name="Familie", title="Brot", completed=False)
        row("user_settings", user_id=5, key="background", value="bild.jpg")
        for provider in ("outlook", "google"):
            row(provider + "_connections", id=1, user_id=5, **{provider + "_user_id": "remote-account-" + provider},
                email="a@example.test", display_name="A", color="blue")
        for tid, provider in enumerate(("outlook", "google"), 1):
            row("calendar_sync_targets", id=tid, provider=provider, calendar_id=11, provider_user_id=5, provider_connection_id=1,
                external_calendar_id="cal-" + provider, external_calendar_name="Dashbo", enabled=True)
            row("calendar_sync_event_mappings", id=tid, target_id=tid, sync_key="event:10", external_event_id="remote-" + provider)
        (self.export / "rows.jsonl").write_text("\n".join(rows), encoding="utf-8")
        (self.export / "uploads").mkdir()
        (self.export / "uploads" / "bild.jpg").write_bytes(b"synthetic-image")
        self.args = SimpleNamespace(source=self.export, to=self.dest, app=self.app, super_admin=["a@example.test"])
        data.seal(self.export, "web-export")

    def test_tampering_aborts_before_target_creation(self):
        (self.export / "uploads" / "bild.jpg").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "Dateiprüfsummen"):
            data.import_web(self.args)
        self.assertFalse(self.dest.exists())

    def test_round_trip(self):
        self.assertTrue(self.app.exists(), "Build Dashbohub or set DASHBO_TEST_APP")
        data.import_web(self.args)
        data.import_web(self.args)
        with data.closing(data.readonly(self.dest / data.DATABASE)) as db:
            self.assertEqual(db.execute("SELECT title FROM dashbo_todos").fetchall(), [("Brot",)])
            self.assertEqual(db.execute("SELECT event_id FROM event_recurrence_exceptions").fetchall(), [(10,)])
            self.assertEqual(db.execute("SELECT id,super_admin FROM users ORDER BY id").fetchall(), [(5, 1), (6, 0)])
            self.assertEqual(db.execute("SELECT value FROM user_settings WHERE key='background'").fetchone()[0], "u5/bild.jpg")
            targets = db.execute("""SELECT a.provider,t.enabled,m.external_event_id FROM desktop_calendar_accounts a
                 JOIN calendar_sync_targets t ON t.provider_connection_id=a.id JOIN calendar_sync_event_mappings m
                 ON m.target_id=t.id ORDER BY a.provider""").fetchall()
            self.assertEqual(targets, [("google", 0, "remote-google"), ("outlook", 0, "remote-outlook")])
        backup = self.root / "backup"
        restored = self.root / "restored"
        data.backup(SimpleNamespace(source=self.dest, to=backup))
        data.restore(SimpleNamespace(source=backup, to=restored))
        self.assertEqual((restored / "uploads/u5/bild.jpg").read_bytes(), b"synthetic-image")
        with data.closing(data.readonly(restored / data.DATABASE)) as db:
            self.assertEqual(db.execute("SELECT title,recurrence_interval,recurrence_until,recurrence_time_zone FROM events").fetchall(),
                             [("Übermorgen", 2, "2026-12-31T22:59:59.999Z", "Europe/Berlin")])
        with self.assertRaises(ValueError):
            data.restore(SimpleNamespace(source=backup, to=self.dest))

    def test_pre_timezone_export_retains_utc_and_series_bounds(self):
        source = self.export / "rows.jsonl"
        rows = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
        for table, row in rows:
            if table == "events":
                del row["recurrence_time_zone"]
        source.write_text("\n".join(json.dumps(r) for r in rows), encoding="utf-8")
        data.seal(self.export, "web-export")
        data.import_web(self.args)
        with data.closing(data.readonly(self.dest / data.DATABASE)) as db:
            self.assertEqual(db.execute("SELECT recurrence_interval,recurrence_until,recurrence_time_zone FROM events").fetchall(),
                             [(2, "2026-12-31T22:59:59.999Z", None)])

    def test_cross_family_link_rolls_back(self):
        rows = self.export / "rows.jsonl"
        with rows.open("a", encoding="utf-8") as file:
            file.write("\n" + json.dumps(["event_persons", {"event_id": 10, "person_id": 17}]))
        data.seal(self.export, "web-export")
        with self.assertRaisesRegex(ValueError, "andere Familie"):
            data.import_web(self.args)
        self.assertFalse(self.dest.exists())


if __name__ == "__main__":
    unittest.main()
