//! Model installs through the daemon. A fake transport serves bytes whose digest the test
//! computes, a test key signs the catalog and a mock loader stands in for the speech and
//! embedding runtimes, so no real model is fetched or loaded.

use crate::error::DaemonError;
use crate::event_loop::EventHub;
use crate::models::{ModelLoader, ModelService, ModelSetup, ram_to_gb};
use crate::testutil::{harness, wait_for};
use ed25519_dalek::{Signer, SigningKey};
use followgrid_ai::models::PRODUCTION_KEY_ID;
use followgrid_ai::{
    Catalog, CatalogEntry, CatalogFile, Family, MockEmbeddingProvider, MockSttProvider,
    TrustAnchor, TrustedKey, VerifiedModel,
};
use followgrid_domain::{
    DomainError, EmbeddingProvider, HttpResponse, NetworkTransport, Result, SttProvider, hex_lower,
};
use followgrid_protocol::{Command, CommandReply, Event, ModelDto, ModelStateDto};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const WEIGHTS: &[u8] = b"0123456789abcdef";

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[9u8; 32])
}

fn url(id: &str) -> String {
    format!("https://models.test/{id}/weights.bin")
}

fn entry(id: &str, family: Family) -> CatalogEntry {
    let mut entry = CatalogEntry {
        id: id.into(),
        family,
        name: id.into(),
        version: "v1".into(),
        min_ram_gb: 1,
        license: "MIT".into(),
        notice: String::new(),
        files: vec![CatalogFile {
            name: "weights.bin".into(),
            size: WEIGHTS.len() as u64,
            sha256: hex_lower(&Sha256::digest(WEIGHTS)),
            url: url(id),
        }],
        signature: String::new(),
    };
    let signature = signing_key().sign(&entry.manifest().signing_payload());
    entry.signature = hex_lower(&signature.to_bytes());
    entry
}

/// Serves each model in 4-byte chunks. While the gate is closed it holds the transfer after
/// every chunk, so a test can act on an install that is still running.
struct Fake {
    bodies: HashMap<String, Vec<u8>>,
    open: AtomicBool,
    /// Chunks handed to the installer so far.
    sent: AtomicUsize,
    starts: Mutex<Vec<u64>>,
}

impl Fake {
    fn new(gated: bool) -> Arc<Self> {
        let bodies = ["test-stt", "test-emb"]
            .into_iter()
            .map(|id| (url(id), WEIGHTS.to_vec()))
            .collect();
        Arc::new(Self {
            bodies,
            open: AtomicBool::new(!gated),
            sent: AtomicUsize::new(0),
            starts: Mutex::new(Vec::new()),
        })
    }

    fn open(&self) {
        self.open.store(true, Ordering::Relaxed);
    }

