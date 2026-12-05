//! User settings kept in the `settings` key/value table.

use crate::actor::StoreHandle;
use crate::error::Result;
use followgrid_domain::{AiProfile, RetentionPolicy};
use rusqlite::{Connection, OptionalExtension, params};

const RETENTION_KEY: &str = "audio_retention";
const BUDGET_KEY: &str = "audio_budget_gb";
const AI_PROFILE_KEY: &str = "ai_profile";
const BYOK_URL_KEY: &str = "byok_base_url";
const BYOK_MODEL_KEY: &str = "byok_model";
const BYOK_STT_MODEL_KEY: &str = "byok_stt_model";
const CAPTURE_APP_KEY: &str = "capture_app";
/// One row per keychain account: `1` when a key is stored, `0` when none is. The row only says
/// whether a key exists, so the settings panel never has to read the keychain.
const KEY_STORED_PREFIX: &str = "byok_key_stored.";
const LEGACY_KEY_SETTLED_KEY: &str = "byok_legacy_settled";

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

/// AI profile and BYOK endpoint. The API key is never here: it lives in the OS keychain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiSettings {
    pub profile: AiProfile,
    pub base_url: Option<String>,
    pub model: Option<String>,
    /// Speech-to-text model of the endpoint; `None` means no BYOK transcription.
    pub stt_model: Option<String>,
}

