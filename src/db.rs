//! SQLite history: samples, charge/discharge sessions and daily health.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub type Result<T> = rusqlite::Result<T>;

const SCHEMA_VERSION: i32 = 2;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS samples (
    ts         INTEGER PRIMARY KEY,  -- unix seconds
    power_w    REAL,
    charge     REAL,                 -- %
    energy_wh  REAL,
    state      TEXT NOT NULL,
    on_ac      INTEGER NOT NULL,
    brightness REAL                  -- % (display backlight), when known
);
-- samples older than `raw_days`, averaged per minute
CREATE TABLE IF NOT EXISTS samples_1m (
    ts         INTEGER PRIMARY KEY,
    power_w    REAL,
    charge     REAL,
    energy_wh  REAL,
    state      TEXT NOT NULL,
    on_ac      INTEGER NOT NULL,
    brightness REAL
);
CREATE TABLE IF NOT EXISTS sessions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    kind            TEXT NOT NULL,   -- 'discharge' | 'charge'
    start_ts        INTEGER NOT NULL,
    end_ts          INTEGER NOT NULL,
    start_charge    REAL,
    end_charge      REAL,
    start_energy_wh REAL,
    end_energy_wh   REAL,
    open            INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_start ON sessions(start_ts);
CREATE TABLE IF NOT EXISTS health (
    day                   TEXT PRIMARY KEY,  -- YYYY-MM-DD, local time
    energy_full_wh        REAL,
    energy_full_design_wh REAL,
    health_percent        REAL,
    cycle_count           INTEGER
);
";

