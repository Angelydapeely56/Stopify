//! Append a play once, then small checkpoints to the same local journal. A bad
//! or torn line must not prevent reading later plays. No I/O runs in the UI tick.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, BufWriter, Write},
    path::Path,
    thread,
};

#[derive(Serialize, Deserialize)]
pub(super) enum Change {
    Start(Box<Play>),
    Progress(u64, u64, bool),
    Clear,
}

pub(super) enum Event {
    Loaded(VecDeque<Play>),
    Error(&'static str),
    Cleared,
}

pub(super) struct Journal {
    tx: Option<mpsc::Sender<Change>>,
    pub events: mpsc::Receiver<Event>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Journal {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        let worker = thread::Builder::new().name("listening-history".into()).spawn(move || {
            let notify = |event| {
                let _ = out.send(event);
                tray::wake();
            };
            match read(&path) {
                Ok(log) => notify(Event::Loaded(log)),
                Err(_) => notify(Event::Error("Could not read local listening history.")),
            }
            for change in rx {
                if matches!(change, Change::Clear) {
                    match remove(&path).and(remove(&path.with_extension("tmp"))) {
                        Ok(()) => notify(Event::Cleared),
                        Err(_) => {
                            notify(Event::Error("Could not delete listening history on disk. Try clearing it again."))
                        }
                    }
                } else if append(&path, &change).is_err() {
                    notify(Event::Error("Could not save local listening history."));
                }
            }
        })?;
        Ok(Self { tx: Some(tx), events, worker: Some(worker) })
    }

    pub fn send(&self, change: Change) -> Result<(), mpsc::SendError<Change>> {
        self.tx.as_ref().unwrap().send(change)
    }
}

impl Drop for Journal {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn create(path: &Path, append: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.create(true).write(true).append(append).truncate(!append).open(path)
}

fn append(path: &Path, change: &Change) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // A leading separator isolates an incomplete previous write after a crash.
    let mut record = vec![b'\n'];
    serde_json::to_writer(&mut record, change)?;
    create(path, true)?.write_all(&record)
}

fn read(path: &Path) -> io::Result<VecDeque<Play>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(VecDeque::new()),
        Err(e) => return Err(e),
    };
    let mut log = VecDeque::new();
    let mut trim = false;
    for line in BufReader::new(file).split(b'\n') {
        let bytes = line?;
        let Ok(change) = serde_json::from_slice::<Change>(&bytes) else {
            continue;
        };
        match change {
            Change::Start(play) => {
                if log.len() == KEEP {
                    log.pop_front();
                    trim = true;
                }
                log.push_back(*play);
            }
            Change::Progress(id, ms, skipped) => {
                if let Some(p) = log.back_mut().filter(|p| p.started_ms == id) {
                    p.heard_ms = ms;
                    p.skipped = skipped;
                }
            }
            Change::Clear => log.clear(),
        }
    }
    if trim {
        // Replace the old file only after the complete retained history is durable.
        let tmp = path.with_extension("tmp");
        let result = compact(&tmp, &log).and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
    }
    Ok(log)
}

fn compact(tmp: &Path, log: &VecDeque<Play>) -> io::Result<()> {
    let mut file = BufWriter::new(create(tmp, false)?);
    for p in log {
        file.write_all(b"\n")?;
        serde_json::to_writer(&mut file, &Change::Start(Box::new(p.clone())))?;
    }
    file.flush()?;
    file.get_ref().sync_all()
}
