//! Profil IA : traitement local, ou clé personnelle (BYOK) sur un point d'accès compatible OpenAI.

use crate::error::{DomainError, Result};

const MAX_URL_BYTES: usize = 2048;
const MAX_MODEL_BYTES: usize = 200;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AiProfile {
    #[default]
    Local,
    Byok,
}

impl AiProfile {
    #[must_use]
    pub fn to_db_string(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Byok => "byok",
        }
    }

    pub fn from_db_string(raw: &str) -> Result<Self> {
        match raw {
            "local" => Ok(Self::Local),
            "byok" => Ok(Self::Byok),
            other => Err(DomainError::InvalidValue {
                field: "ai_profile",
                value: other.to_owned(),
            }),
        }
    }
}

/// Les messages d'erreur ne reprennent jamais la valeur saisie : une URL peut porter des identifiants.
fn invalid(field: &'static str, reason: &str) -> DomainError {
    DomainError::InvalidValue {
        field,
        value: reason.to_owned(),
    }
}

/// Racine de l'API : `https`, ou `http` pour une machine locale seulement.
/// Renvoie l'URL sans barre finale.
pub fn validate_base_url(raw: &str) -> Result<String> {
    let url = raw.trim();
    if url.is_empty() || url.len() > MAX_URL_BYTES {
        return Err(invalid("base_url", "vide ou trop longue"));
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid("base_url", "espaces ou caractères de contrôle"));
    }
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| invalid("base_url", "schéma requis"))?;
    if rest.contains(['?', '#']) {
        return Err(invalid("base_url", "ni paramètres ni fragment"));
    }
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.contains('@') {
        return Err(invalid("base_url", "pas d'identifiants dans l'URL"));
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        return Err(invalid("base_url", "hôte requis"));
    }
    match scheme {
        "https" => {}
        "http" if matches!(host, "localhost" | "127.0.0.1" | "::1") => {}
        _ => return Err(invalid("base_url", "https requis (http : machine locale)")),
    }
    Ok(url.trim_end_matches('/').to_owned())
}

pub fn validate_model(raw: &str) -> Result<String> {
    let model = raw.trim();
    if model.is_empty() || model.len() > MAX_MODEL_BYTES {
        return Err(invalid("model", "vide ou trop long"));
    }
    Ok(model.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_db_round_trip_and_default() {
        assert_eq!(AiProfile::default(), AiProfile::Local);
        for p in [AiProfile::Local, AiProfile::Byok] {
            assert_eq!(AiProfile::from_db_string(p.to_db_string()).unwrap(), p);
        }
        assert!(AiProfile::from_db_string("cloud").is_err());
    }

    #[test]
    fn base_url_accepts_https_and_loopback_http() {
        assert_eq!(
            validate_base_url(" https://api.example.com/v1/ ").unwrap(),
            "https://api.example.com/v1"
        );
        for ok in [
            "http://localhost:11434/v1",
            "http://127.0.0.1/v1",
            "http://[::1]:8080/v1",
        ] {
            assert!(validate_base_url(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn base_url_rejects_unsafe_forms() {
        let too_long = format!("https://h/{}", "a".repeat(MAX_URL_BYTES));
        for bad in [
            "",
            "api.example.com/v1",
            "http://api.example.com/v1",
            "ftp://api.example.com",
            "https://user:pw@api.example.com/v1",
            "https://api.example.com/v1?key=1",
            "https://api.example.com/v1#frag",
            "https:///v1",
            "https://api example.com",
            &too_long,
        ] {
            assert!(validate_base_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn base_url_error_never_echoes_credentials() {
        let err = validate_base_url("https://user:hunter2@api.example.com").unwrap_err();
        assert!(!err.to_string().contains("hunter2"));
    }

    #[test]
    fn model_is_trimmed_and_bounded() {
        assert_eq!(validate_model("  gpt-x ").unwrap(), "gpt-x");
        assert!(validate_model("  ").is_err());
        assert!(validate_model(&"m".repeat(MAX_MODEL_BYTES + 1)).is_err());
    }
}