/// v2: estimated energy per app (only recorded while on battery).
const SCHEMA_V2: &str = "
CREATE TABLE IF NOT EXISTS app_samples (
    ts        INTEGER NOT NULL,
    name      TEXT NOT NULL,     -- '@system' = display & idle system
    cpu       REAL NOT NULL,     -- % of the whole machine
    power_w   REAL,
    energy_wh REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS app_samples_ts ON app_samples(ts);
-- app_samples older than `raw_days`, summed per hour
CREATE TABLE IF NOT EXISTS app_hourly (
    ts        INTEGER NOT NULL,
    name      TEXT NOT NULL,
    cpu       REAL NOT NULL,
    energy_wh REAL NOT NULL,
    PRIMARY KEY (ts, name)
);
-- top consumers of each finished discharge session, kept forever
CREATE TABLE IF NOT EXISTS session_apps (
    session_id INTEGER NOT NULL,
    name       TEXT NOT NULL,
    energy_wh  REAL NOT NULL,
    PRIMARY KEY (session_id, name)
);
";

/// Energy used by one app over a period.
#[derive(Debug, Clone, Serialize)]
pub struct AppEnergy {
    pub name: String,
    pub energy_wh: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    pub ts: i64,
    pub power_w: Option<f64>,
    pub charge: Option<f64>,
    pub energy_wh: Option<f64>,
    pub state: String,
    pub on_ac: bool,
    pub brightness: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Discharge,
    Charge,
}

impl SessionKind {
    fn as_str(self) -> &'static str {
        match self {
            SessionKind::Discharge => "discharge",
            SessionKind::Charge => "charge",
        }
    }
    fn parse(s: &str) -> SessionKind {
        if s == "charge" {
            SessionKind::Charge
        } else {
            SessionKind::Discharge
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub id: i64,
    pub kind: SessionKind,
    pub start_ts: i64,
    pub end_ts: i64,
    pub start_charge: Option<f64>,
    pub end_charge: Option<f64>,
    pub start_energy_wh: Option<f64>,
    pub end_energy_wh: Option<f64>,
    pub open: bool,
}

impl Session {
    pub fn duration_s(&self) -> i64 {
        (self.end_ts - self.start_ts).max(0)
    }
    /// Energy used (discharge) or added (charge), in Wh.
    pub fn energy_wh(&self) -> Option<f64> {
        Some((self.start_energy_wh? - self.end_energy_wh?).abs())
    }
    pub fn avg_power_w(&self) -> Option<f64> {
        let h = self.duration_s() as f64 / 3600.0;
        (h > 0.0).then(|| self.energy_wh().map(|e| e / h)).flatten()
    }
    /// Charge lost or gained per hour, in %.
    pub fn rate_percent_h(&self) -> Option<f64> {
        let h = self.duration_s() as f64 / 3600.0;
        let d = (self.start_charge? - self.end_charge?).abs();
        (h > 0.0).then_some(d / h)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthRow {
    pub day: String,
    pub energy_full_wh: Option<f64>,
    pub energy_full_design_wh: Option<f64>,
    pub health_percent: Option<f64>,
    pub cycle_count: Option<i64>,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open() -> Result<Db> {
        let path = crate::config::db_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Db::open_at(&path)
    }

    pub fn open_at(path: &std::path::Path) -> Result<Db> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let version: i32 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version < 1 {
            self.conn.execute_batch(SCHEMA)?;
        }
        if version < 2 {
            self.conn.execute_batch(SCHEMA_V2)?;
        }
        if version < SCHEMA_VERSION {
            self.conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------- samples --

    pub fn insert_sample(&self, s: &Sample) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO samples (ts, power_w, charge, energy_wh, state, on_ac, brightness)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![s.ts, s.power_w, s.charge, s.energy_wh, s.state, s.on_ac, s.brightness],
        )?;
        Ok(())
    }

    /// Samples (raw and per-minute) from `since` on, oldest first.
    pub fn samples_since(&self, since: i64) -> Result<Vec<Sample>> {
        let mut stmt = self.conn.prepare(
            "SELECT ts, power_w, charge, energy_wh, state, on_ac, brightness FROM samples_1m WHERE ts >= ?1
             UNION ALL
             SELECT ts, power_w, charge, energy_wh, state, on_ac, brightness FROM samples WHERE ts >= ?1
             ORDER BY ts",
        )?;
        let rows = stmt.query_map([since], |r| {
            Ok(Sample {
                ts: r.get(0)?,
                power_w: r.get(1)?,
                charge: r.get(2)?,
                energy_wh: r.get(3)?,
                state: r.get(4)?,
                on_ac: r.get(5)?,
                brightness: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn last_sample(&self) -> Result<Option<Sample>> {
        self.conn
            .query_row(
                "SELECT ts, power_w, charge, energy_wh, state, on_ac, brightness
                 FROM samples ORDER BY ts DESC LIMIT 1",
                [],
                |r| {
                    Ok(Sample {
                        ts: r.get(0)?,
                        power_w: r.get(1)?,
                        charge: r.get(2)?,
                        energy_wh: r.get(3)?,
                        state: r.get(4)?,
                        on_ac: r.get(5)?,
                        brightness: r.get(6)?,
                    })
                },
            )
            .optional()
    }

    /// Average discharge power over the last `days`, for "is this unusual?" checks.
    pub fn avg_discharge_power(&self, since: i64) -> Result<Option<f64>> {
        self.conn.query_row(
            "SELECT AVG(power_w) FROM (
                SELECT power_w FROM samples WHERE ts >= ?1 AND state = 'discharging' AND power_w > 0
                UNION ALL
                SELECT power_w FROM samples_1m WHERE ts >= ?1 AND state = 'discharging' AND power_w > 0)",
            [since],
            |r| r.get(0),
        )
    }

    // --------------------------------------------------------- sessions --

    pub fn open_session(&self) -> Result<Option<Session>> {
        self.conn
            .query_row(
                &format!("{SESSION_COLS} WHERE open = 1 ORDER BY id DESC LIMIT 1"),
                [],
                session_row,
            )
            .optional()
    }

    pub fn start_session(&self, kind: SessionKind, s: &Sample) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO sessions (kind, start_ts, end_ts, start_charge, end_charge,
                                   start_energy_wh, end_energy_wh, open)
             VALUES (?1, ?2, ?2, ?3, ?3, ?4, ?4, 1)",
            params![kind.as_str(), s.ts, s.charge, s.energy_wh],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Moves the end of an open session to the latest sample.
    pub fn extend_session(&self, id: i64, s: &Sample) -> Result<()> {
        self.conn.execute(
            "UPDATE sessions SET end_ts = ?2,
                 end_charge = COALESCE(?3, end_charge),
                 end_energy_wh = COALESCE(?4, end_energy_wh)
             WHERE id = ?1",
            params![id, s.ts, s.charge, s.energy_wh],
        )?;
        Ok(())
    }

    /// Closes a session; sessions shorter than `min_s` are dropped as noise.
    /// The top consumers of a discharge session are saved with it.
    pub fn close_session(&self, id: i64, min_s: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO session_apps (session_id, name, energy_wh)
             SELECT s.id, a.name, SUM(a.energy_wh) FROM sessions s
             JOIN app_samples a ON a.ts BETWEEN s.start_ts AND s.end_ts
             WHERE s.id = ?1 AND s.kind = 'discharge'
             GROUP BY a.name ORDER BY SUM(a.energy_wh) DESC LIMIT 12",
            [id],
        )?;
        self.conn.execute(
            "DELETE FROM session_apps WHERE session_id = ?1
             AND (SELECT end_ts - start_ts FROM sessions WHERE id = ?1) < ?2",
            params![id, min_s],
        )?;
        self.conn.execute(
            "DELETE FROM sessions WHERE id = ?1 AND end_ts - start_ts < ?2",
            params![id, min_s],
        )?;
        self.conn
            .execute("UPDATE sessions SET open = 0 WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Newest first.
    pub fn sessions(&self, limit: usize) -> Result<Vec<Session>> {
        let mut stmt = self
            .conn
            .prepare(&format!("{SESSION_COLS} ORDER BY start_ts DESC LIMIT ?1"))?;
        let rows = stmt.query_map([limit as i64], session_row)?;
        rows.collect()
    }

    // ------------------------------------------------------------- apps --

    /// Records the estimated energy of each app over the last `dt_s` seconds.
    pub fn insert_apps(&self, ts: i64, dt_s: f64, rows: &[(String, f32, f64)]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO app_samples (ts, name, cpu, power_w, energy_wh) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (name, cpu, w) in rows {
                stmt.execute(params![ts, name, f64::from(*cpu), w, w * dt_s / 3600.0])?;
            }
        }
        tx.commit()
    }

    /// Top consumers from `since` on (raw and hourly data), biggest first.
    pub fn top_apps_since(&self, since: i64, limit: usize) -> Result<Vec<AppEnergy>> {
        self.app_query(
            "SELECT name, SUM(e) FROM (
                SELECT name, energy_wh AS e FROM app_samples WHERE ts >= ?1
                UNION ALL
                SELECT name, energy_wh AS e FROM app_hourly WHERE ts >= ?1)
             GROUP BY name ORDER BY SUM(e) DESC LIMIT ?2",
            params![since, limit as i64],
        )
    }

    /// Top consumers of one session (saved, or live for an open session).
    pub fn session_apps(&self, s: &Session, limit: usize) -> Result<Vec<AppEnergy>> {
        if s.open {
            return self.app_query(
                "SELECT name, SUM(energy_wh) FROM app_samples WHERE ts BETWEEN ?1 AND ?2
                 GROUP BY name ORDER BY SUM(energy_wh) DESC LIMIT ?3",
                params![s.start_ts, s.end_ts, limit as i64],
            );
        }
        self.app_query(
            "SELECT name, energy_wh FROM session_apps WHERE session_id = ?1
             ORDER BY energy_wh DESC LIMIT ?2",
            params![s.id, limit as i64],
        )
    }

    /// Top consumers over the last `n` discharge sessions.
    pub fn top_apps_last_sessions(&self, n: usize, limit: usize) -> Result<Vec<AppEnergy>> {
        let sessions: Vec<Session> = self
            .sessions(n * 4)?
            .into_iter()
            .filter(|s| s.kind == SessionKind::Discharge)
            .take(n)
            .collect();
        let mut total: std::collections::HashMap<String, f64> = Default::default();
        for s in &sessions {
            for a in self.session_apps(s, 50)? {
                *total.entry(a.name).or_default() += a.energy_wh;
            }
        }
        let mut v: Vec<AppEnergy> = total
            .into_iter()
            .map(|(name, energy_wh)| AppEnergy { name, energy_wh })
            .collect();
        v.sort_by(|a, b| b.energy_wh.total_cmp(&a.energy_wh));
        v.truncate(limit);
        Ok(v)
    }

    fn app_query(&self, sql: &str, p: impl rusqlite::Params) -> Result<Vec<AppEnergy>> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map(p, |r| {
            Ok(AppEnergy {
                name: r.get(0)?,
                energy_wh: r.get(1)?,
            })
        })?;
        rows.collect()
    }

    /// Idle power while on battery: the 10th percentile of discharge power since `since`.
    /// `None` until there are at least 30 minutes of samples.
    pub fn baseline_power(&self, since: i64) -> Result<Option<f64>> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM samples WHERE ts >= ?1 AND state = 'discharging' AND power_w > 0",
            [since],
            |r| r.get(0),
        )?;
        if n < 180 {
            return Ok(None);
        }
        self.conn
            .query_row(
                "SELECT power_w FROM samples WHERE ts >= ?1 AND state = 'discharging' AND power_w > 0
                 ORDER BY power_w LIMIT 1 OFFSET ?2",
                params![since, n / 10],
                |r| r.get(0),
            )
            .optional()
    }

    // ----------------------------------------------------------- health --

    pub fn upsert_health(&self, h: &HealthRow) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO health (day, energy_full_wh, energy_full_design_wh, health_percent, cycle_count)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![h.day, h.energy_full_wh, h.energy_full_design_wh, h.health_percent, h.cycle_count],
        )?;
        Ok(())
    }

    /// Oldest first.
    pub fn health_history(&self) -> Result<Vec<HealthRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT day, energy_full_wh, energy_full_design_wh, health_percent, cycle_count
             FROM health ORDER BY day",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(HealthRow {
                day: r.get(0)?,
                energy_full_wh: r.get(1)?,
                energy_full_design_wh: r.get(2)?,
                health_percent: r.get(3)?,
                cycle_count: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    // ------------------------------------------------------ maintenance --

    /// Averages raw samples older than `raw_days` per minute and drops
    /// everything older than `keep_days`.
    pub fn maintain(&self, now: i64, raw_days: u32, keep_days: u32) -> Result<()> {
        let raw_cut = now - i64::from(raw_days) * 86_400;
        let keep_cut = now - i64::from(keep_days.max(raw_days)) * 86_400;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO samples_1m (ts, power_w, charge, energy_wh, state, on_ac, brightness)
             SELECT (ts / 60) * 60, AVG(power_w), AVG(charge), AVG(energy_wh),
                    MAX(state), MAX(on_ac), AVG(brightness)
             FROM samples WHERE ts < ?1 GROUP BY ts / 60",
            [raw_cut],
        )?;
        tx.execute("DELETE FROM samples WHERE ts < ?1", [raw_cut])?;
        tx.execute(
            "INSERT INTO app_hourly (ts, name, cpu, energy_wh)
             SELECT (ts / 3600) * 3600, name, AVG(cpu), SUM(energy_wh)
             FROM app_samples WHERE ts < ?1 GROUP BY ts / 3600, name
             ON CONFLICT (ts, name) DO UPDATE SET energy_wh = energy_wh + excluded.energy_wh",
            [raw_cut],
        )?;
        tx.execute("DELETE FROM app_samples WHERE ts < ?1", [raw_cut])?;
        tx.execute("DELETE FROM app_hourly WHERE ts < ?1", [keep_cut])?;
        tx.execute("DELETE FROM samples_1m WHERE ts < ?1", [keep_cut])?;
        tx.commit()
    }
}

