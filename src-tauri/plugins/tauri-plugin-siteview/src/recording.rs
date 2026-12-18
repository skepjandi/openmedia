//! Pure policy for a future native page recorder. This module does not capture or encode frames.

use std::{path::PathBuf, time::Duration};

pub const MAX_RECORDING_DURATION: Duration = Duration::from_secs(30 * 60);
pub const MAX_RECORDING_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingStopReason {
    User,
    DurationLimit,
    SizeLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingSummary {
    pub path: PathBuf,
    pub elapsed: Duration,
    pub bytes: u64,
    pub reason: RecordingStopReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    Incognito,
    AlreadyRecording,
    SequenceExhausted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordingError {
    NotRecording,
    ClockWentBackwards,
    ChunkTooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkDecision {
    Write { path: PathBuf },
    Stopped(RecordingSummary),
}

#[derive(Debug)]
struct ActiveRecording {
    path: PathBuf,
    started_at: Duration,
    written_bytes: u64,
}

/// Single-recorder policy state. The adapter checks each chunk before writing it and calls
/// `chunk_written` only after that exact chunk was written successfully.
#[derive(Debug, Default)]
pub struct RecordingSession {
    active: Option<ActiveRecording>,
    next_sequence: u64,
}

impl RecordingSession {
    /// Select a safe generated path under `<app_data_dir>/recordings/`; does not create the file.
    pub fn start(
        &mut self,
        incognito: bool,
        app_data_dir: PathBuf,
        now: Duration,
    ) -> Result<PathBuf, StartError> {
        if incognito {
            return Err(StartError::Incognito);
        }
        if self.active.is_some() {
            return Err(StartError::AlreadyRecording);
        }
        let sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(StartError::SequenceExhausted)?;
        let path = app_data_dir.join("recordings").join(format!(
            "openmedia-page-{}-{sequence:06}.mp4",
            uuid::Uuid::new_v4()
        ));
        self.next_sequence = sequence;
        self.active = Some(ActiveRecording {
            path: path.clone(),
            started_at: now,
            written_bytes: 0,
        });
        Ok(path)
    }

    /// Checks time and size limits before the adapter writes a chunk.
    pub fn permit_chunk(
        &mut self,
        now: Duration,
        bytes: u64,
    ) -> Result<ChunkDecision, RecordingError> {
        let active = self.active.as_ref().ok_or(RecordingError::NotRecording)?;
        let elapsed = now
            .checked_sub(active.started_at)
            .ok_or(RecordingError::ClockWentBackwards)?;
        if elapsed >= MAX_RECORDING_DURATION {
            return Ok(ChunkDecision::Stopped(
                self.take_active(RecordingStopReason::DurationLimit, now)?,
            ));
        }
        let remaining = MAX_RECORDING_BYTES - active.written_bytes;
        if bytes > remaining {
            return Ok(ChunkDecision::Stopped(
                self.take_active(RecordingStopReason::SizeLimit, now)?,
            ));
        }
        Ok(ChunkDecision::Write {
            path: active.path.clone(),
        })
    }

    /// Stops on the duration ceiling even if the native stream produced no recent frame.
    pub fn check_duration(
        &mut self,
        now: Duration,
    ) -> Result<Option<RecordingSummary>, RecordingError> {
        let active = self.active.as_ref().ok_or(RecordingError::NotRecording)?;
        let elapsed = now
            .checked_sub(active.started_at)
            .ok_or(RecordingError::ClockWentBackwards)?;
        if elapsed >= MAX_RECORDING_DURATION {
            return self
                .take_active(RecordingStopReason::DurationLimit, now)
                .map(Some);
        }
        Ok(None)
    }

    /// Accounts for a chunk after the adapter has written it successfully.
    pub fn chunk_written(
        &mut self,
        now: Duration,
        bytes: u64,
    ) -> Result<Option<RecordingSummary>, RecordingError> {
        let active = self.active.as_mut().ok_or(RecordingError::NotRecording)?;
        let elapsed = now
            .checked_sub(active.started_at)
            .ok_or(RecordingError::ClockWentBackwards)?;
        if bytes > MAX_RECORDING_BYTES - active.written_bytes {
            return Err(RecordingError::ChunkTooLarge);
        }
        active.written_bytes += bytes;
        if elapsed >= MAX_RECORDING_DURATION {
            return Ok(Some(
                self.take_active(RecordingStopReason::DurationLimit, now)?,
            ));
        }
        if active.written_bytes == MAX_RECORDING_BYTES {
            return Ok(Some(self.take_active(RecordingStopReason::SizeLimit, now)?));
        }
        Ok(None)
    }

    pub fn stop(&mut self, now: Duration) -> Result<RecordingSummary, RecordingError> {
        let active = self.active.as_ref().ok_or(RecordingError::NotRecording)?;
        if now < active.started_at {
            return Err(RecordingError::ClockWentBackwards);
        }
        self.take_active(RecordingStopReason::User, now)
    }

    pub fn is_recording(&self) -> bool {
        self.active.is_some()
    }

    fn take_active(
        &mut self,
        reason: RecordingStopReason,
        now: Duration,
    ) -> Result<RecordingSummary, RecordingError> {
        let active = self.active.take().ok_or(RecordingError::NotRecording)?;
        let elapsed = now
            .checked_sub(active.started_at)
            .ok_or(RecordingError::ClockWentBackwards)?;
        Ok(RecordingSummary {
            path: active.path,
            elapsed,
            bytes: active.written_bytes,
            reason,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(session: &mut RecordingSession) -> PathBuf {
        session
            .start(false, PathBuf::from("app-data"), Duration::ZERO)
            .unwrap()
    }

    #[test]
    fn refuses_incognito_and_allows_only_one_active_session() {
        let mut session = RecordingSession::default();
        assert_eq!(
            session.start(true, PathBuf::from("app-data"), Duration::ZERO),
            Err(StartError::Incognito)
        );
        let path = start(&mut session);
        assert_eq!(
            path.parent(),
            Some(std::path::Path::new("app-data/recordings"))
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("openmedia-page-")
        );
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("mp4"));
        assert_eq!(
            session.start(false, PathBuf::from("app-data"), Duration::ZERO),
            Err(StartError::AlreadyRecording)
        );
    }

    #[test]
    fn stop_reports_local_file_and_releases_the_session() {
        let mut session = RecordingSession::default();
        let path = start(&mut session);
        assert_eq!(
            session.permit_chunk(Duration::from_secs(2), 12),
            Ok(ChunkDecision::Write { path: path.clone() })
        );
        assert_eq!(
            session.chunk_written(Duration::from_secs(2), 12).unwrap(),
            None
        );
        let summary = session.stop(Duration::from_secs(5)).unwrap();
        assert_eq!(summary.path, path);
        assert_eq!(summary.elapsed, Duration::from_secs(5));
        assert_eq!(summary.bytes, 12);
        assert_eq!(summary.reason, RecordingStopReason::User);
        assert!(!session.is_recording());
        assert_ne!(start(&mut session), path);
    }

    #[test]
    fn duration_limit_stops_before_permitting_another_chunk() {
        let mut session = RecordingSession::default();
        let path = start(&mut session);
        assert_eq!(
            session.permit_chunk(MAX_RECORDING_DURATION, 1).unwrap(),
            ChunkDecision::Stopped(RecordingSummary {
                path,
                elapsed: MAX_RECORDING_DURATION,
                bytes: 0,
                reason: RecordingStopReason::DurationLimit,
            })
        );
        assert!(!session.is_recording());
    }

    #[test]
    fn duration_timer_stops_a_quiet_stream() {
        let mut session = RecordingSession::default();
        start(&mut session);
        assert_eq!(session.check_duration(Duration::from_secs(60)), Ok(None));
        let summary = session
            .check_duration(MAX_RECORDING_DURATION)
            .unwrap()
            .unwrap();
        assert_eq!(summary.reason, RecordingStopReason::DurationLimit);
        assert_eq!(summary.elapsed, MAX_RECORDING_DURATION);
        assert!(!session.is_recording());
    }

    #[test]
    fn size_limit_refuses_an_oversized_chunk_and_stops_at_the_ceiling() {
        let mut session = RecordingSession::default();
        let path = start(&mut session);
        assert_eq!(
            session.permit_chunk(Duration::from_secs(1), MAX_RECORDING_BYTES + 1),
            Ok(ChunkDecision::Stopped(RecordingSummary {
                path,
                elapsed: Duration::from_secs(1),
                bytes: 0,
                reason: RecordingStopReason::SizeLimit,
            }))
        );

        let path = start(&mut session);
        assert_eq!(
            session.permit_chunk(Duration::ZERO, MAX_RECORDING_BYTES),
            Ok(ChunkDecision::Write { path: path.clone() })
        );
        assert_eq!(
            session
                .chunk_written(Duration::from_secs(1), MAX_RECORDING_BYTES)
                .unwrap(),
            Some(RecordingSummary {
                path,
                elapsed: Duration::from_secs(1),
                bytes: MAX_RECORDING_BYTES,
                reason: RecordingStopReason::SizeLimit,
            })
        );
        assert!(!session.is_recording());
    }

    #[test]
    fn rejects_clock_reversal_and_unbounded_chunk_accounting() {
        let mut session = RecordingSession::default();
        session
            .start(false, PathBuf::from("app-data"), Duration::from_secs(1))
            .unwrap();
        assert_eq!(
            session.permit_chunk(Duration::ZERO, 1),
            Err(RecordingError::ClockWentBackwards)
        );
        assert_eq!(
            session.chunk_written(Duration::from_secs(2), MAX_RECORDING_BYTES + 1),
            Err(RecordingError::ChunkTooLarge)
        );
        assert!(session.is_recording());
    }
}