    /// Waits until the first chunk is in the installer's hands, which holds a gated install.
    fn wait_for_first_chunk(&self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.sent.load(Ordering::Relaxed) == 0 {
            assert!(Instant::now() < deadline, "no chunk was served");
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn starts(&self) -> Vec<u64> {
        self.starts.lock().unwrap().clone()
    }
}

impl NetworkTransport for Fake {
    fn post_json(
        &self,
        _url: &str,
        _headers: &[(String, String)],
        _body: &str,
    ) -> Result<HttpResponse> {
        Err(DomainError::Network("not served".to_owned()))
    }

    fn download(
        &self,
        url: &str,
        start: u64,
        sink: &mut dyn FnMut(u64, &[u8]) -> Result<()>,
    ) -> Result<u16> {
        self.starts.lock().unwrap().push(start);
        let Some(body) = self.bodies.get(url) else {
            return Ok(404);
        };
        let from = start as usize;
        for (i, chunk) in body[from..].chunks(4).enumerate() {
            sink((from + i * 4) as u64, chunk)?;
            self.sent.fetch_add(1, Ordering::Relaxed);
            let deadline = Instant::now() + Duration::from_secs(5);
            while !self.open.load(Ordering::Relaxed) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(if start > 0 { 206 } else { 200 })
    }
}

struct MockLoader;

impl ModelLoader for MockLoader {
    fn stt(&self, _model: VerifiedModel) -> Option<Arc<dyn SttProvider>> {
        Some(Arc::new(MockSttProvider::new("installed")))
    }

    fn embedder(&self, _model: &VerifiedModel) -> Option<Arc<dyn EmbeddingProvider>> {
        Some(Arc::new(MockEmbeddingProvider::new(16).unwrap()))
    }
}

/// A runtime that cannot load what was installed.
struct FailingLoader;

impl ModelLoader for FailingLoader {
    fn stt(&self, _model: VerifiedModel) -> Option<Arc<dyn SttProvider>> {
        None
    }

    fn embedder(&self, _model: &VerifiedModel) -> Option<Arc<dyn EmbeddingProvider>> {
        None
    }
}

fn setup(dir: &TempDir) -> ModelSetup {
    ModelSetup {
        catalog: Catalog {
            entries: vec![
                entry("test-stt", Family::Stt),
                entry("test-emb", Family::Embeddings),
            ],
        },
        anchor: TrustAnchor::with_keys(vec![TrustedKey {
            id: PRODUCTION_KEY_ID.into(),
            public_key: signing_key().verifying_key().to_bytes(),
            expires_at: None,
        }]),
        dir: dir.path().join("models"),
        loader: Arc::new(MockLoader),
        ram_gb: None,
    }
}

fn service(gated: bool) -> (TempDir, Arc<Fake>, Arc<ModelService>, Receiver<Event>) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(gated);
    let hub = EventHub::new();
    let rx = hub.subscribe();
    let service = ModelService::new(setup(&dir), fake.clone(), hub, None, None);
    (dir, fake, service, rx)
}

fn installed(event: &Event) -> Option<()> {
    matches!(
        event,
        Event::ModelProgress {
            state: ModelStateDto::Installed,
            ..
        }
    )
    .then_some(())
}

fn cancelled(event: &Event) -> Option<u64> {
    match event {
        Event::ModelProgress {
            state: ModelStateDto::Cancelled,
            done,
            ..
        } => Some(*done),
        _ => None,
    }
}

fn model<'a>(models: &'a [ModelDto], id: &str) -> &'a ModelDto {
    models.iter().find(|m| m.id == id).unwrap()
}

/// The ids flagged as recommended on a machine with `ram_gb`, for a catalog that adds three
/// speech models (8, 8 and 16 GB) to the speech and embedding entries of 1 GB each.
fn recommended_on(ram_gb: Option<u32>) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let mut setup = setup(&dir);
    for (id, ram) in [("stt-8", 8), ("stt-8b", 8), ("stt-16", 16)] {
        let mut stt = entry(id, Family::Stt);
        stt.min_ram_gb = ram;
        setup.catalog.entries.push(stt);
    }
    setup.ram_gb = ram_gb;
    let service = ModelService::new(setup, Fake::new(false), EventHub::new(), None, None);
    let listed = service.list();
    listed
        .into_iter()
        .filter(|m| m.recommended)
        .map(|m| m.id)
        .collect()
}

#[test]
fn each_family_recommends_its_largest_model_the_memory_allows() {
    assert_eq!(recommended_on(Some(16)), ["test-emb", "stt-16"]);
    assert_eq!(recommended_on(Some(64)), ["test-emb", "stt-16"]);
    // The first listed wins when two models need the same memory.
    assert_eq!(recommended_on(Some(8)), ["test-emb", "stt-8"]);
    assert_eq!(recommended_on(Some(4)), ["test-stt", "test-emb"]);
}

#[test]
fn a_language_model_is_listed_only_once_downloaded_and_never_recommended_or_installed() {
    let dir = tempfile::tempdir().unwrap();
    let mut setup = setup(&dir);
    setup.catalog.entries.push(entry("llm", Family::Llm));
    setup.ram_gb = Some(64);
    let llm_dir = setup.dir.join("llm");
    let service = ModelService::new(setup, Fake::new(false), EventHub::new(), None, None);
    assert!(service.list().iter().all(|m| m.id != "llm"));
    assert!(matches!(
        service.install("llm"),
        Err(DaemonError::InvalidArgument { field: "id", .. })
    ));

    // One downloaded by an earlier version stays listed, so it can be deleted.
    std::fs::create_dir_all(&llm_dir).unwrap();
    let listed = service.list();
    let llm = model(&listed, "llm");
    assert!(llm.installed && !llm.recommended && !llm.load_failed);
}

