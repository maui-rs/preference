use anyhow::{Context, Result};
use serde_json::Value;
use std::{fs, io::Write};
pub async fn invoke(r: Value) -> Result<Value> {
    blocking::unblock(move || {
        let app = std::env::current_exe()?;
        let dir = dirs::data_dir()
            .context("missing data directory")?
            .join(app.file_stem().context("executable name")?);
        fs::create_dir_all(&dir)?;
        let name = r["file"]
            .as_str()
            .or_else(|| r["name"].as_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("preferences");
        let path = dir.join(if name.ends_with(".json") {
            name.into()
        } else {
            format!("{name}.json")
        });
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        lock.lock()?;
        let mut data = match fs::read(&path) {
            Ok(v) => serde_json::from_slice::<serde_json::Map<String, Value>>(&v)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(e) => return Err(e.into()),
        };
        let changes = r["edits"].as_object().context("invalid edits")?;
        if !changes.is_empty() {
            for (k, v) in changes {
                if v.is_null() {
                    data.remove(k);
                } else {
                    data.insert(k.clone(), v.clone());
                }
            }
            let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
            tmp.write_all(&serde_json::to_vec(&data)?)?;
            tmp.as_file().sync_all()?;
            tmp.persist(path)?;
        }
        let prefix = r["prefix"].as_str().unwrap_or_default();
        data.retain(|k, v| k.starts_with(prefix) && v.is_string());
        Ok(Value::Object(data))
    })
    .await
}
