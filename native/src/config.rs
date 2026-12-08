use crate::Result;
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
pub fn unique() -> String {
    format!(
        "{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}

pub fn defaults() -> Value {
    json!({"SelectedProfile":"general.bat", "UserGeneratedBats":[], "GameModeEnabled":false,
        "FlowsealAutoUpdateCheck":true, "UseExtendedTestTargets":true,
        "WinwsWatchdogEnabled":true, "WinwsAutoRestart":true,
        "PingTargets":[{"Name":"Discord","Host":"discord.com","Port":443},
        {"Name":"YouTube","Host":"youtube.com","Port":443},
        {"Name":"Google","Host":"google.com","Port":443},
        {"Name":"SoundCloud","Host":"soundcloud.com","Port":443},
        {"Name":"Aboba Net","Host":"main.aboba-net.pages.dev","Port":443}]})
}

/// Replace on the same volume only, after flushing the complete temporary file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("У файла нет родительской папки")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".write-{}.tmp", unique()));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        };
        let a: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
        let b: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe {
            MoveFileExW(
                a.as_ptr(),
                b.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub struct ConfigStore {
    pub path: PathBuf,
}
impl ConfigStore {
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("config.json"),
        }
    }
    fn lock(&self) -> Result<File> {
        fs::create_dir_all(self.path.parent().ok_or("Нет папки настроек")?)?;
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.with_extension("lock"))?;
        f.lock()?;
        Ok(f)
    }
    pub fn load(&self) -> Result<Value> {
        let _guard = self.lock()?;
        self.load_locked()
    }
    fn load_locked(&self) -> Result<Value> {
        let backup = self.path.with_extension("json.bak");
        let parse = |bytes: &[u8]| -> Result<Value> {
            let v: Value = serde_json::from_slice(bytes)?;
            if !v.is_object() {
                return Err("Настройки должны быть JSON-объектом".into());
            }
            Ok(v)
        };
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !backup.exists() => {
                return Ok(defaults());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => fs::read(&backup)?,
            Err(e) => return Err(e.into()),
        };
        let mut value = match parse(&bytes) {
            Ok(v) => v,
            Err(original_error) => {
                let saved = fs::read(&backup)
                    .and_then(|b| parse(&b).map(|v| (b, v)).map_err(std::io::Error::other));
                let (b, v) = saved.map_err(|_| format!("Повреждён {}: {original_error}. Файл сохранён, автоматический сброс запрещён.", self.path.display()))?;
                let corrupt = self
                    .path
                    .with_file_name(format!("config.corrupt-{}.json", unique()));
                fs::rename(&self.path, &corrupt)?;
                atomic_write(&self.path, &b)?;
                v
            }
        };
        for (k, v) in defaults().as_object().unwrap() {
            if value.get(k).is_none_or(Value::is_null) {
                value[k] = v.clone();
            }
        }
        if !value["PingTargets"].is_array() || !value["UserGeneratedBats"].is_array() {
            return Err("Неверный формат списков в config.json".into());
        }
        Ok(value)
    }
    pub fn update(&self, change: impl FnOnce(&mut Value)) -> Result<()> {
        let _guard = self.lock()?;
        let mut value = self.load_locked()?;
        change(&mut value);
        let bytes = serde_json::to_vec_pretty(&value)?;
        if self.path.exists() {
            atomic_write(
                &self.path.with_extension("json.bak"),
                &fs::read(&self.path)?,
            )?;
        }
        atomic_write(&self.path, &bytes)
    }
}