/// Counts the loads of each family.
#[derive(Default)]
struct CountingLoader {
    stt: AtomicUsize,
    embedder: AtomicUsize,
}

impl ModelLoader for CountingLoader {
    fn stt(&self, model: VerifiedModel) -> Option<Arc<dyn SttProvider>> {
        self.stt.fetch_add(1, Ordering::SeqCst);
        MockLoader.stt(model)
    }

    fn embedder(&self, model: &VerifiedModel) -> Option<Arc<dyn EmbeddingProvider>> {
        self.embedder.fetch_add(1, Ordering::SeqCst);
        MockLoader.embedder(model)
    }
}

#[test]
fn the_speech_model_loads_for_each_use_and_the_embedder_is_kept_between_uses() {
    let dir = tempfile::tempdir().unwrap();
    let mut setup = setup(&dir);
    let loader = Arc::new(CountingLoader::default());
    setup.loader = loader.clone();
    let hub = EventHub::new();
    let rx = hub.subscribe();
    let service = ModelService::new(setup, Fake::new(false), hub, None, None);
    let loads = || {
        (
            loader.stt.load(Ordering::SeqCst),
            loader.embedder.load(Ordering::SeqCst),
        )
    };
    // Nothing is installed, so nothing loads.
    assert!(service.stt().is_none() && service.embedder().is_none());
    assert!(!service.stt_installed());

    service.install("test-stt").unwrap();
    wait_for(&rx, installed);
    service.install("test-emb").unwrap();
    wait_for(&rx, installed);
    // Each install loads its model once to check it, and keeps nothing.
    assert_eq!(loads(), (1, 1));
    assert!(service.stt_installed());

    assert!(service.stt().is_some() && service.stt().is_some());
    assert!(service.embedder().is_some() && service.embedder().is_some());
    assert_eq!(loads(), (3, 2));

    service.delete("test-emb").unwrap();
    assert!(service.embedder().is_none());
}

#[test]
fn nothing_is_recommended_when_the_memory_is_unknown_or_too_small() {
    assert!(recommended_on(None).is_empty());
    assert!(recommended_on(Some(0)).is_empty());
}

#[test]
fn the_memory_is_rounded_to_the_nearest_whole_gb() {
    let gib = 1u64 << 30;
    assert_eq!(ram_to_gb(16 * gib), 16);
    // A 16 GB machine that reports a little less still counts as 16.
    assert_eq!(ram_to_gb(16 * gib - gib / 4), 16);
    assert_eq!(ram_to_gb(8 * gib + gib / 4), 8);
    assert_eq!(ram_to_gb(u64::MAX), u32::MAX);
}

#[test]
fn an_installed_model_that_does_not_load_is_listed_as_failed() {
    let dir = tempfile::tempdir().unwrap();
    let mut setup = setup(&dir);
    setup.loader = Arc::new(FailingLoader);
    let hub = EventHub::new();
    let rx = hub.subscribe();
    let service = ModelService::new(setup, Fake::new(false), hub, None, None);
    assert!(!model(&service.list(), "test-stt").load_failed);

    service.install("test-stt").unwrap();
    wait_for(&rx, installed);
    let listed = service.list();
    assert!(model(&listed, "test-stt").installed && model(&listed, "test-stt").load_failed);
    // The other family has nothing installed, so nothing failed there.
    assert!(!model(&listed, "test-emb").load_failed);
}

#[test]
fn an_installed_model_that_loads_is_not_failed() {
    let (_dir, _fake, service, rx) = service(false);
    service.install("test-stt").unwrap();
    wait_for(&rx, installed);
    assert!(!model(&service.list(), "test-stt").load_failed);
}

