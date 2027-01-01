//! Traits neutres et injectables (ports). Aucun détail d'implémentation (OS, DB, réseau).

use crate::error::Result;
use crate::ids::MeetingId;
use crate::meeting::{AudioSource, TranscriptSegment};
use crate::retention::RetentionPolicy;
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Stratégie d'ouverture de la base : fournit les instructions SQL à exécuter
/// juste après l'ouverture d'une connexion (par exemple une clé de chiffrement).
pub trait DbOpener: Send + Sync {
    fn init_statements(&self, path: &Path) -> Result<Vec<String>>;
    /// Libellé du mode de stockage (`standard`, …), utilisé par les diagnostics.
    fn storage_mode(&self) -> &'static str;
}

/// Chiffrement des blobs audio. `aad` est lié au chiffré (par exemple le hash).
pub trait BlobCipher: Send + Sync {
    fn encrypt(&self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>>;
    fn decrypt(&self, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>>;
    /// `true` si les blobs sont réellement chiffrés.
    fn is_encrypting(&self) -> bool;
}

/// Stockage adressé par contenu. Le hash est le SHA-256 hexadécimal du contenu en clair.
pub trait BlobStore: Send + Sync {
    fn put(&self, data: &[u8]) -> Result<String>;
    fn get(&self, hash: &str) -> Result<Vec<u8>>;
    fn exists(&self, hash: &str) -> bool;
    fn delete(&self, hash: &str) -> Result<()>;
}

/// Transport de synchronisation (enveloppes opaques, idempotentes).
pub trait SyncTransport: Send + Sync {
    fn push(&self, idempotency_key: &str, envelope_json: &str) -> Result<()>;
}

pub trait PolicyProvider: Send + Sync {
    fn retention_policy(&self) -> RetentionPolicy;
    /// `true` si le mode Local Strict est exigé.
    fn local_strict(&self) -> bool;
}

/// Requête de transcription d'un bloc PCM mono 16 kHz.
pub struct SttRequest<'a> {
    pub meeting_id: &'a MeetingId,
    pub source: AudioSource,
    pub offset_ms: i64,
    pub samples: &'a [f32],
}

pub trait SttProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>>;
}

/// Pull source of one channel's 16 kHz mono samples, addressed by absolute sample index.
pub trait SampleReader {
    /// Up to `max` samples from `start`; empty at or past the end.
    fn read(&mut self, start: u64, max: usize) -> Result<Vec<f32>>;
}

/// A stretch of one channel cut at pauses, with its absolute start sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub start_sample: u64,
    pub samples: Vec<f32>,
}

/// Cuts one channel into chunks at its pauses without ever holding the whole channel.
pub trait Chunker: Send + Sync {
    /// Streams the channel from sample `from`, calling `emit` for each chunk in order, until
    /// the channel ends or `emit` breaks.
    fn run(
        &self,
        reader: &mut dyn SampleReader,
        from: u64,
        emit: &mut dyn FnMut(Chunk) -> Result<ControlFlow<()>>,
    ) -> Result<()>;
}

pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &'static str;
    /// One exchange: `system` holds the instructions, `user` the data they apply to.
    fn complete(&self, system: &str, user: &str) -> Result<String>;
}

/// Turns text into vectors. A provider runs on the machine and never sends text anywhere, and an
/// error it returns never contains the text it was given: passages are meeting content.
pub trait EmbeddingProvider: Send + Sync {
    /// Names the model: stored with every vector, so vectors of another model are never compared.
    fn model(&self) -> &str;
    fn dimensions(&self) -> usize;
    /// The vector of a passage to be searched.
    fn embed(&self, text: &str) -> Result<Vec<f32>>;
    /// The vector of a search query; models that treat queries and passages differently
    /// override it.
    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(text)
    }
    /// The cosine similarity from which a passage counts as close to a query for this model.
    fn min_similarity(&self) -> f32 {
        0.0
    }
}

pub trait Clock: Send + Sync {
    /// Millisecondes depuis l'epoch Unix.
    fn now_ms(&self) -> i64;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Seul point de sortie réseau du cœur ; le routeur Local Strict l'enveloppe.
pub trait NetworkTransport: Send + Sync {
    fn post_json(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<HttpResponse>;

    /// POST d'un corps brut (envoi de fichier) ; les en-têtes portent son type de contenu.
    /// Un transport qui ne le surcharge pas refuse : envelopper un transport ne peut donc
    /// jamais contourner un garde-fou par oubli.
    fn post_bytes(
        &self,
        _url: &str,
        _headers: &[(String, String)],
        _body: &[u8],
    ) -> Result<HttpResponse> {
        Err(crate::error::DomainError::Network(
            "this transport cannot send raw bodies".to_owned(),
        ))
    }

    /// GET sans corps. Refuse par défaut, pour la même raison que `post_bytes`.
    fn get(&self, _url: &str, _headers: &[(String, String)]) -> Result<HttpResponse> {
        Err(crate::error::DomainError::Network(
            "this transport cannot send GET requests".to_owned(),
        ))
    }

    /// GET en flux d'un gros fichier, à partir de l'octet `start` (en-tête `Range`).
    /// `sink` reçoit chaque morceau avec le décalage de son premier octet dans le fichier :
    /// un serveur qui ignore `Range` répond 200 et le décalage repart de 0. Renvoie le statut
    /// HTTP ; `sink` n'est appelé que pour un statut 200 ou 206. Refuse par défaut, pour la
    /// même raison que `post_bytes`.
    fn download(
        &self,
        _url: &str,
        _start: u64,
        _sink: &mut dyn FnMut(u64, &[u8]) -> Result<()>,
    ) -> Result<u16> {
        Err(crate::error::DomainError::Network(
            "this transport cannot download files".to_owned(),
        ))
    }
}

/// Chiffrement neutre : renvoie les données telles quelles.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopBlobCipher;

impl BlobCipher for NoopBlobCipher {
    fn encrypt(&self, plaintext: &[u8], _aad: &[u8]) -> Result<Vec<u8>> {
        Ok(plaintext.to_vec())
    }

    fn decrypt(&self, ciphertext: &[u8], _aad: &[u8]) -> Result<Vec<u8>> {
        Ok(ciphertext.to_vec())
    }

    fn is_encrypting(&self) -> bool {
        false
    }
}

/// Horloge système.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_cipher_is_identity() {
        let c = NoopBlobCipher;
        let enc = c.encrypt(b"abc", b"aad").unwrap();
        assert_eq!(c.decrypt(&enc, b"aad").unwrap(), b"abc");
        assert!(!c.is_encrypting());
    }

    #[test]
    fn system_clock_is_positive() {
        assert!(SystemClock.now_ms() > 1_600_000_000_000);
    }
}
