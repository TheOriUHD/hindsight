//! Exclusive recording: encoded packets stream to a dedicated disk writer.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use anyhow::{bail, Context, Result};
use hindsight_encode::{Mp4Writer, Packet, StreamParams};

pub struct ManualWriter {
    thread: JoinHandle<Result<PathBuf>>,
    pub error: Arc<Mutex<Option<String>>>,
}

impl ManualWriter {
    pub fn start(dir: &Path, params: Arc<Vec<StreamParams>>) -> Result<(Self, SyncSender<Packet>)> {
        std::fs::create_dir_all(dir)?;
        let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
        let stem = format!("Recording {stamp}");
        let mut suffix = 1;
        let (path, partial) = loop {
            let name = if suffix == 1 { stem.clone() } else { format!("{stem} ({suffix})") };
            let path = dir.join(format!("{name}.mp4"));
            let partial = dir.join(format!("{name}.mp4.partial"));
            if !path.exists() {
                match std::fs::OpenOptions::new().write(true).create_new(true).open(&partial) {
                    Ok(_) => break (path, partial),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e).context("Create recording output"),
                }
            }
            suffix += 1;
        };
        // Bound queued packets, so a stalled disk cannot grow RAM indefinitely.
        // Replay::push reports overflow instead of silently dropping frames.
        let (tx, rx) = sync_channel::<Packet>(256);
        let (ready_tx, ready_rx) = sync_channel::<Result<(), String>>(1);
        let error = Arc::new(Mutex::new(None));
        let worker_error = error.clone();
        let cleanup = partial.clone();
        let thread = thread::Builder::new().name("manual-recording".into()).spawn(move || {
            let result = (|| -> Result<PathBuf> {
                let refs: Vec<&StreamParams> = params.iter().collect();
                let mut writer = match Mp4Writer::create_streaming(&partial, &refs) {
                    Ok(w) => {
                        let _ = ready_tx.send(Ok(()));
                        w
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("{e:#}")));
                        return Err(e);
                    }
                };
                // Begin with the first video keyframe. Audio packets before it
                // are discarded; later packets keep their common clock.
                let mut base = None;
                for packet in rx {
                    let start = match base {
                        Some(start) => start,
                        None if packet.stream == 0 && packet.keyframe => {
                            base = Some(packet.pts);
                            packet.pts
                        }
                        None => continue,
                    };
                    if packet.stream != 0 && packet.pts < start {
                        continue;
                    }
                    writer.write(&packet, start)?;
                }
                writer.finish()?;
                if base.is_none() {
                    let _ = std::fs::remove_file(&partial);
                    bail!("No video frames were recorded");
                }
                if let Some(message) = worker_error.lock().unwrap().clone() {
                    bail!("{message}; incomplete output kept at {}", partial.display());
                }
                if path.exists() {
                    bail!("Recording output already exists; output kept at {}", partial.display());
                }
                std::fs::rename(&partial, &path).context("Finalize recording output")?;
                Ok(path)
            })();
            if let Err(e) = &result {
                let mut error = worker_error.lock().unwrap();
                if error.is_none() {
                    *error = Some(format!("{e:#}"));
                }
            }
            result
        });
        let thread = match thread {
            Ok(thread) => thread,
            Err(e) => {
                let _ = std::fs::remove_file(cleanup);
                return Err(e).context("Start recording writer");
            }
        };
        match ready_rx.recv() {
            Ok(Ok(())) => Ok((Self { thread, error }, tx)),
            Ok(Err(message)) => {
                drop(tx);
                let _ = thread.join();
                let _ = std::fs::remove_file(cleanup);
                bail!("{message}")
            }
            Err(_) => {
                drop(tx);
                let _ = thread.join();
                let _ = std::fs::remove_file(cleanup);
                bail!("Recording writer exited during startup")
            }
        }
    }

    pub fn finish(self) -> Result<PathBuf> {
        self.thread.join().map_err(|_| anyhow::anyhow!("Recording writer panicked"))?
    }
}
