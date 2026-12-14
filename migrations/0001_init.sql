-- 首次初始化：创建表（幂等）

CREATE TABLE IF NOT EXISTS cards (
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  bank              TEXT    NOT NULL,
  "limit"           REAL    NOT NULL,
  billing_day       INTEGER NOT NULL,
  due_day_type      TEXT    NOT NULL,
  due_day_value     INTEGER NOT NULL,
  annual_fee        REAL    NOT NULL DEFAULT 0,
  annual_fee_month  INTEGER NOT NULL,
  annual_fee_day    INTEGER NOT NULL,
  due_remind        TEXT,
  fee_remind        TEXT,
  created_at        TEXT    NOT NULL,
  updated_at        TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS channels (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  name         TEXT    NOT NULL,
  url          TEXT    NOT NULL,
  content_type TEXT    NOT NULL,
  post_data    TEXT    NOT NULL,
  created_at   TEXT    NOT NULL,
  updated_at   TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