#[test]
fn an_install_loads_the_provider_and_a_delete_unloads_it_without_a_restart() {
    let (dir, _fake, service, rx) = service(false);
    assert!(service.stt().is_none() && service.embedder().is_none());

    service.install("test-stt").unwrap();
    wait_for(&rx, installed);
    assert!(service.stt().is_some());
    assert!(service.embedder().is_none());
    assert!(dir.path().join("models/test-stt/manifest.sig").is_file());

    service.delete("test-stt").unwrap();
    assert!(service.stt().is_none());
    assert!(!dir.path().join("models/test-stt").exists());
}

#[test]
fn a_second_install_and_a_delete_are_refused_while_one_runs() {
    let (_dir, fake, service, rx) = service(true);
    service.install("test-stt").unwrap();
    fake.wait_for_first_chunk();

    assert!(matches!(
        service.install("test-emb"),
        Err(DaemonError::InvalidArgument { field: "id", .. })
    ));
    assert!(matches!(
        service.delete("test-stt"),
        Err(DaemonError::InvalidArgument { field: "id", .. })
    ));
    let listed = service.list();
    assert!(model(&listed, "test-stt").installing);
    assert!(!model(&listed, "test-emb").installing);

    fake.open();
    wait_for(&rx, installed);
    // The next install can start as soon as the last event of the previous one is out.
    service.install("test-emb").unwrap();
    wait_for(&rx, installed);
    assert!(service.embedder().is_some());
}

#[test]
fn a_cancel_keeps_the_partial_file_and_a_new_install_resumes_it() {
    let (_dir, fake, service, rx) = service(true);
    service.install("test-stt").unwrap();
    fake.wait_for_first_chunk();

    service.cancel("test-stt").unwrap();
    fake.open();
    let kept = wait_for(&rx, cancelled);
    assert!(kept > 0 && kept < WEIGHTS.len() as u64);

    let listed = service.list();
    let stt = model(&listed, "test-stt");
    assert!(!stt.installed && !stt.installing);
    assert_eq!(stt.downloaded_bytes, kept);
    assert!(service.stt().is_none());

    service.install("test-stt").unwrap();
    wait_for(&rx, installed);
    assert_eq!(fake.starts().last().copied(), Some(kept));
    assert!(service.stt().is_some());
}

#[test]
fn an_unknown_id_is_not_found_and_starts_nothing() {
    let (_dir, fake, service, _rx) = service(false);
    for result in [
        service.install("nope"),
        service.cancel("nope"),
        service.delete("nope"),
    ] {
        assert!(matches!(
            result,
            Err(DaemonError::NotFound {
                entity: "model",
                ..
            })
        ));
    }
    assert!(fake.starts().is_empty());
}

#[test]
fn an_install_works_under_local_strict_and_its_events_carry_no_url_or_path() {
    let dir = tempfile::tempdir().unwrap();
    let setup = setup(&dir);
    let models_dir = setup.dir.display().to_string();
    let fake = Fake::new(false);
    let transport = fake.clone();
    let h = harness(true, move |a| {
        a.models = setup;
        a.transport = transport;
    });
    let list = || match h.handle.dispatch(Command::ModelsList).unwrap() {
        CommandReply::Models(models) => models,
        other => panic!("unexpected reply: {other:?}"),
    };
    assert!(list().iter().all(|m| !m.installed && !m.installing));

    let rx = h.handle.subscribe();
    h.handle
        .dispatch(Command::ModelInstall {
            id: "test-stt".into(),
        })
        .unwrap();
    let mut seen = Vec::new();
    wait_for(&rx, |event| {
        if matches!(event, Event::ModelProgress { .. }) {
            seen.push(format!("{event:?}"));
        }
        installed(event)
    });

    assert!(!seen.is_empty());
    assert!(
        seen.iter()
            .all(|e| !e.contains("https://") && !e.contains(&models_dir))
    );
    let listed = list();
    assert!(model(&listed, "test-stt").installed);
    assert!(!model(&listed, "test-emb").installed);
    assert_eq!(model(&listed, "test-stt").size_bytes, WEIGHTS.len() as u64);
}
