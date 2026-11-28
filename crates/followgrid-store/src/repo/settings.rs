//! User settings kept in the `settings` key/value table.

use crate::actor::StoreHandle;
use crate::error::Result;
use followgrid_domain::RetentionPolicy;
use rusqlite::{Connection, OptionalExtension, params};

const RETENTION_KEY: &str = "audio_retention";
const BUDGET_KEY: &str = "audio_budget_gb";

/// Audio retention default and optional disk budget (whole GB; `None` means no eviction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSettings {
    pub retention: RetentionPolicy,
    pub budget_gb: Option<u32>,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            retention: RetentionPolicy::Keep,
            budget_gb: None,
        }
    }
}

fn get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

fn read(conn: &Connection) -> Result<AudioSettings> {
    // A value this build cannot parse falls back to the default rather than blocking recording.
    let retention = get(conn, RETENTION_KEY)?
        .and_then(|raw| RetentionPolicy::from_db_string(&raw).ok())
        .unwrap_or(RetentionPolicy::Keep);
    let budget_gb = get(conn, BUDGET_KEY)?.and_then(|raw| raw.parse().ok());
    Ok(AudioSettings {
        retention,
        budget_gb,
    })
}

impl StoreHandle {
    pub fn audio_settings(&self) -> Result<AudioSettings> {
        self.read(read)
    }

    /// Replaces both audio settings in one transaction.
    pub fn set_audio_settings(&self, settings: AudioSettings) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![RETENTION_KEY, settings.retention.to_db_string()],
            )?;
            match settings.budget_gb {
                Some(gb) => c.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![BUDGET_KEY, gb.to_string()],
                )?,
                None => c.execute("DELETE FROM settings WHERE key = ?1", [BUDGET_KEY])?,
            };
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{FakeClock, store_with_clock};

    #[test]
    fn defaults_then_round_trip() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert_eq!(store.audio_settings().unwrap(), AudioSettings::default());

        let set = AudioSettings {
            retention: RetentionPolicy::Days(7),
            budget_gb: Some(5),
        };
        store.set_audio_settings(set).unwrap();
        assert_eq!(store.audio_settings().unwrap(), set);

        let cleared = AudioSettings {
            retention: RetentionPolicy::ZeroAudio,
            budget_gb: None,
        };
        store.set_audio_settings(cleared).unwrap();
        assert_eq!(store.audio_settings().unwrap(), cleared);
    }

    #[test]
    fn unreadable_stored_values_fall_back_to_the_default() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        store
            .write(|c| {
                c.execute(
                    "INSERT INTO settings (key, value) VALUES
                     ('audio_retention', 'days:x'), ('audio_budget_gb', 'lots')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(store.audio_settings().unwrap(), AudioSettings::default());
    }
}
