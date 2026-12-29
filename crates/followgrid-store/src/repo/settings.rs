//! User settings kept in the `settings` key/value table.

use crate::actor::StoreHandle;
use crate::error::Result;
use crate::read_only::ReadOnlyStore;
use followgrid_domain::{RetentionPolicy, SpeechEngine, SummaryEngine, SummaryLanguage};
use rusqlite::{Connection, OptionalExtension, params};

const RETENTION_KEY: &str = "audio_retention";
const BUDGET_KEY: &str = "audio_budget_gb";
/// The single `local | byok` choice of earlier builds, replaced by the two engines below.
const LEGACY_PROFILE_KEY: &str = "ai_profile";
const SPEECH_ENGINE_KEY: &str = "speech_engine";
const SUMMARY_ENGINE_KEY: &str = "summary_engine";
const SUMMARY_LANGUAGE_KEY: &str = "summary_language";
const LOCAL_STRICT_KEY: &str = "local_strict";
const BYOK_URL_KEY: &str = "byok_base_url";
const BYOK_MODEL_KEY: &str = "byok_model";
const BYOK_STT_MODEL_KEY: &str = "byok_stt_model";
const BYOK_STT_URL_KEY: &str = "byok_stt_base_url";
const KEY_INHERIT_KEY: &str = "byok_key_inherit";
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

fn read_local_strict(conn: &Connection) -> Result<bool> {
    Ok(get(conn, LOCAL_STRICT_KEY)?.as_deref() == Some("1"))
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

/// Which engine transcribes and which summarizes, and the BYOK endpoint of each. The API keys are
/// never here: they live in the OS keychain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiSettings {
    pub speech: SpeechEngine,
    pub summary: SummaryEngine,
    pub summary_language: SummaryLanguage,
    /// Endpoint and chat model of the summary.
    pub base_url: Option<String>,
    pub model: Option<String>,
    /// Endpoint and speech-to-text model of the transcription; `None` means none was picked.
    pub stt_base_url: Option<String>,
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

fn put_or_delete(conn: &Connection, key: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(value) => put(conn, key, value),
        None => {
            conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
            Ok(())
        }
    }
}

fn read_ai(conn: &Connection) -> Result<AiSettings> {
    // An unknown value falls back to the default, which sends nothing out.
    Ok(AiSettings {
        speech: get(conn, SPEECH_ENGINE_KEY)?
            .and_then(|raw| SpeechEngine::from_db_string(&raw).ok())
            .unwrap_or_default(),
        summary: get(conn, SUMMARY_ENGINE_KEY)?
            .and_then(|raw| SummaryEngine::from_db_string(&raw).ok())
            .unwrap_or_default(),
        summary_language: get(conn, SUMMARY_LANGUAGE_KEY)?
            .and_then(|raw| SummaryLanguage::from_db_string(&raw).ok())
            .unwrap_or_default(),
        base_url: get(conn, BYOK_URL_KEY)?,
        model: get(conn, BYOK_MODEL_KEY)?,
        stt_base_url: get(conn, BYOK_STT_URL_KEY)?,
        stt_model: get(conn, BYOK_STT_MODEL_KEY)?,
    })
}