const SESSION_COLS: &str = "SELECT id, kind, start_ts, end_ts, start_charge, end_charge,
    start_energy_wh, end_energy_wh, open FROM sessions";

fn session_row(r: &rusqlite::Row<'_>) -> Result<Session> {
    let kind: String = r.get(1)?;
    Ok(Session {
        id: r.get(0)?,
        kind: SessionKind::parse(&kind),
        start_ts: r.get(2)?,
        end_ts: r.get(3)?,
        start_charge: r.get(4)?,
        end_charge: r.get(5)?,
        start_energy_wh: r.get(6)?,
        end_energy_wh: r.get(7)?,
        open: r.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ts: i64, charge: f64, energy: f64, state: &str) -> Sample {
        Sample {
            ts,
            power_w: Some(10.0),
            charge: Some(charge),
            energy_wh: Some(energy),
            state: state.into(),
            on_ac: state != "discharging",
            brightness: None,
        }
    }

    #[test]
    fn session_lifecycle_and_short_sessions_dropped() {
        let db = Db::open_at(std::path::Path::new(":memory:")).unwrap();
        let a = sample(0, 100.0, 60.0, "discharging");
        let id = db.start_session(SessionKind::Discharge, &a).unwrap();
        db.extend_session(id, &sample(3600, 80.0, 48.0, "discharging")).unwrap();
        db.close_session(id, 60).unwrap();
        let s = &db.sessions(10).unwrap()[0];
        assert_eq!(s.energy_wh(), Some(12.0));
        assert_eq!(s.avg_power_w(), Some(12.0));
        assert_eq!(s.rate_percent_h(), Some(20.0));
        assert!(!s.open);

        let id = db.start_session(SessionKind::Charge, &sample(4000, 80.0, 48.0, "charging")).unwrap();
        db.extend_session(id, &sample(4030, 81.0, 49.0, "charging")).unwrap();
        db.close_session(id, 60).unwrap();
        assert_eq!(db.sessions(10).unwrap().len(), 1);
    }

    #[test]
    fn session_keeps_its_top_apps() {
        let db = Db::open_at(std::path::Path::new(":memory:")).unwrap();
        let id = db.start_session(SessionKind::Discharge, &sample(0, 100.0, 60.0, "discharging")).unwrap();
        for ts in [10, 20, 30] {
            db.insert_apps(ts, 3600.0, &[("firefox".into(), 20.0, 3.0), ("@system".into(), 0.0, 5.0)]).unwrap();
        }
        db.extend_session(id, &sample(600, 90.0, 54.0, "discharging")).unwrap();
        let live = db.session_apps(&db.sessions(1).unwrap()[0], 5).unwrap();
        assert_eq!(live[0].name, "@system");
        assert_eq!(live[0].energy_wh, 15.0);
        db.close_session(id, 60).unwrap();
        db.conn.execute("DELETE FROM app_samples", []).unwrap();
        let saved = db.session_apps(&db.sessions(1).unwrap()[0], 5).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].energy_wh, 9.0);
        assert_eq!(db.top_apps_last_sessions(5, 5).unwrap()[1].name, "firefox");
    }

    #[test]
    fn maintain_rolls_up_old_samples() {
        let db = Db::open_at(std::path::Path::new(":memory:")).unwrap();
        for i in 0..6 {
            db.insert_sample(&sample(i * 10, 50.0, 30.0, "discharging")).unwrap();
        }
        db.insert_sample(&sample(10 * 86_400, 50.0, 30.0, "discharging")).unwrap();
        db.maintain(10 * 86_400, 7, 90).unwrap();
        let all = db.samples_since(0).unwrap();
        assert_eq!(all.len(), 2); // one minute bucket + the recent raw sample
        assert_eq!(all[0].ts, 0);
    }
}
