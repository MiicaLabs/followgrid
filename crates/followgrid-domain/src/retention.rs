//! Politique de rétention audio.

use crate::error::{DomainError, Result};

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetentionPolicy {
    /// Conserve l'audio sans limite de durée.
    Keep,
    /// Conserve l'audio N jours.
    Days(u32),
    /// Supprime l'audio dès que la transcription est validée.
    ZeroAudio,
}

impl RetentionPolicy {
    #[must_use]
    pub fn to_db_string(self) -> String {
        match self {
            Self::Keep => "keep".to_owned(),
            Self::Days(n) => format!("days:{n}"),
            Self::ZeroAudio => "zero_audio".to_owned(),
        }
    }

    pub fn from_db_string(raw: &str) -> Result<Self> {
        match raw {
            "keep" => Ok(Self::Keep),
            "zero_audio" => Ok(Self::ZeroAudio),
            other => other
                .strip_prefix("days:")
                .and_then(|n| n.parse().ok())
                .map(Self::Days)
                .ok_or_else(|| DomainError::InvalidValue {
                    field: "retention",
                    value: other.to_owned(),
                }),
        }
    }

    /// Indique si l'audio d'une réunion doit être purgé.
    #[must_use]
    pub fn should_purge_audio(self, age_ms: i64, transcript_validated: bool) -> bool {
        match self {
            Self::Keep => false,
            Self::Days(n) => age_ms >= i64::from(n) * DAY_MS,
            Self::ZeroAudio => transcript_validated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purge_rules() {
        assert!(!RetentionPolicy::Keep.should_purge_audio(i64::MAX, true));
        assert!(!RetentionPolicy::Days(30).should_purge_audio(29 * DAY_MS, true));
        assert!(RetentionPolicy::Days(30).should_purge_audio(30 * DAY_MS, false));
        assert!(!RetentionPolicy::ZeroAudio.should_purge_audio(0, false));
        assert!(RetentionPolicy::ZeroAudio.should_purge_audio(0, true));
    }

    #[test]
    fn db_round_trip() {
        for p in [
            RetentionPolicy::Keep,
            RetentionPolicy::Days(7),
            RetentionPolicy::ZeroAudio,
        ] {
            assert_eq!(
                RetentionPolicy::from_db_string(&p.to_db_string()).unwrap(),
                p
            );
        }
        assert!(RetentionPolicy::from_db_string("days:x").is_err());
    }
}
