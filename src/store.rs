use omni::{Connector, Document, Record, Result, Write, delivery::Receipt};

/// A local document per application. Compare revision before replacing a file.
pub struct Local {
    #[cfg(not(target_family = "wasm"))]
    pub path: std::path::PathBuf,
    #[cfg(target_family = "wasm")]
    pub key: String,
}
impl Local {
    #[cfg(not(target_family = "wasm"))]
    pub fn new(dir: std::path::PathBuf, key: &str) -> Self {
        Self {
            path: dir.join(format!("{key}.json")),
        }
    }
    #[cfg(not(target_family = "wasm"))]
    fn read(&self) -> Result<Option<String>> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    #[cfg(not(target_family = "wasm"))]
    fn replace(&self, text: &str) -> Result<()> {
        use std::{fs, io::Write};
        let temp = self.path.with_extension("pending");
        (|| -> std::io::Result<()> {
            let mut f = fs::File::create(&temp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            fs::rename(&temp, &self.path)?;
            Ok(())
        })()
        .map_err(|e| e.to_string())
    }
    #[cfg(target_family = "wasm")]
    fn storage(&self) -> Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or("Local storage unavailable".into())
    }
    #[cfg(target_family = "wasm")]
    fn read(&self) -> Result<Option<String>> {
        self.storage()?
            .get_item(&self.key)
            .map_err(|_| "Storage read failed".into())
    }
    #[cfg(target_family = "wasm")]
    fn replace(&self, text: &str) -> Result<()> {
        self.storage()?
            .set_item(&self.key, text)
            .map_err(|_| "Storage write failed".into())
    }
}
impl<R: Record> Connector<R> for Local {
    fn load(&self) -> Result<Option<Document<R>>> {
        self.read()?.as_deref().map(Document::decode).transpose()
    }
    fn store(&mut self, write: &Write<R>) -> Receipt {
        #[cfg(not(target_family = "wasm"))]
        let _guard = {
            if let Some(dir) = self.path.parent()
                && std::fs::create_dir_all(dir).is_err()
            {
                return Receipt::Failed;
            }
            let Ok(lock) = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(self.path.with_extension("lock"))
            else {
                return Receipt::Failed;
            };
            if lock.try_lock().is_err() {
                return Receipt::Failed;
            }
            lock
        };
        match <Self as Connector<R>>::load(self) {
            Ok(Some(doc))
                if doc.app == write.document.app
                    && doc.version == write.document.version
                    && doc.revision == write.expected => {}
            Ok(None) if write.expected == 0 => {}
            Ok(_) => return Receipt::Conflict,
            Err(_) => return Receipt::Failed,
        }
        match write.document.encode().and_then(|text| self.replace(&text)) {
            Ok(()) => Receipt::Saved,
            Err(_) => Receipt::Failed,
        }
    }
}
