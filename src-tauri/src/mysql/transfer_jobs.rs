use super::{Session, State, BUSY};
use serde::Serialize;
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{watch, Notify};

pub(super) const CANCELLED: &str = "Se canceló la transferencia. Si la restauración creó una base, revisa los cambios ya confirmados en ese destino.";

#[derive(Copy, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Selecting,
    Preparing,
    Exporting,
    Importing,
    BackingUp,
    CreatingTables,
    RestoringData,
    RestoringObjects,
    Finalizing,
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}

impl Phase {
    fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }

    fn cancellable(self) -> bool {
        !matches!(self, Self::Finalizing | Self::Cancelling) && !self.terminal()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferStatus {
    operation_id: String,
    phase: Phase,
    rows: String,
    cancellable: bool,
}

struct Progress {
    phase: Phase,
    rows: u64,
}

pub(super) struct Job {
    id: String,
    progress: Mutex<Progress>,
    pub(super) cancelled: Notify,
    done: watch::Sender<Option<bool>>,
}

impl Job {
    fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            progress: Mutex::new(Progress {
                phase: Phase::Selecting,
                rows: 0,
            }),
            cancelled: Notify::new(),
            done: watch::channel(None).0,
        }
    }

    fn status(&self) -> TransferStatus {
        let progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        TransferStatus {
            operation_id: self.id.clone(),
            phase: progress.phase,
            rows: progress.rows.to_string(),
            cancellable: progress.phase.cancellable(),
        }
    }

    pub(super) fn start(&self) -> Result<(), String> {
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if progress.phase == Phase::Cancelled {
            return Err(CANCELLED.into());
        }
        if progress.phase != Phase::Selecting {
            return Err("La transferencia ya comenzó.".into());
        }
        progress.phase = Phase::Preparing;
        Ok(())
    }

    pub(super) fn checkpoint(&self) -> Result<(), String> {
        let phase = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .phase;
        if matches!(phase, Phase::Cancelling | Phase::Cancelled) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    pub(super) fn phase(&self, phase: Phase) -> Result<(), String> {
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if matches!(progress.phase, Phase::Cancelling | Phase::Cancelled) {
            return Err(CANCELLED.into());
        }
        if progress.phase.terminal() {
            return Err("La transferencia ya terminó.".into());
        }
        progress.phase = phase;
        Ok(())
    }

    pub(super) fn rows(&self, rows: u64) {
        self.progress
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .rows = rows;
    }

    fn cancel(&self) {
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if progress.phase == Phase::Selecting {
            progress.phase = Phase::Cancelled;
            self.done.send_replace(Some(true));
        } else if progress.phase.cancellable() {
            progress.phase = Phase::Cancelling;
            self.cancelled.notify_one();
        }
    }

    pub(super) fn finish(&self, phase: Phase, confirmed: bool) {
        self.progress
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .phase = phase;
        self.done.send_replace(Some(confirmed));
    }

    pub(super) async fn cancel_and_wait(&self) -> Result<(), String> {
        let mut completed = self.done.subscribe();
        self.cancel();
        let confirmed =
            tokio::time::timeout(Duration::from_secs(12), completed.wait_for(Option::is_some))
                .await
                .ok()
                .and_then(Result::ok)
                .is_some_and(|value| *value == Some(true));
        if confirmed {
            Ok(())
        } else {
            Err("No se confirmó que la transferencia haya terminado. Espera su resultado y vuelve a cerrar.".into())
        }
    }
}

#[derive(Default)]
pub(super) struct Jobs {
    active: Option<Arc<Job>>,
    used: HashSet<String>,
}

impl Jobs {
    pub(super) fn get(&self, id: &str) -> Option<Arc<Job>> {
        self.active.as_ref().filter(|job| job.id == id).cloned()
    }
    pub(super) fn running(&self) -> Option<Arc<Job>> {
        self.active
            .as_ref()
            .filter(|job| !job.status().phase.terminal())
            .cloned()
    }

    pub(super) fn reserve(&mut self, id: &str) -> Result<Arc<Job>, String> {
        if id.is_empty()
            || id.len() > 100
            || !id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
        {
            return Err("Identificador de transferencia inválido.".into());
        }
        if self.running().is_some() {
            return Err(BUSY.into());
        }
        if !self.used.insert(id.to_owned()) {
            return Err("Ese identificador ya se usó en una transferencia.".into());
        }
        let job = Arc::new(Job::new(id));
        self.active = Some(job.clone());
        Ok(job)
    }
}

/// Holds the selection phase while the native file picker is open.
pub struct TransferReservation(Arc<Job>);

impl Drop for TransferReservation {
    fn drop(&mut self) {
        let mut progress = self
            .0
            .progress
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if progress.phase == Phase::Selecting {
            progress.phase = Phase::Cancelled;
            self.0.done.send_replace(Some(true));
        }
    }
}

impl Session {
    pub(super) fn transfer_jobs(&self) -> std::sync::MutexGuard<'_, Jobs> {
        self.transfers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

impl State {
    pub async fn reserve_transfer(
        &self,
        id: &str,
        operation_id: &str,
    ) -> Result<TransferReservation, String> {
        let session = self.session(id).await?;
        let mut jobs = session.transfer_jobs();
        session.ensure_open()?;
        Ok(TransferReservation(jobs.reserve(operation_id)?))
    }

    pub async fn transfer_status(
        &self,
        id: &str,
        operation_id: &str,
    ) -> Result<Option<TransferStatus>, String> {
        let session = self.session(id).await?;
        let status = session
            .transfer_jobs()
            .get(operation_id)
            .map(|job| job.status());
        Ok(status)
    }

    pub async fn cancel_transfer(&self, id: &str, operation_id: &str) -> Result<(), String> {
        let session = self.session(id).await?;
        if let Some(job) = session.transfer_jobs().get(operation_id) {
            job.cancel();
        }
        Ok(())
    }
}
