//! Worker-only match container. Keep each independently decodable v9/v10
//! chunk intact, prefixed by its little-endian ordinal and stored length.
use super::*;

#[derive(Default)]
pub(super) struct MatchWriter {
    pending: Option<PendingMatch>,
    lost_generation: Option<u64>,
    permanent_failures: Option<(u64, u32, u8)>,
    unfinished: Vec<String>,
}

struct PendingMatch {
    generation: u64,
    next: u32,
    offset: u64,
    missing_checks: u8,
    temporary: String,
    path: String,
}

impl MatchWriter {
    fn lose_prefix(&mut self, generation: u64) -> Result<Arc<str>, SaveError> {
        // Leave any surviving partial file untouched for manual recovery.
        self.pending = None;
        self.lost_generation = Some(generation);
        Err(SaveError::LostPrefix)
    }

    pub(super) fn save(
        &mut self,
        bytes: &[u8],
        quality: MatchQuality,
    ) -> Result<Arc<str>, SaveError> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        self.save_at(LOG_DIRECTORY, bytes, quality, stamp)
    }

    pub(super) fn save_at(
        &mut self,
        directory: &str,
        bytes: &[u8],
        quality: MatchQuality,
        stamp: Duration,
    ) -> Result<Arc<str>, SaveError> {
        use std::io::ErrorKind;
        let result = self.write_part(directory, bytes, quality, stamp);
        // Both writers retry the head job in order. Never discard it for a
        // missing card, full disk, permissions, or failed readback.
        if matches!(&result, Err(SaveError::Io(e)) if matches!(e.kind(),
            ErrorKind::InvalidInput | ErrorKind::Unsupported | ErrorKind::NotADirectory | ErrorKind::IsADirectory))
        {
            let attempts = match self.permanent_failures {
                Some((generation, index, n)) if generation == quality.generation && index == quality.chunk_index => n + 1,
                _ => 1,
            };
            if attempts >= 3 {
                self.permanent_failures = None;
                return self.lose_prefix(quality.generation);
            }
            self.permanent_failures = Some((quality.generation, quality.chunk_index, attempts));
        } else {
            self.permanent_failures = None;
        }
        result
    }

    fn write_part(
        &mut self, directory: &str, bytes: &[u8], quality: MatchQuality, stamp: Duration,
    ) -> Result<Arc<str>, SaveError> {
        if self.lost_generation == Some(quality.generation) {
            return Err(SaveError::LostPrefix);
        }
        let continues = quality.end_reason == Some(EndReason::Continued);
        if self.pending.is_none() {
            if quality.chunk_index != 0 {
                return Err(SaveError::Io(std::io::ErrorKind::InvalidInput.into()));
            }
            if !continues {
                return save_files(
                    directory,
                    bytes,
                    Some(quality),
                    &mut self.unfinished,
                    || {
                        !STREAM.load(Ordering::Acquire)
                            && SERVICE.get().is_some_and(Service::active)
                    },
                    stamp,
                );
            }
            fs::create_dir_all(directory)?;
            let stage = quality
                .stage
                .map_or_else(|| "unknown".into(), |id| id.to_string());
            let descriptor = format!("_match-{}_stage-{stage}_stream", quality.generation);
            let (path, temporary, file) =
                reserve(directory, &descriptor, stamp, &mut self.unfinished, || {
                    Ok(())
                })?;
            drop(file);
            self.unfinished.pop();
            self.pending = Some(PendingMatch {
                generation: quality.generation,
                next: 0,
                offset: 0,
                missing_checks: 0,
                temporary,
                path,
            });
        }
        let pending = self.pending.as_mut().unwrap();
        if (pending.generation, pending.next) != (quality.generation, quality.chunk_index) {
            return Err(SaveError::Io(std::io::ErrorKind::InvalidInput.into()));
        }
        let mut header = [0u8; 16];
        header[..8].copy_from_slice(b"KBRYSET\0");
        header[8..12].copy_from_slice(&pending.next.to_le_bytes());
        header[12..].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        let prefix = if pending.offset == 0 {
            &header[..]
        } else {
            &header[8..]
        };
        // Advance only after readback. Retrying a torn append overwrites its
        // original range, never the verified prefix or a second copy of the part.
        let file = match OpenOptions::new().write(true).open(&pending.temporary) {
            Ok(file) if file.metadata()?.len() >= pending.offset => {
                pending.missing_checks = 0;
                file
            }
            Ok(_) => return self.lose_prefix(quality.generation),
            Err(error) if filesystem::is_not_found(&error) => {
                // An unavailable SD card is not evidence of a lost recording.
                if fs::metadata(directory)?.is_dir() {
                    pending.missing_checks += 1;
                    if pending.missing_checks >= 3 {
                        return self.lose_prefix(quality.generation);
                    }
                }
                return Err(error.into());
            }
            Err(error) => return Err(error.into()),
        };
        write_verified(
            file,
            &pending.temporary,
            pending.offset,
            prefix,
            bytes,
            || Ok(()),
        )?;
        if continues {
            pending.offset += (prefix.len() + bytes.len()) as u64;
            pending.next += 1;
            return Ok(Arc::from(pending.path.rsplit('/').next().unwrap()));
        }
        // A late collision must not overwrite another recording or permanently
        // block the queue. Keep our original temporary file until rename succeeds.
        let mut destination = pending.path.clone();
        let mut suffix = 0;
        while filesystem::exists(&destination)? {
            suffix += 1;
            destination = format!("{}_{suffix}.bin", pending.path.trim_end_matches(".bin"));
        }
        fs::rename(&pending.temporary, &destination)?;
        self.pending = None;
        Ok(Arc::from(destination.rsplit('/').next().unwrap()))
    }
}
