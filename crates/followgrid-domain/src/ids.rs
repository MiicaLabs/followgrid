//! Identifiants fortement typés.

use crate::error::{DomainError, Result};
use std::fmt;

fn validate(raw: &str) -> Result<()> {
    let ok = !raw.is_empty()
        && raw.len() <= 64
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(DomainError::InvalidId(raw.to_owned()))
    }
}

macro_rules! id_type {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Valide et construit l'identifiant (`[A-Za-z0-9_-]`, 1 à 64 caractères).
            pub fn new(raw: impl Into<String>) -> Result<Self> {
                let raw = raw.into();
                validate(&raw)?;
                Ok(Self(raw))
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// Identifiant d'une réunion.
    MeetingId
);
id_type!(
    /// Identifiant d'une carte d'action.
    ActionCardId
);

impl MeetingId {
    /// Lien profond de lecture : `followgrid://play/<id>?t=<secondes>`.
    #[must_use]
    pub fn play_link(&self, seconds: u32) -> String {
        format!("followgrid://play/{}?t={seconds}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_ids() {
        assert!(MeetingId::new("").is_err());
        assert!(MeetingId::new("a b").is_err());
        assert!(MeetingId::new("x".repeat(65)).is_err());
        assert!(MeetingId::new("01J-abc_9").is_ok());
    }

    #[test]
    fn builds_play_link() {
        let id = MeetingId::new("m1").unwrap();
        assert_eq!(id.play_link(42), "followgrid://play/m1?t=42");
    }
}