fn write_ai(conn: &Connection, settings: &AiSettings) -> Result<()> {
    put(conn, SPEECH_ENGINE_KEY, settings.speech.to_db_string())?;
    put(conn, SUMMARY_ENGINE_KEY, settings.summary.to_db_string())?;
    put(
        conn,
        SUMMARY_LANGUAGE_KEY,
        settings.summary_language.to_db_string(),
    )?;
    put_or_delete(conn, BYOK_URL_KEY, settings.base_url.as_deref())?;
    put_or_delete(conn, BYOK_MODEL_KEY, settings.model.as_deref())?;
    put_or_delete(conn, BYOK_STT_URL_KEY, settings.stt_base_url.as_deref())?;
    put_or_delete(conn, BYOK_STT_MODEL_KEY, settings.stt_model.as_deref())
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

    /// Whether keys of endpoints saved by an earlier version still have to be copied to the
    /// accounts those endpoints use now.
    pub fn key_inherit_pending(&self) -> Result<bool> {
        Ok(self.read(|c| get(c, KEY_INHERIT_KEY))?.is_some())
    }

    pub fn set_key_inherit_pending(&self, pending: bool) -> Result<()> {
        self.write(move |c| put_or_delete(c, KEY_INHERIT_KEY, pending.then_some("1")))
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

    /// Replaces every AI setting in one transaction; a `None` endpoint field is removed.
    pub fn set_ai_settings(&self, settings: AiSettings) -> Result<()> {
        self.write(move |c| write_ai(c, &settings))
    }

    /// Turns the `local | byok` profile of an earlier build into the two engines, once, keeping
    /// what it did: `local` transcribed with the installed model and summarized nothing, `byok`
    /// transcribed on this machine when a model was installed, else in the cloud, and summarized
    /// in the cloud.
    pub fn settle_legacy_profile(&self, speech_model_installed: bool) -> Result<()> {
        self.write(move |c| {
            let Some(profile) = get(c, LEGACY_PROFILE_KEY)? else {
                return Ok(());
            };
            let mut settings = read_ai(c)?;
            if profile == "byok" {
                settings.summary = SummaryEngine::Cloud;
                if !speech_model_installed && settings.stt_model.is_some() {
                    settings.speech = SpeechEngine::Cloud;
                }
            }
            write_ai(c, &settings)?;
            put_or_delete(c, LEGACY_PROFILE_KEY, None)
        })
    }

    /// Whether Local Strict is on: nothing leaves the machine but a download the user starts.
    pub fn local_strict(&self) -> Result<bool> {
        self.read(read_local_strict)
    }

    pub fn set_local_strict(&self, on: bool) -> Result<()> {
        self.write(move |c| put(c, LOCAL_STRICT_KEY, if on { "1" } else { "0" }))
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

impl ReadOnlyStore {
    /// Whether Local Strict is on, as the desktop app last stored it.
    pub fn local_strict(&self) -> Result<bool> {
        self.read(read_local_strict)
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
    fn ai_defaults_to_this_machine_then_round_trips() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        assert_eq!(store.ai_settings().unwrap(), AiSettings::default());
        assert!(!store.local_strict().unwrap());

        let cloud = AiSettings {
            speech: SpeechEngine::Cloud,
            summary: SummaryEngine::Cloud,
            summary_language: SummaryLanguage::Fr,
            base_url: Some("https://api.example.com/v1".to_owned()),
            model: Some("gpt-x".to_owned()),
            stt_base_url: Some("https://stt.example.com/v1".to_owned()),
            stt_model: Some("whisper-x".to_owned()),
        };
        store.set_ai_settings(cloud.clone()).unwrap();
        assert_eq!(store.ai_settings().unwrap(), cloud);
        store.set_ai_settings(AiSettings::default()).unwrap();
        assert_eq!(store.ai_settings().unwrap(), AiSettings::default());

        store.set_local_strict(true).unwrap();
        assert!(store.local_strict().unwrap());
    }

    #[test]
    fn the_legacy_profile_becomes_the_two_engines_it_stood_for() {
        let legacy = |profile: &str, stt: Option<&str>, installed: bool| {
            let (_dir, store) = store_with_clock(FakeClock::new(0));
            let (profile, stt) = (profile.to_owned(), stt.map(str::to_owned));
            store
                .write(move |c| {
                    put(c, LEGACY_PROFILE_KEY, &profile)?;
                    put(c, BYOK_URL_KEY, "https://api.example.com/v1")?;
                    put_or_delete(c, BYOK_STT_MODEL_KEY, stt.as_deref())
                })
                .unwrap();
            store.settle_legacy_profile(installed).unwrap();
            // Once settled, a second launch changes nothing.
            store.settle_legacy_profile(!installed).unwrap();
            let s = store.ai_settings().unwrap();
            assert_eq!(s.base_url.as_deref(), Some("https://api.example.com/v1"));
            (s.speech, s.summary)
        };
        use {SpeechEngine as Sp, SummaryEngine as Su};
        assert_eq!(legacy("local", Some("w"), false), (Sp::Local, Su::Off));
        assert_eq!(legacy("byok", Some("w"), true), (Sp::Local, Su::Cloud));
        assert_eq!(legacy("byok", Some("w"), false), (Sp::Cloud, Su::Cloud));
        assert_eq!(legacy("byok", None, false), (Sp::Local, Su::Cloud));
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
    fn unknown_engines_fall_back_to_the_default() {
        let (_dir, store) = store_with_clock(FakeClock::new(0));
        store
            .write(|c| {
                put(c, SPEECH_ENGINE_KEY, "elsewhere")?;
                put(c, SUMMARY_ENGINE_KEY, "local")
            })
            .unwrap();
        assert_eq!(store.ai_settings().unwrap(), AiSettings::default());
    }
}
