//! Erreurs typées du domaine.

use thiserror::Error;

/// Erreur commune aux entités et aux traits injectables.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("identifiant invalide : {0}")]
    InvalidId(String),
    #[error("transition d'action interdite : {from} -> {to}")]
    InvalidTransition {
        from: &'static str,
        to: &'static str,
    },
    #[error("l'approbation d'une action requiert l'interface desktop (source : {0})")]
    ApprovalNotAllowed(&'static str),
    #[error("valeur invalide pour {field} : {value}")]
    InvalidValue { field: &'static str, value: String },
    #[error("erreur de stockage : {0}")]
    Storage(String),
    #[error("erreur réseau : {0}")]
    Network(String),
    #[error("erreur de fournisseur : {0}")]
    Provider(String),
    #[error("mode Local Strict actif : sortie réseau refusée")]
    LocalStrictViolation,
}

/// Résultat standard du domaine.
pub type Result<T> = std::result::Result<T, DomainError>;
