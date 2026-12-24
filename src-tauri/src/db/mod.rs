pub mod migrations;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::{AppConfig, CustomQualitySpec, QualityTier};
use crate::error::VistaraResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheEntryRecord {
    pub cache_key: String,
    pub wallpaper_id: String,
    pub quality: String,
    pub custom_spec: Option<CustomQualitySpec>,
    pub file_path: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub cached_at: i64,
    pub last_accessed_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedWallpaperRecord {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub file_path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
    pub sha256: String,
    pub created_at: i64,
    #[serde(default)]
    pub thumbnail_path: Option<String>,
    #[serde(default)]
    pub file_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub id: String,
    pub wallpaper_id: String,
    pub quality: String,
    pub custom_spec: Option<CustomQualitySpec>,
    pub target_monitor_id: String,
    pub status: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub sha256: Option<String>,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorConfigRecord {
    pub monitor_id: String,
    pub active_wallpaper_id: Option<String>,
    pub active_quality: QualityTier,
    pub custom_spec: Option<CustomQualitySpec>,
    pub fit_mode: String,
    pub paused: bool,
    pub fps_override: Option<u32>,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistRecord {
    pub id: String,
    pub name: String,
    pub rotation_minutes: u32,
    pub shuffle: bool,
    pub transition: String,
    pub day_start_hour: Option<u32>,
    pub night_start_hour: Option<u32>,
    pub active: bool,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperCustomization {
    pub wallpaper_id: String,
    pub preset_json: String,
    pub updated_at: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationSchedule {
    pub id: String,
    pub name: String,
    pub monitor_id: String,
    pub playlist_id: String,
    pub days_mask: u32,
    pub start_hour: u32,
    pub end_hour: u32,
    pub power_trigger: String,
    pub transition: String,
    pub transition_ms: u32,
    pub enabled: bool,
    pub updated_at: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginState {
    pub plugin_id: String,
    pub enabled: bool,
    pub settings_json: String,
    pub updated_at: i64,
}

pub struct Database {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl Database {
    pub fn insert_imported_wallpaper(&self, v: &ImportedWallpaperRecord) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO imported_wallpapers VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                v.id,
                v.title,
                v.kind,
                v.file_path,
                v.mime_type,
                v.width,
                v.height,
                v.size_bytes as i64,
                v.sha256,
                v.created_at
            ],
        )?;
        Ok(())
    }
    pub fn list_imported_wallpapers(&self) -> VistaraResult<Vec<ImportedWallpaperRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare("SELECT id,title,kind,file_path,mime_type,width,height,size_bytes,sha256,created_at FROM imported_wallpapers ORDER BY created_at DESC")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ImportedWallpaperRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    kind: r.get(2)?,
                    file_path: r.get(3)?,
                    mime_type: r.get(4)?,
                    width: r.get::<_, i64>(5)?.max(0) as u32,
                    height: r.get::<_, i64>(6)?.max(0) as u32,
                    size_bytes: r.get::<_, i64>(7)?.max(0) as u64,
                    sha256: r.get(8)?,
                    created_at: r.get(9)?,
                    thumbnail_path: None,
                    file_exists: false,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn list_imported_wallpaper_ids(&self) -> VistaraResult<std::collections::HashSet<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare("SELECT id FROM imported_wallpapers")?;
        let ids = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        Ok(ids)
    }
    pub fn get_imported_wallpaper(
        &self,
        id: &str,
    ) -> VistaraResult<Option<ImportedWallpaperRecord>> {
        Ok(self
            .list_imported_wallpapers()?
            .into_iter()
            .find(|rec| rec.id == id))
    }
    pub fn is_imported_wallpaper(&self, wallpaper_id: &str) -> VistaraResult<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM imported_wallpapers WHERE id=?1)",
            params![wallpaper_id],
            |r| r.get(0),
        )?)
    }
    pub fn delete_imported_wallpaper(
        &self,
        id: &str,
    ) -> VistaraResult<Option<ImportedWallpaperRecord>> {
        let existing = self
            .list_imported_wallpapers()?
            .into_iter()
            .find(|v| v.id == id);
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("DELETE FROM imported_wallpapers WHERE id=?1", params![id])?;
        conn.execute(
            "DELETE FROM cache_entries WHERE wallpaper_id=?1",
            params![id],
        )?;
        Ok(existing)
    }
    pub fn get_wallpaper_customization(
        &self,
        id: &str,
    ) -> VistaraResult<Option<WallpaperCustomization>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        Ok(conn.query_row("SELECT wallpaper_id,preset_json,updated_at FROM wallpaper_customizations WHERE wallpaper_id=?1", params![id], |r| Ok(WallpaperCustomization { wallpaper_id:r.get(0)?, preset_json:r.get(1)?, updated_at:r.get(2)? })).optional()?)
    }
    pub fn save_wallpaper_customization(&self, v: &WallpaperCustomization) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("INSERT INTO wallpaper_customizations VALUES (?1,?2,?3) ON CONFLICT(wallpaper_id) DO UPDATE SET preset_json=excluded.preset_json,updated_at=excluded.updated_at",params![v.wallpaper_id,v.preset_json,Self::now_ts()])?;
        Ok(())
    }
    pub fn delete_wallpaper_customization(&self, id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM wallpaper_customizations WHERE wallpaper_id=?1",
            params![id],
        )?;
        Ok(())
    }
    pub fn list_schedules(&self) -> VistaraResult<Vec<AutomationSchedule>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut s=conn.prepare("SELECT id,name,monitor_id,playlist_id,days_mask,start_hour,end_hour,power_trigger,transition,transition_ms,enabled,updated_at FROM automation_schedules ORDER BY updated_at DESC")?;
        let rows = s
            .query_map([], |r| {
                Ok(AutomationSchedule {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    monitor_id: r.get(2)?,
                    playlist_id: r.get(3)?,
                    days_mask: r.get::<_, i64>(4)? as u32,
                    start_hour: r.get::<_, i64>(5)? as u32,
                    end_hour: r.get::<_, i64>(6)? as u32,
                    power_trigger: r.get(7)?,
                    transition: r.get(8)?,
                    transition_ms: r.get::<_, i64>(9)? as u32,
                    enabled: r.get::<_, i64>(10)? != 0,
                    updated_at: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn save_schedule(&self, v: &AutomationSchedule) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("INSERT INTO automation_schedules VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12) ON CONFLICT(id) DO UPDATE SET name=excluded.name,monitor_id=excluded.monitor_id,playlist_id=excluded.playlist_id,days_mask=excluded.days_mask,start_hour=excluded.start_hour,end_hour=excluded.end_hour,power_trigger=excluded.power_trigger,transition=excluded.transition,transition_ms=excluded.transition_ms,enabled=excluded.enabled,updated_at=excluded.updated_at",params![v.id,v.name,v.monitor_id,v.playlist_id,v.days_mask as i64,v.start_hour as i64,v.end_hour as i64,v.power_trigger,v.transition,v.transition_ms as i64,if v.enabled{1}else{0},Self::now_ts()])?;
        Ok(())
    }
    pub fn delete_schedule(&self, id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("DELETE FROM automation_schedules WHERE id=?1", params![id])?;
        Ok(())
    }
    pub fn get_plugin_state(&self, id: &str) -> VistaraResult<Option<PluginState>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        Ok(conn.query_row("SELECT plugin_id,enabled,settings_json,updated_at FROM plugin_states WHERE plugin_id=?1",params![id],|r|Ok(PluginState{plugin_id:r.get(0)?,enabled:r.get::<_,i64>(1)?!=0,settings_json:r.get(2)?,updated_at:r.get(3)?})).optional()?)
    }
    pub fn list_plugin_states(&self) -> VistaraResult<Vec<PluginState>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut s =
            conn.prepare("SELECT plugin_id,enabled,settings_json,updated_at FROM plugin_states")?;
        let rows = s
            .query_map([], |r| {
                Ok(PluginState {
                    plugin_id: r.get(0)?,
                    enabled: r.get::<_, i64>(1)? != 0,
                    settings_json: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn save_plugin_state(&self, v: &PluginState) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("INSERT INTO plugin_states VALUES (?1,?2,?3,?4) ON CONFLICT(plugin_id) DO UPDATE SET enabled=excluded.enabled,settings_json=excluded.settings_json,updated_at=excluded.updated_at",params![v.plugin_id,if v.enabled{1}else{0},v.settings_json,Self::now_ts()])?;
        Ok(())
    }
    pub fn open(db_path: &Path) -> VistaraResult<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db_path: db_path.to_path_buf(),
        })
    }

    pub fn open_in_memory() -> VistaraResult<Self> {
        let conn = Connection::open_in_memory()?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        })
    }

    fn now_ts() -> i64 {
        Utc::now().timestamp()
    }

    // ---------- Settings ----------
    pub fn load_settings(&self, default_cache_dir: &Path) -> VistaraResult<AppConfig> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_config'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        if let Some(json) = raw {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&json) {
                cfg.validate();
                return Ok(cfg);
            }
        }

        let cfg = AppConfig::default_with_dirs(default_cache_dir);
        drop(conn);
        self.save_settings(&cfg)?;
        Ok(cfg)
    }

    pub fn save_settings(&self, cfg: &AppConfig) -> VistaraResult<()> {
        let mut clean = cfg.clone();
        clean.validate();
        let json = serde_json::to_string(&clean)?;
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES ('app_config', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![json, Self::now_ts()],
        )?;
        Ok(())
    }

    pub fn save_monitor_previous_wallpaper_if_unset(
        &self,
        monitor_id: &str,
        path: &str,
    ) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("INSERT OR IGNORE INTO monitor_previous_wallpapers (monitor_id, wallpaper_path, updated_at) VALUES (?1, ?2, ?3)", params![monitor_id, path, Self::now_ts()])?;
        Ok(())
    }

    pub fn get_monitor_previous_wallpaper(
        &self,
        monitor_id: &str,
    ) -> VistaraResult<Option<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        Ok(conn
            .query_row(
                "SELECT wallpaper_path FROM monitor_previous_wallpapers WHERE monitor_id = ?1",
                params![monitor_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn clear_monitor_previous_wallpaper(&self, monitor_id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM monitor_previous_wallpapers WHERE monitor_id = ?1",
            params![monitor_id],
        )?;
        Ok(())
    }

    pub fn get_previous_windows_wallpaper(&self) -> VistaraResult<Option<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        Ok(conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'previous_windows_wallpaper'",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn save_previous_windows_wallpaper_if_unset(&self, path: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value_json, updated_at) VALUES ('previous_windows_wallpaper', ?1, ?2)",
            params![path, Self::now_ts()],
        )?;
        Ok(())
    }

    // ---------- Favorites ----------
    pub fn list_favorites(&self) -> VistaraResult<Vec<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt =
            conn.prepare("SELECT wallpaper_id FROM favorites ORDER BY created_at DESC")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn toggle_favorite(&self, wallpaper_id: &str) -> VistaraResult<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM favorites WHERE wallpaper_id = ?1",
                params![wallpaper_id],
                |r| r.get(0),
            )
            .optional()?;

        if exists.is_some() {
            conn.execute(
                "DELETE FROM favorites WHERE wallpaper_id = ?1",
                params![wallpaper_id],
            )?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO favorites (wallpaper_id, created_at) VALUES (?1, ?2)",
                params![wallpaper_id, Self::now_ts()],
            )?;
            Ok(true)
        }
    }

    // ---------- Recent ----------
    pub fn record_recent(&self, wallpaper_id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO recent_wallpapers (wallpaper_id, applied_at) VALUES (?1, ?2)
             ON CONFLICT(wallpaper_id) DO UPDATE SET applied_at = excluded.applied_at",
            params![wallpaper_id, Self::now_ts()],
        )?;
        Ok(())
    }

    pub fn list_recent(&self, limit: usize) -> VistaraResult<Vec<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT wallpaper_id FROM recent_wallpapers ORDER BY applied_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- Downloads ----------
    pub fn upsert_download(&self, rec: &DownloadRecord) -> VistaraResult<()> {
        let custom_json = rec
            .custom_spec
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO downloads (id, wallpaper_id, quality, custom_spec_json, target_monitor_id, status, total_bytes, downloaded_bytes, sha256, error_message, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               total_bytes = excluded.total_bytes,
               downloaded_bytes = excluded.downloaded_bytes,
               sha256 = excluded.sha256,
               error_message = excluded.error_message,
               updated_at = excluded.updated_at",
            params![
                rec.id,
                rec.wallpaper_id,
                rec.quality,
                custom_json,
                rec.target_monitor_id,
                rec.status,
                rec.total_bytes as i64,
                rec.downloaded_bytes as i64,
                rec.sha256,
                rec.error_message,
                rec.created_at,
                rec.updated_at
            ],
        )?;
        Ok(())
    }

    /// BUG-35: Recover unfinished downloads left in queued/downloading state after restart.
    pub fn mark_interrupted_downloads(&self) -> VistaraResult<usize> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let affected = conn.execute(
            "UPDATE downloads
             SET status = 'interrupted',
                 error_message = COALESCE(error_message, 'Interrupted by application restart'),
                 updated_at = ?1
             WHERE status IN ('queued', 'downloading')",
            params![Self::now_ts()],
        )?;
        Ok(affected)
    }

    pub fn list_downloads(&self, limit: usize) -> VistaraResult<Vec<DownloadRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, wallpaper_id, quality, custom_spec_json, target_monitor_id, status, total_bytes, downloaded_bytes, sha256, error_message, created_at, updated_at
             FROM downloads ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let custom_json: Option<String> = r.get(3)?;
                let custom_spec =
                    custom_json.and_then(|j| serde_json::from_str::<CustomQualitySpec>(&j).ok());
                Ok(DownloadRecord {
                    id: r.get(0)?,
                    wallpaper_id: r.get(1)?,
                    quality: r.get(2)?,
                    custom_spec,
                    target_monitor_id: r.get(4)?,
                    status: r.get(5)?,
                    total_bytes: r.get::<_, i64>(6)?.max(0) as u64,
                    downloaded_bytes: r.get::<_, i64>(7)?.max(0) as u64,
                    sha256: r.get(8)?,
                    error_message: r.get(9)?,
                    created_at: r.get(10)?,
                    updated_at: r.get(11)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- Cache ----------
    pub fn upsert_cache_entry(&self, entry: &CacheEntryRecord) -> VistaraResult<()> {
        let custom_json = entry
            .custom_spec
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO cache_entries (cache_key, wallpaper_id, quality, custom_spec_json, file_path, mime_type, size_bytes, sha256, cached_at, last_accessed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(cache_key) DO UPDATE SET
               file_path = excluded.file_path,
               mime_type = excluded.mime_type,
               size_bytes = excluded.size_bytes,
               sha256 = excluded.sha256,
               last_accessed_at = excluded.last_accessed_at",
            params![
                entry.cache_key,
                entry.wallpaper_id,
                entry.quality,
                custom_json,
                entry.file_path,
                entry.mime_type,
                entry.size_bytes as i64,
                entry.sha256,
                entry.cached_at,
                entry.last_accessed_at
            ],
        )?;
        Ok(())
    }

    pub fn list_cache_entries(&self) -> VistaraResult<Vec<CacheEntryRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT cache_key, wallpaper_id, quality, custom_spec_json, file_path, mime_type, size_bytes, sha256, cached_at, last_accessed_at
             FROM cache_entries ORDER BY last_accessed_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let custom_json: Option<String> = r.get(3)?;
                let custom_spec =
                    custom_json.and_then(|j| serde_json::from_str::<CustomQualitySpec>(&j).ok());
                Ok(CacheEntryRecord {
                    cache_key: r.get(0)?,
                    wallpaper_id: r.get(1)?,
                    quality: r.get(2)?,
                    custom_spec,
                    file_path: r.get(4)?,
                    mime_type: r.get(5)?,
                    size_bytes: r.get::<_, i64>(6)?.max(0) as u64,
                    sha256: r.get(7)?,
                    cached_at: r.get(8)?,
                    last_accessed_at: r.get(9)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_cache_entry(&self, cache_key: &str) -> VistaraResult<Option<CacheEntryRecord>> {
        let entries = self.list_cache_entries()?;
        Ok(entries.into_iter().find(|e| e.cache_key == cache_key))
    }

    /// BUG-38: Update last_accessed_at when a cached entry is actually used.
    pub fn touch_cache_entry(&self, cache_key: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "UPDATE cache_entries SET last_accessed_at = ?1 WHERE cache_key = ?2",
            params![Self::now_ts(), cache_key],
        )?;
        Ok(())
    }

    /// BUG-38: Update last_accessed_at by file path when applied directly.
    pub fn touch_cache_entry_by_path(&self, file_path: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "UPDATE cache_entries SET last_accessed_at = ?1 WHERE file_path = ?2",
            params![Self::now_ts(), file_path],
        )?;
        Ok(())
    }

    pub fn delete_cache_entry(&self, cache_key: &str) -> VistaraResult<Option<CacheEntryRecord>> {
        let existing = self.get_cache_entry(cache_key)?;
        if existing
            .as_ref()
            .map(|entry| self.is_imported_wallpaper(&entry.wallpaper_id))
            .transpose()?
            .unwrap_or(false)
        {
            return Ok(None);
        }
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM cache_entries WHERE cache_key = ?1",
            params![cache_key],
        )?;
        Ok(existing)
    }

    pub fn verify_cache_integrity(&self) -> VistaraResult<(usize, usize)> {
        use std::io::Read;
        let entries = self.list_cache_entries()?;
        let imported_ids = self.list_imported_wallpaper_ids()?;
        let mut valid = 0usize;
        let mut invalid_keys = Vec::new();

        for entry in &entries {
            if imported_ids.contains(&entry.wallpaper_id) {
                continue;
            }
            let path = Path::new(&entry.file_path);
            if !path.exists() {
                invalid_keys.push(entry.cache_key.clone());
                continue;
            }
            if entry.sha256 == "builtin" {
                valid += 1;
                continue;
            }
            // BUG-33: Stream SHA-256 verification with bounded 64 KB buffer.
            let hash_result = (|| -> std::io::Result<String> {
                let mut file = fs::File::open(path)?;
                let mut hasher = Sha256::new();
                let mut buf = [0u8; 65_536];
                loop {
                    let n = file.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hasher.update(&buf[..n]);
                }
                Ok(hex::encode(hasher.finalize()))
            })();
            match hash_result {
                Ok(digest) if digest == entry.sha256 => {
                    valid += 1;
                }
                Ok(_) => {
                    let quarantine = path.with_extension("corrupt");
                    if let Err(err) = fs::rename(path, &quarantine) {
                        tracing::warn!(path = %path.display(), error = %err, "Failed to quarantine corrupt cache file");
                    }
                    invalid_keys.push(entry.cache_key.clone());
                }
                Err(_) => invalid_keys.push(entry.cache_key.clone()),
            }
        }

        let removed = invalid_keys.len();
        for k in invalid_keys {
            let _ = self.delete_cache_entry(&k);
        }

        Ok((valid, removed))
    }

    pub fn prune_cache_to_limit(
        &self,
        max_bytes: u64,
        pinned_wallpaper_ids: &[String],
    ) -> VistaraResult<usize> {
        let imported_ids = self.list_imported_wallpaper_ids()?;
        let mut entries: Vec<_> = self
            .list_cache_entries()?
            .into_iter()
            .filter(|entry| !imported_ids.contains(&entry.wallpaper_id))
            .collect();
        let mut total: u64 = entries.iter().map(|e| e.size_bytes).sum();
        if total <= max_bytes {
            return Ok(0);
        }

        // Oldest accessed first
        entries.sort_by_key(|e| e.last_accessed_at);
        let mut removed = 0usize;

        for entry in entries {
            if total <= max_bytes {
                break;
            }
            if pinned_wallpaper_ids.contains(&entry.wallpaper_id) {
                continue;
            }
            // BUG-22: Verify disk deletion before removing the DB record.
            let path = Path::new(&entry.file_path);
            if path.exists() {
                if let Err(err) = fs::remove_file(path) {
                    tracing::warn!(path = %path.display(), error = %err, "Skipping cache prune because file deletion failed");
                    continue;
                }
            }
            let _ = self.delete_cache_entry(&entry.cache_key);
            total = total.saturating_sub(entry.size_bytes);
            removed += 1;
        }

        Ok(removed)
    }

    // ---------- Monitor Configs ----------
    pub fn save_monitor_config(&self, rec: &MonitorConfigRecord) -> VistaraResult<()> {
        let quality_json = serde_json::to_string(&rec.active_quality)?;
        let custom_json = rec
            .custom_spec
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO monitor_configs (monitor_id, active_wallpaper_id, active_quality, custom_spec_json, fit_mode, paused, fps_override, volume, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(monitor_id) DO UPDATE SET
               active_wallpaper_id = excluded.active_wallpaper_id,
               active_quality = excluded.active_quality,
               custom_spec_json = excluded.custom_spec_json,
               fit_mode = excluded.fit_mode,
               paused = excluded.paused,
               fps_override = excluded.fps_override,
               volume = excluded.volume,
               updated_at = excluded.updated_at",
            params![
                rec.monitor_id,
                rec.active_wallpaper_id,
                quality_json,
                custom_json,
                rec.fit_mode,
                if rec.paused { 1 } else { 0 },
                rec.fps_override.map(|v| v as i64),
                rec.volume,
                Self::now_ts()
            ],
        )?;
        Ok(())
    }

    pub fn delete_monitor_config(&self, monitor_id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM monitor_configs WHERE monitor_id=?1",
            params![monitor_id],
        )?;
        Ok(())
    }

    pub fn list_monitor_configs(&self) -> VistaraResult<Vec<MonitorConfigRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT monitor_id, active_wallpaper_id, active_quality, custom_spec_json, fit_mode, paused, fps_override, volume FROM monitor_configs",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let q_raw: String = r.get(2)?;
                let active_quality =
                    serde_json::from_str::<QualityTier>(&q_raw).unwrap_or(QualityTier::Q4K);
                let custom_json: Option<String> = r.get(3)?;
                let custom_spec =
                    custom_json.and_then(|j| serde_json::from_str::<CustomQualitySpec>(&j).ok());
                Ok(MonitorConfigRecord {
                    monitor_id: r.get(0)?,
                    active_wallpaper_id: r.get(1)?,
                    active_quality,
                    custom_spec,
                    fit_mode: r.get(4)?,
                    paused: r.get::<_, i64>(5)? != 0,
                    fps_override: r.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                    volume: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ---------- Playlists ----------
    pub fn list_playlists(&self) -> VistaraResult<Vec<PlaylistRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, rotation_minutes, shuffle, transition, day_start_hour, night_start_hour, active, items_json
             FROM playlists ORDER BY updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let items_json: String = r.get(8)?;
                let items = serde_json::from_str::<Vec<String>>(&items_json).unwrap_or_default();
                Ok(PlaylistRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    rotation_minutes: r.get::<_, i64>(2)? as u32,
                    shuffle: r.get::<_, i64>(3)? != 0,
                    transition: r.get(4)?,
                    day_start_hour: r.get::<_, Option<i64>>(5)?.map(|v| v as u32),
                    night_start_hour: r.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                    active: r.get::<_, i64>(7)? != 0,
                    items,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn save_playlist(&self, p: &PlaylistRecord) -> VistaraResult<()> {
        let items_json = serde_json::to_string(&p.items)?;
        let conn = self.conn.lock().expect("db mutex poisoned");
        if p.active {
            conn.execute("UPDATE playlists SET active = 0", [])?;
        }
        conn.execute(
            "INSERT INTO playlists (id, name, rotation_minutes, shuffle, transition, day_start_hour, night_start_hour, active, items_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               rotation_minutes = excluded.rotation_minutes,
               shuffle = excluded.shuffle,
               transition = excluded.transition,
               day_start_hour = excluded.day_start_hour,
               night_start_hour = excluded.night_start_hour,
               active = excluded.active,
               items_json = excluded.items_json,
               updated_at = excluded.updated_at",
            params![
                p.id,
                p.name,
                p.rotation_minutes as i64,
                if p.shuffle { 1 } else { 0 },
                p.transition,
                p.day_start_hour.map(|v| v as i64),
                p.night_start_hour.map(|v| v as i64),
                if p.active { 1 } else { 0 },
                items_json,
                Self::now_ts()
            ],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> VistaraResult<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------- Backup ----------
    pub fn backup_database(&self, dest_dir: &Path) -> VistaraResult<String> {
        fs::create_dir_all(dest_dir)?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let target = dest_dir.join(format!("vistara-backup-{stamp}.db"));
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut dst = Connection::open(&target)?;
        let backup = rusqlite::backup::Backup::new(&conn, &mut dst)?;
        backup.run_to_completion(50, std::time::Duration::from_millis(10), None)?;
        let _ = &self.db_path;
        Ok(target.to_string_lossy().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_previous_wallpapers_are_isolated_and_saved_once() {
        let db = Database::open_in_memory().unwrap();
        db.save_monitor_previous_wallpaper_if_unset("A", "a.jpg")
            .unwrap();
        db.save_monitor_previous_wallpaper_if_unset("A", "replacement.jpg")
            .unwrap();
        db.save_monitor_previous_wallpaper_if_unset("B", "b.jpg")
            .unwrap();
        assert_eq!(
            db.get_monitor_previous_wallpaper("A").unwrap().as_deref(),
            Some("a.jpg")
        );
        assert_eq!(
            db.get_monitor_previous_wallpaper("B").unwrap().as_deref(),
            Some("b.jpg")
        );
        db.clear_monitor_previous_wallpaper("A").unwrap();
        assert_eq!(db.get_monitor_previous_wallpaper("A").unwrap(), None);
        assert_eq!(
            db.get_monitor_previous_wallpaper("B").unwrap().as_deref(),
            Some("b.jpg")
        );
    }

    #[test]
    fn previous_windows_wallpaper_is_persisted_once() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.get_previous_windows_wallpaper().unwrap(), None);
        db.save_previous_windows_wallpaper_if_unset("C:/wallpapers/original.jpg")
            .unwrap();
        db.save_previous_windows_wallpaper_if_unset("C:/wallpapers/later.jpg")
            .unwrap();
        assert_eq!(
            db.get_previous_windows_wallpaper().unwrap().as_deref(),
            Some("C:/wallpapers/original.jpg")
        );
    }

    #[test]
    fn db_migrations_favorites_and_playlists_work() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.list_favorites().unwrap().len(), 0);
        assert!(db.toggle_favorite("obsidian-ridges").unwrap());
        assert_eq!(db.list_favorites().unwrap(), vec!["obsidian-ridges"]);
        assert!(!db.toggle_favorite("obsidian-ridges").unwrap());

        let pl = PlaylistRecord {
            id: "pl-1".into(),
            name: "Night Focus".into(),
            rotation_minutes: 15,
            shuffle: true,
            transition: "fade".into(),
            day_start_hour: Some(7),
            night_start_hour: Some(19),
            active: true,
            items: vec!["obsidian-ridges".into(), "carina-deep-field".into()],
        };
        db.save_playlist(&pl).unwrap();
        let all = db.list_playlists().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "Night Focus");
        assert!(all[0].active);
    }

    #[test]
    fn cache_lru_pruning_respects_pinned() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_cache_entry(&CacheEntryRecord {
            cache_key: "a::4k".into(),
            wallpaper_id: "a".into(),
            quality: "4k".into(),
            custom_spec: None,
            file_path: "nonexistent_a.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 500,
            sha256: "builtin".into(),
            cached_at: 100,
            last_accessed_at: 100,
        })
        .unwrap();
        db.upsert_cache_entry(&CacheEntryRecord {
            cache_key: "b::4k".into(),
            wallpaper_id: "b".into(),
            quality: "4k".into(),
            custom_spec: None,
            file_path: "nonexistent_b.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 500,
            sha256: "builtin".into(),
            cached_at: 200,
            last_accessed_at: 200,
        })
        .unwrap();

        let removed = db.prune_cache_to_limit(600, &["a".into()]).unwrap();
        assert_eq!(removed, 1);
        let remaining = db.list_cache_entries().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].wallpaper_id, "a");
    }

    #[test]
    fn cache_pruning_preserves_imported_wallpapers_and_prunes_downloads() {
        let db = Database::open_in_memory().unwrap();
        let root = std::env::temp_dir().join(format!("vistara-cache-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let imported_path = root.join("imported.png");
        let download_path = root.join("download.png");
        fs::write(&imported_path, b"imported wallpaper").unwrap();
        fs::write(&download_path, b"downloaded wallpaper").unwrap();
        let imported = ImportedWallpaperRecord {
            id: "imported-1".into(),
            title: "Imported".into(),
            kind: "static".into(),
            file_path: imported_path.to_string_lossy().into_owned(),
            mime_type: "image/png".into(),
            width: 1,
            height: 1,
            size_bytes: 500,
            sha256: "imported-sha".into(),
            created_at: 1,
            thumbnail_path: None,
            file_exists: true,
        };
        db.insert_imported_wallpaper(&imported).unwrap();
        for (key, id, path) in [
            ("imported-key", "imported-1", &imported_path),
            ("download-key", "download-1", &download_path),
        ] {
            db.upsert_cache_entry(&CacheEntryRecord {
                cache_key: key.into(),
                wallpaper_id: id.into(),
                quality: "original".into(),
                custom_spec: None,
                file_path: path.to_string_lossy().into_owned(),
                mime_type: "image/png".into(),
                size_bytes: 500,
                sha256: "builtin".into(),
                cached_at: 1,
                last_accessed_at: 1,
            })
            .unwrap();
        }

        assert_eq!(db.prune_cache_to_limit(100, &[]).unwrap(), 1);
        assert!(imported_path.exists());
        assert!(!download_path.exists());
        assert_eq!(db.list_imported_wallpapers().unwrap().len(), 1);
        let cache = db.list_cache_entries().unwrap();
        assert_eq!(cache.len(), 1);
        assert_eq!(cache[0].wallpaper_id, "imported-1");
        assert!(db.delete_cache_entry("imported-key").unwrap().is_none());
        assert_eq!(db.list_cache_entries().unwrap().len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mark_interrupted_downloads_recovers_active_rows() {
        let db = Database::open_in_memory().unwrap();
        let mk = |id: &str, status: &str| DownloadRecord {
            id: id.into(),
            wallpaper_id: "wp".into(),
            quality: "4k".into(),
            custom_spec: None,
            target_monitor_id: "all".into(),
            status: status.into(),
            total_bytes: 100,
            downloaded_bytes: 50,
            sha256: None,
            error_message: None,
            created_at: 1,
            updated_at: 1,
        };
        db.upsert_download(&mk("d1", "downloading")).unwrap();
        db.upsert_download(&mk("d2", "queued")).unwrap();
        db.upsert_download(&mk("d3", "completed")).unwrap();
        assert_eq!(db.mark_interrupted_downloads().unwrap(), 2);
        let rows = db.list_downloads(10).unwrap();
        assert_eq!(
            rows.iter().find(|r| r.id == "d1").unwrap().status,
            "interrupted"
        );
        assert_eq!(
            rows.iter().find(|r| r.id == "d2").unwrap().status,
            "interrupted"
        );
        assert_eq!(
            rows.iter().find(|r| r.id == "d3").unwrap().status,
            "completed"
        );
    }

    #[test]
    fn touch_cache_entry_updates_lru_order() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_cache_entry(&CacheEntryRecord {
            cache_key: "old".into(),
            wallpaper_id: "old".into(),
            quality: "4k".into(),
            custom_spec: None,
            file_path: "nonexistent_old.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 500,
            sha256: "builtin".into(),
            cached_at: 10,
            last_accessed_at: 10,
        })
        .unwrap();
        db.upsert_cache_entry(&CacheEntryRecord {
            cache_key: "newer".into(),
            wallpaper_id: "newer".into(),
            quality: "4k".into(),
            custom_spec: None,
            file_path: "nonexistent_newer.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 500,
            sha256: "builtin".into(),
            cached_at: 20,
            last_accessed_at: 20,
        })
        .unwrap();
        db.touch_cache_entry("old").unwrap();
        assert_eq!(db.prune_cache_to_limit(600, &[]).unwrap(), 1);
        let remaining = db.list_cache_entries().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].cache_key, "old");
    }

    #[test]
    fn verify_cache_integrity_streams_and_quarantines_corrupt_file() {
        let db = Database::open_in_memory().unwrap();
        let root = std::env::temp_dir().join(format!("vistara-verify-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let bad_path = root.join("bad.bin");
        fs::write(&bad_path, b"corrupted payload").unwrap();
        db.upsert_cache_entry(&CacheEntryRecord {
            cache_key: "bad-key".into(),
            wallpaper_id: "bad-wp".into(),
            quality: "4k".into(),
            custom_spec: None,
            file_path: bad_path.to_string_lossy().into_owned(),
            mime_type: "application/octet-stream".into(),
            size_bytes: 17,
            sha256: "0".repeat(64),
            cached_at: 1,
            last_accessed_at: 1,
        })
        .unwrap();
        let (valid, removed) = db.verify_cache_integrity().unwrap();
        assert_eq!(valid, 0);
        assert_eq!(removed, 1);
        assert!(!bad_path.exists());
        assert!(bad_path.with_extension("corrupt").exists());
        let _ = fs::remove_dir_all(root);
    }
}
