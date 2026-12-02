CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY AUTOINCREMENT, calendar_id INTEGER NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
  user_id INTEGER REFERENCES users(id) ON DELETE SET NULL, title TEXT NOT NULL, description TEXT, location TEXT,
  start_at TEXT NOT NULL, end_at TEXT, all_day INTEGER NOT NULL DEFAULT 0,
  tag_id INTEGER REFERENCES tags(id) ON DELETE SET NULL, person_id INTEGER REFERENCES persons(id) ON DELETE SET NULL,
  recurrence_freq TEXT, recurrence_interval INTEGER NOT NULL DEFAULT 1, recurrence_until TEXT, recurrence_time_zone TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS calendar_events_start ON events(calendar_id,start_at);
CREATE TABLE IF NOT EXISTS event_persons (
  event_id INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE, person_id INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
  PRIMARY KEY(event_id,person_id)
);
CREATE TABLE IF NOT EXISTS event_recurrence_exceptions (
  id INTEGER PRIMARY KEY AUTOINCREMENT, calendar_id INTEGER NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
  event_id INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE, occurrence_start_at TEXT NOT NULL,
  replacement_event_id INTEGER REFERENCES events(id) ON DELETE SET NULL, created_at TEXT DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT DEFAULT CURRENT_TIMESTAMP, UNIQUE(event_id,occurrence_start_at)
);
CREATE TABLE IF NOT EXISTS calendar_sync_feeds (
  calendar_id INTEGER PRIMARY KEY REFERENCES calendars(id) ON DELETE CASCADE, token TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, disabled_at TEXT
);
CREATE TABLE IF NOT EXISTS desktop_calendar_accounts (
  id INTEGER PRIMARY KEY AUTOINCREMENT, provider TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL, email TEXT, display_name TEXT, color TEXT NOT NULL DEFAULT 'cyan',
  secret_key TEXT NOT NULL UNIQUE, expires_at TEXT, scope TEXT, UNIQUE(provider,user_id,account_id)
);
CREATE TABLE IF NOT EXISTS calendar_sync_targets (
  id INTEGER PRIMARY KEY AUTOINCREMENT, calendar_id INTEGER NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
  provider TEXT NOT NULL, provider_user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider_connection_id INTEGER NOT NULL, external_calendar_id TEXT, external_calendar_name TEXT NOT NULL DEFAULT 'Dashbo',
  enabled INTEGER NOT NULL DEFAULT 1, last_synced_at TEXT, last_error TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  UNIQUE(calendar_id,provider,provider_user_id,provider_connection_id)
);
CREATE TABLE IF NOT EXISTS calendar_sync_event_mappings (
  id INTEGER PRIMARY KEY AUTOINCREMENT, target_id INTEGER NOT NULL REFERENCES calendar_sync_targets(id) ON DELETE CASCADE,
  sync_key TEXT NOT NULL, external_event_id TEXT NOT NULL, payload_hash TEXT, last_synced_at TEXT,
  created_at TEXT DEFAULT CURRENT_TIMESTAMP, updated_at TEXT DEFAULT CURRENT_TIMESTAMP, UNIQUE(target_id,sync_key)
);
CREATE TABLE IF NOT EXISTS desktop_calendar_cache (
  connection_id INTEGER NOT NULL REFERENCES desktop_calendar_accounts(id) ON DELETE CASCADE,
  range_start TEXT NOT NULL, range_end TEXT NOT NULL, fetched_at INTEGER NOT NULL, events TEXT NOT NULL,
  PRIMARY KEY(connection_id,range_start,range_end)
);
CREATE TABLE IF NOT EXISTS desktop_sync_creates (
 target_id INTEGER NOT NULL REFERENCES calendar_sync_targets(id) ON DELETE CASCADE,
 sync_key TEXT NOT NULL, request_id TEXT NOT NULL, payload TEXT NOT NULL, PRIMARY KEY(target_id,sync_key)
);
CREATE TABLE IF NOT EXISTS desktop_sync_removals (target_id INTEGER PRIMARY KEY REFERENCES calendar_sync_targets(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS desktop_sync_pending (
 calendar_id INTEGER PRIMARY KEY REFERENCES calendars(id) ON DELETE CASCADE, revision INTEGER NOT NULL, next_try INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS desktop_oauth_config (name TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS desktop_hosted_outlook (
  profile_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  connection_id INTEGER NOT NULL UNIQUE REFERENCES desktop_calendar_accounts(id) ON DELETE CASCADE,
  remote_calendar_id INTEGER NOT NULL, remote_admin INTEGER NOT NULL, needs_login INTEGER NOT NULL DEFAULT 0,
  last_error TEXT, last_attempt INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS desktop_web_revision (
  connection_id INTEGER PRIMARY KEY REFERENCES desktop_calendar_accounts(id) ON DELETE CASCADE,
  revision INTEGER NOT NULL
);

