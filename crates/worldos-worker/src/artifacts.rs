use crate::error::WorkerError;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use worldos_domain::SimulationResult;

/// Storage abstraction for large simulation run artifacts (manifests, tick telemetry, snapshots).
/// Milestone 1 uses `LocalFsArtifactStore`; Stage 2+ swaps in S3/MinIO behind this exact trait.
pub trait ArtifactStore: Send + Sync {
    fn write_run_bundle(
        &self,
        tenant_id: Uuid,
        run_id: Uuid,
        result: &SimulationResult,
    ) -> Result<String, WorkerError>;

    fn read_run_bundle(
        &self,
        tenant_id: Uuid,
        run_id: Uuid,
    ) -> Result<SimulationResult, WorkerError>;
}

#[derive(Debug, Clone)]
pub struct LocalFsArtifactStore {
    root_dir: PathBuf,
}

impl LocalFsArtifactStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
        }
    }

    fn bundle_path(&self, tenant_id: Uuid, run_id: Uuid) -> PathBuf {
        self.root_dir
            .join(tenant_id.to_string())
            .join(format!("run_{run_id}.json"))
    }
}

impl ArtifactStore for LocalFsArtifactStore {
    fn write_run_bundle(
        &self,
        tenant_id: Uuid,
        run_id: Uuid,
        result: &SimulationResult,
    ) -> Result<String, WorkerError> {
        let path = self.bundle_path(tenant_id, run_id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(result)?;
        std::fs::write(&path, bytes)?;
        Ok(format!("file://{}", path.display()))
    }

    fn read_run_bundle(
        &self,
        tenant_id: Uuid,
        run_id: Uuid,
    ) -> Result<SimulationResult, WorkerError> {
        let path = self.bundle_path(tenant_id, run_id);
        let bytes = std::fs::read(&path)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}