fn put(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn read_ai(conn: &Connection) -> Result<AiSettings> {
    // An unknown profile falls back to local, the choice that sends nothing out.
    let profile = get(conn, AI_PROFILE_KEY)?
        .and_then(|raw| AiProfile::from_db_string(&raw).ok())
        .unwrap_or_default();
    Ok(AiSettings {
        profile,
        base_url: get(conn, BYOK_URL_KEY)?,
        model: get(conn, BYOK_MODEL_KEY)?,
        stt_model: get(conn, BYOK_STT_MODEL_KEY)?,
    })
}

impl StoreHandle {
    pub fn audio_settings(&self) -> Result<AudioSettings> {
        self.read(read)
    }

    pub fn ai_settings(&self) -> Result<AiSettings> {
        self.read(read_ai)
    }

    /// Whether a key is stored under this keychain account; `None` when it was never recorded.
    pub fn key_stored(&self, account: &str) -> Result<Option<bool>> {
        let row = format!("{KEY_STORED_PREFIX}{account}");
        Ok(self.read(move |c| get(c, &row))?.map(|v| v == "1"))
    }

    pub fn set_key_stored(&self, account: &str, stored: bool) -> Result<()> {
        let row = format!("{KEY_STORED_PREFIX}{account}");
        self.write(move |c| put(c, &row, if stored { "1" } else { "0" }))
    }

    /// Whether the key kept before per-provider accounts was settled (moved, dropped or absent).
    pub fn legacy_key_settled(&self) -> Result<bool> {
        Ok(self.read(|c| get(c, LEGACY_KEY_SETTLED_KEY))?.is_some())
    }

    pub fn set_legacy_key_settled(&self) -> Result<()> {
        self.write(|c| put(c, LEGACY_KEY_SETTLED_KEY, "1"))
    }

    /// The app whose sound is recorded (bundle id or executable name), or `None` for the
    /// whole system.
    pub fn capture_app(&self) -> Result<Option<String>> {
        self.read(|c| get(c, CAPTURE_APP_KEY))
    }

    /// Stores the chosen app; `None` goes back to the whole system.
    pub fn set_capture_app(&self, app: Option<String>) -> Result<()> {
        self.write(move |c| match &app {
            Some(app) => put(c, CAPTURE_APP_KEY, app),
            None => {
                c.execute("DELETE FROM settings WHERE key = ?1", [CAPTURE_APP_KEY])?;
                Ok(())
            }
        })
    }

    /// Writes the profile and, when present, the endpoint in one transaction. A `None`
    /// endpoint field keeps the stored value, so switching back to local does not lose it.
    /// The speech model is optional, so `None` there removes it.
    pub fn set_ai_settings(&self, settings: AiSettings) -> Result<()> {
        self.write(move |c| {
            put(c, AI_PROFILE_KEY, settings.profile.to_db_string())?;
            if let Some(url) = &settings.base_url {
                put(c, BYOK_URL_KEY, url)?;
            }
            if let Some(model) = &settings.model {
                put(c, BYOK_MODEL_KEY, model)?;
            }
            match &settings.stt_model {
                Some(model) => put(c, BYOK_STT_MODEL_KEY, model)?,
                None => {
                    c.execute("DELETE FROM settings WHERE key = ?1", [BYOK_STT_MODEL_KEY])?;
                }
            }
            Ok(())
        })
    }

    /// Replaces both audio settings in one transaction.
    pub fn set_audio_settings(&self, settings: AudioSettings) -> Result<()> {
        self.write(move |c| {
            put(c, RETENTION_KEY, &settings.retention.to_db_string())?;
            match settings.budget_gb {
                Some(gb) => put(c, BUDGET_KEY, &gb.to_string())?,
                None => {
                    c.execute("DELETE FROM settings WHERE key = ?1", [BUDGET_KEY])?;
                }
            }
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
    fn the_capture_app_defaults_to_none_and_round_trips() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert_eq!(store.capture_app().unwrap(), None);
        store.set_capture_app(Some("us.zoom.xos".into())).unwrap();
        assert_eq!(store.capture_app().unwrap().as_deref(), Some("us.zoom.xos"));
        store.set_capture_app(Some("Teams.exe".into())).unwrap();
        assert_eq!(store.capture_app().unwrap().as_deref(), Some("Teams.exe"));
        store.set_capture_app(None).unwrap();
        assert_eq!(store.capture_app().unwrap(), None);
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

    #[test]
    fn ai_defaults_to_local_then_round_trips() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert_eq!(store.ai_settings().unwrap(), AiSettings::default());
        assert_eq!(store.ai_settings().unwrap().profile, AiProfile::Local);

        let byok = AiSettings {
            profile: AiProfile::Byok,
            base_url: Some("https://api.example.com/v1".to_owned()),
            model: Some("gpt-x".to_owned()),
            stt_model: Some("whisper-x".to_owned()),
        };
        store.set_ai_settings(byok.clone()).unwrap();
        assert_eq!(store.ai_settings().unwrap(), byok);

        // Back to local with no endpoint: the stored endpoint is kept.
        store
            .set_ai_settings(AiSettings {
                profile: AiProfile::Local,
                ..AiSettings::default()
            })
            .unwrap();
        let kept = store.ai_settings().unwrap();
        assert_eq!(kept.profile, AiProfile::Local);
        assert_eq!(kept.base_url, byok.base_url);
        assert_eq!(kept.model, byok.model);
        // The speech model is optional, so an absent one is removed rather than kept.
        assert_eq!(kept.stt_model, None);
    }

    #[test]
    fn key_markers_are_unknown_until_recorded_and_kept_per_account() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert_eq!(store.key_stored("a").unwrap(), None);
        store.set_key_stored("a", true).unwrap();
        assert_eq!(store.key_stored("a").unwrap(), Some(true));
        assert_eq!(store.key_stored("b").unwrap(), None);
        store.set_key_stored("a", false).unwrap();
        assert_eq!(store.key_stored("a").unwrap(), Some(false));
    }

    #[test]
    fn the_legacy_key_settles_once() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert!(!store.legacy_key_settled().unwrap());
        store.set_legacy_key_settled().unwrap();
        assert!(store.legacy_key_settled().unwrap());
    }

    #[test]
    fn unknown_ai_profile_falls_back_to_local() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        store
            .write(|c| {
                c.execute(
                    "INSERT INTO settings (key, value) VALUES ('ai_profile', 'cloud')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(store.ai_settings().unwrap().profile, AiProfile::Local);
    }
}
