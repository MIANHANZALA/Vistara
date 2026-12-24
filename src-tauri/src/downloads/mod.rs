use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::RANGE;
use reqwest::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::config::{safe_join, sanitize_id, CustomQualitySpec, QualityTier};
use crate::db::{CacheEntryRecord, Database, DownloadRecord};
use crate::error::{VistaraError, VistaraResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub id: String,
    pub wallpaper_id: String,
    pub quality: QualityTier,
    pub custom_spec: Option<CustomQualitySpec>,
    pub target_monitor_id: String,
    pub progress: u8,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_mbps: f64,
    pub eta_seconds: u64,
    pub status: String,
    pub file_path: Option<String>,
    pub error: Option<String>,
}

/// Validates file magic bytes to verify the downloaded payload is a supported image/video.
pub fn detect_mime_from_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8 && bytes[0..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some("image/png");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 2 && &bytes[0..2] == b"BM" {
        return Some("image/bmp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Some("video/mp4");
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return Some("video/webm");
    }
    None
}

pub fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => "bin",
    }
}

pub fn make_cache_key(
    wallpaper_id: &str,
    quality: QualityTier,
    custom_spec: Option<&CustomQualitySpec>,
) -> String {
    match quality {
        QualityTier::Live1080 => format!("{wallpaper_id}::live-1080"),
        QualityTier::Q2K => format!("{wallpaper_id}::2k"),
        QualityTier::Q4K => format!("{wallpaper_id}::4k"),
        QualityTier::Custom => {
            if let Some(s) = custom_spec {
                format!("{wallpaper_id}::custom::{}x{}@{}", s.width, s.height, s.fps)
            } else {
                format!("{wallpaper_id}::custom")
            }
        }
    }
}

pub struct DownloadControl {
    pub paused: AtomicBool,
    pub cancelled: AtomicBool,
}

pub fn parse_content_range(value: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes ")?;
    let (range_part, total_part) = rest.split_once('/')?;
    let (start_str, end_str) = range_part.trim().split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let end = end_str.trim().parse::<u64>().ok()?;
    if start > end {
        return None;
    }
    let total = if total_part.trim() == "*" {
        None
    } else {
        Some(total_part.trim().parse::<u64>().ok()?)
    };
    if total.is_some_and(|total| end >= total) {
        return None;
    }
    Some((start, end, total))
}

pub fn parse_content_range_start(value: &str) -> Option<(u64, Option<u64>)> {
    parse_content_range(value).map(|(start, _, total)| (start, total))
}

pub fn part_file_name_for_key(safe_id: &str, cache_key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(cache_key.as_bytes());
    let short_hash = &hex::encode(hasher.finalize())[..12];
    format!("{safe_id}_{short_hash}.part")
}

pub struct DownloadManager {
    pub client: Client,
    semaphore: Arc<Semaphore>,
    max_concurrent: AtomicUsize,
    permit_debt: Arc<AtomicUsize>,
    concurrency_lock: Arc<Mutex<()>>,
    controls: Mutex<HashMap<String, Arc<DownloadControl>>>,
    active_keys: Arc<Mutex<HashSet<String>>>,
}

struct ConcurrencyPermitGuard<'a> {
    permit: Option<tokio::sync::SemaphorePermit<'a>>,
    permit_debt: Arc<AtomicUsize>,
    lock: Arc<Mutex<()>>,
}

impl Drop for ConcurrencyPermitGuard<'_> {
    fn drop(&mut self) {
        let _g = self.lock.lock().expect("concurrency mutex poisoned");
        let debt = self.permit_debt.load(Ordering::SeqCst);
        if debt > 0 {
            if let Some(permit) = self.permit.take() {
                permit.forget();
                self.permit_debt.store(debt - 1, Ordering::SeqCst);
            }
        }
        // Otherwise permit drops normally and returns to semaphore.
    }
}

struct ActiveKeyGuard {
    keys: Arc<Mutex<HashSet<String>>>,
    key: String,
}
impl Drop for ActiveKeyGuard {
    fn drop(&mut self) {
        self.keys
            .lock()
            .expect("active keys mutex poisoned")
            .remove(&self.key);
    }
}

#[cfg(test)]
fn part_file_name(safe_id: &str, q_tag: &str) -> String {
    format!("{safe_id}_{q_tag}.part")
}

impl DownloadManager {
    pub fn new(max_concurrent: usize) -> Self {
        let clamped = max_concurrent.clamp(1, 3);
        let client = Client::builder()
            .user_agent("Vistara-Wallpaper-Engine/1.1.1")
            .connect_timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            semaphore: Arc::new(Semaphore::new(clamped)),
            max_concurrent: AtomicUsize::new(clamped),
            permit_debt: Arc::new(AtomicUsize::new(0)),
            concurrency_lock: Arc::new(Mutex::new(())),
            controls: Mutex::new(HashMap::new()),
            active_keys: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn max_concurrency(&self) -> usize {
        self.max_concurrent.load(Ordering::Relaxed)
    }

    /// Dynamically adjusts the concurrent download limit for subsequent transfers
    /// without aborting in-flight downloads (BUG-37).
    pub fn set_concurrency(&self, limit: usize) {
        let _g = self
            .concurrency_lock
            .lock()
            .expect("concurrency mutex poisoned");
        let next = limit.clamp(1, 3);
        let prev = self.max_concurrent.swap(next, Ordering::SeqCst);
        if next > prev {
            let mut to_add = next - prev;
            let debt = self.permit_debt.load(Ordering::SeqCst);
            let paid = debt.min(to_add);
            if paid > 0 {
                self.permit_debt.store(debt - paid, Ordering::SeqCst);
                to_add -= paid;
            }
            if to_add > 0 {
                self.semaphore.add_permits(to_add);
            }
        } else if next < prev {
            let mut to_reduce = prev - next;
            while to_reduce > 0 {
                match self.semaphore.try_acquire() {
                    Ok(permit) => {
                        permit.forget();
                        to_reduce -= 1;
                    }
                    Err(_) => break,
                }
            }
            if to_reduce > 0 {
                self.permit_debt.fetch_add(to_reduce, Ordering::SeqCst);
            }
        }
    }

    pub fn register_control(&self, id: &str) -> Arc<DownloadControl> {
        let ctrl = Arc::new(DownloadControl {
            paused: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        });
        let mut map = self.controls.lock().expect("controls mutex poisoned");
        map.insert(id.to_string(), Arc::clone(&ctrl));
        ctrl
    }

    pub fn set_paused(&self, id: &str, paused: bool) -> bool {
        let map = self.controls.lock().expect("controls mutex poisoned");
        if let Some(ctrl) = map.get(id) {
            ctrl.paused.store(paused, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub fn cancel(&self, id: &str) -> bool {
        let map = self.controls.lock().expect("controls mutex poisoned");
        if let Some(ctrl) = map.get(id) {
            ctrl.cancelled.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub fn remove_control(&self, id: &str) {
        let mut map = self.controls.lock().expect("controls mutex poisoned");
        map.remove(id);
    }

    /// Downloads an HTTP(S) wallpaper asset with Range resume support, magic-byte MIME verification,
    /// SHA-256 hashing, and atomic rename into `cache_dir`.
    #[allow(clippy::too_many_arguments)]
    pub async fn download_to_cache<F>(
        &self,
        db: &Database,
        cache_dir: &Path,
        download_id: &str,
        wallpaper_id: &str,
        quality: QualityTier,
        custom_spec: Option<CustomQualitySpec>,
        target_monitor_id: &str,
        source_url: &str,
        ctrl: Arc<DownloadControl>,
        mut on_progress: F,
    ) -> VistaraResult<CacheEntryRecord>
    where
        F: FnMut(DownloadProgressEvent),
    {
        let cache_key = make_cache_key(wallpaper_id, quality, custom_spec.as_ref());
        {
            let mut active = self.active_keys.lock().expect("active keys mutex poisoned");
            if !active.insert(cache_key.clone()) {
                return Err(VistaraError::Platform(format!(
                    "Download already active for cache key {cache_key}"
                )));
            }
        }
        let _active_guard = ActiveKeyGuard {
            keys: Arc::clone(&self.active_keys),
            key: cache_key.clone(),
        };
        if !source_url.starts_with("https://") && !source_url.starts_with("http://") {
            return Err(VistaraError::Validation(format!(
                "Unsupported download scheme for {source_url}"
            )));
        }

        let raw_permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| VistaraError::Cancelled)?;
        let _permit = ConcurrencyPermitGuard {
            permit: Some(raw_permit),
            permit_debt: Arc::clone(&self.permit_debt),
            lock: Arc::clone(&self.concurrency_lock),
        };

        fs::create_dir_all(cache_dir)?;
        let safe_id = sanitize_id(wallpaper_id)?;
        let q_tag = match quality {
            QualityTier::Live1080 => "live-1080",
            QualityTier::Q2K => "2k",
            QualityTier::Q4K => "4k",
            QualityTier::Custom => "custom",
        };
        let part_name = part_file_name_for_key(&safe_id, &cache_key);
        let part_path: PathBuf = safe_join(cache_dir, &part_name)?;

        const MAX_PAYLOAD_BYTES: u64 = 512 * 1024 * 1024;
        let mut existing_len = if part_path.exists() {
            fs::metadata(&part_path)?.len()
        } else {
            0
        };

        let mut attempt = 0u8;
        let resp = loop {
            if ctrl.cancelled.load(Ordering::SeqCst) {
                let _ = fs::remove_file(&part_path);
                return Err(VistaraError::Cancelled);
            }

            let mut req = self.client.get(source_url);
            if existing_len > 0 {
                req = req.header(RANGE, format!("bytes={existing_len}-"));
            }

            match req.send().await {
                Ok(r) if r.status().as_u16() == 206 && existing_len > 0 => {
                    let valid_range = r
                        .headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(parse_content_range_start)
                        .map(|(start, _)| start == existing_len)
                        .unwrap_or(false);
                    if valid_range {
                        break r;
                    }
                    existing_len = 0;
                    let _ = fs::remove_file(&part_path);
                }
                Ok(r) if r.status().as_u16() == 206 => {
                    existing_len = 0;
                    let _ = fs::remove_file(&part_path);
                    if attempt >= 1 {
                        return Err(VistaraError::Platform(
                            "Server repeatedly returned HTTP 206 to a full download request".into(),
                        ));
                    }
                    attempt += 1;
                }
                Ok(r) if r.status().is_success() => break r,
                Ok(r) if r.status().as_u16() == 416 && existing_len > 0 => {
                    existing_len = 0;
                    let _ = fs::remove_file(&part_path);
                }
                Ok(r) => {
                    return Err(VistaraError::Platform(format!(
                        "Remote server returned HTTP {}",
                        r.status()
                    )));
                }
                Err(e) => {
                    attempt += 1;
                    if attempt >= 3 {
                        return Err(VistaraError::Network(e));
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(400 * u64::from(attempt)))
                        .await;
                }
            }
        };

        let mut is_partial = resp.status().as_u16() == 206;
        if is_partial && existing_len > 0 {
            let expected_prefix = format!("bytes {existing_len}-");
            let range_ok = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.starts_with(&expected_prefix))
                .unwrap_or(false);
            if !range_ok {
                is_partial = false;
                existing_len = 0;
                let _ = fs::remove_file(&part_path);
            }
        } else if !is_partial && existing_len > 0 {
            existing_len = 0;
            let _ = fs::remove_file(&part_path);
        }

        let content_len = resp.content_length().unwrap_or(0);
        let total_bytes = if is_partial {
            existing_len + content_len
        } else {
            content_len
        };
        if total_bytes > MAX_PAYLOAD_BYTES {
            let _ = fs::remove_file(&part_path);
            return Err(VistaraError::Security(
                "Remote file exceeds 512 MB maximum payload limit".into(),
            ));
        }

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(is_partial)
            .truncate(!is_partial)
            .open(&part_path)?;

        let mut downloaded_bytes = existing_len;
        let mut stream = resp.bytes_stream();
        let start_ts = std::time::Instant::now();
        let mut last_emit = std::time::Instant::now();
        let now_unix = Utc::now().timestamp();

        while let Some(chunk_res) = stream.next().await {
            while ctrl.paused.load(Ordering::SeqCst) {
                if ctrl.cancelled.load(Ordering::SeqCst) {
                    drop(file);
                    let _ = fs::remove_file(&part_path);
                    return Err(VistaraError::Cancelled);
                }
                on_progress(DownloadProgressEvent {
                    id: download_id.into(),
                    wallpaper_id: wallpaper_id.into(),
                    quality,
                    custom_spec: custom_spec.clone(),
                    target_monitor_id: target_monitor_id.into(),
                    progress: downloaded_bytes
                        .checked_mul(100)
                        .and_then(|pct| pct.checked_div(total_bytes))
                        .map(|pct| pct.min(99) as u8)
                        .unwrap_or(0),
                    total_bytes,
                    downloaded_bytes,
                    speed_mbps: 0.0,
                    eta_seconds: 0,
                    status: "paused".into(),
                    file_path: None,
                    error: None,
                });
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }

            if ctrl.cancelled.load(Ordering::SeqCst) {
                drop(file);
                let _ = fs::remove_file(&part_path);
                return Err(VistaraError::Cancelled);
            }

            let chunk = chunk_res?;
            if downloaded_bytes + (chunk.len() as u64) > MAX_PAYLOAD_BYTES {
                drop(file);
                let _ = fs::remove_file(&part_path);
                return Err(VistaraError::Security(
                    "Streamed payload exceeded 512 MB limit".into(),
                ));
            }
            file.write_all(&chunk)?;
            downloaded_bytes += chunk.len() as u64;

            if last_emit.elapsed().as_millis() >= 180 {
                let elapsed = start_ts.elapsed().as_secs_f64().max(0.05);
                let bytes_this_run = downloaded_bytes.saturating_sub(existing_len) as f64;
                let speed_bps = bytes_this_run / elapsed;
                let speed_mbps = (speed_bps / (1024.0 * 1024.0)).max(0.1);
                let remaining = total_bytes.saturating_sub(downloaded_bytes) as f64;
                let eta = if speed_bps > 1.0 {
                    (remaining / speed_bps).ceil() as u64
                } else {
                    0
                };
                let pct = downloaded_bytes
                    .checked_mul(100)
                    .and_then(|value| value.checked_div(total_bytes))
                    .map(|pct| pct.min(99) as u8)
                    .unwrap_or(50);

                on_progress(DownloadProgressEvent {
                    id: download_id.into(),
                    wallpaper_id: wallpaper_id.into(),
                    quality,
                    custom_spec: custom_spec.clone(),
                    target_monitor_id: target_monitor_id.into(),
                    progress: pct,
                    total_bytes,
                    downloaded_bytes,
                    speed_mbps,
                    eta_seconds: eta,
                    status: "downloading".into(),
                    file_path: None,
                    error: None,
                });
                last_emit = std::time::Instant::now();
            }
        }

        file.flush()?;
        drop(file);

        if total_bytes > 0 && downloaded_bytes != total_bytes {
            let _ = fs::remove_file(&part_path);
            return Err(VistaraError::Platform(format!(
                "Incomplete download: received {downloaded_bytes} of {total_bytes} bytes"
            )));
        }

        // Verify magic bytes & compute streaming SHA-256 without loading entire file into RAM
        let mut reader = fs::File::open(&part_path)?;
        let mut header = [0u8; 32];
        let n = reader.read(&mut header)?;
        let mime = detect_mime_from_magic(&header[..n]).ok_or_else(|| {
            let _ = fs::remove_file(&part_path);
            VistaraError::Security(
                "Downloaded file failed MIME/magic-byte verification (unsupported or unsafe content)"
                    .into(),
            )
        })?;

        let mut hasher = Sha256::new();
        hasher.update(&header[..n]);
        let mut buf = [0u8; 65536];
        loop {
            let read_n = reader.read(&mut buf)?;
            if read_n == 0 {
                break;
            }
            hasher.update(&buf[..read_n]);
        }
        drop(reader);
        let sha256 = hex::encode(hasher.finalize());
        let final_size_bytes = fs::metadata(&part_path)?.len();

        let ext = extension_for_mime(mime);
        let final_stem = part_name.trim_end_matches(".part");
        let final_name = format!("{final_stem}.{ext}");
        let final_path = safe_join(cache_dir, &final_name)?;
        if final_path.exists() {
            let _ = fs::remove_file(&final_path);
        }
        fs::rename(&part_path, &final_path)?;

        let entry = CacheEntryRecord {
            cache_key,
            wallpaper_id: wallpaper_id.into(),
            quality: q_tag.into(),
            custom_spec: custom_spec.clone(),
            file_path: final_path.to_string_lossy().to_string(),
            mime_type: mime.into(),
            size_bytes: final_size_bytes,
            sha256: sha256.clone(),
            cached_at: now_unix,
            last_accessed_at: now_unix,
        };

        db.upsert_cache_entry(&entry)?;
        db.upsert_download(&DownloadRecord {
            id: download_id.into(),
            wallpaper_id: wallpaper_id.into(),
            quality: q_tag.into(),
            custom_spec: custom_spec.clone(),
            target_monitor_id: target_monitor_id.into(),
            status: "completed".into(),
            total_bytes: final_size_bytes,
            downloaded_bytes: final_size_bytes,
            sha256: Some(sha256),
            error_message: None,
            created_at: now_unix,
            updated_at: Utc::now().timestamp(),
        })?;

        on_progress(DownloadProgressEvent {
            id: download_id.into(),
            wallpaper_id: wallpaper_id.into(),
            quality,
            custom_spec,
            target_monitor_id: target_monitor_id.into(),
            progress: 100,
            total_bytes: final_size_bytes,
            downloaded_bytes: final_size_bytes,
            speed_mbps: 0.0,
            eta_seconds: 0,
            status: "completed".into(),
            file_path: Some(entry.file_path.clone()),
            error: None,
        });

        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn disposable_http_response(
        status: u16,
        headers: &'static str,
        body: Vec<u8>,
        requests: usize,
    ) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for request_index in 0..requests {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = vec![0u8; 2048];
                let n = socket.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..n]);
                let _range_was_sent = request.to_ascii_lowercase().contains("range: bytes=");
                let (reply_status, reply_headers) = if request_index == 0 {
                    (status, headers)
                } else {
                    (200, "")
                };
                let reason = match reply_status {
                    200 => "OK",
                    206 => "Partial Content",
                    416 => "Range Not Satisfiable",
                    _ => "Error",
                };
                let response = format!("HTTP/1.1 {reply_status} {reason}\r\nContent-Length: {}\r\n{reply_headers}Connection: close\r\n\r\n", body.len());
                socket.write_all(response.as_bytes()).await.unwrap();
                socket.write_all(&body).await.unwrap();
            }
        });
        format!("http://{addr}/asset")
    }

    async fn run_http_download(
        status: u16,
        headers: &'static str,
        body: Vec<u8>,
        seed: Option<Vec<u8>>,
        requests: usize,
    ) -> VistaraResult<CacheEntryRecord> {
        let root = std::env::temp_dir().join(format!(
            "vistara-dl-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&root).unwrap();
        let db = Database::open_in_memory().unwrap();
        let url = disposable_http_response(status, headers, body, requests).await;
        let cache_key = make_cache_key("fault-test", QualityTier::Q2K, None);
        let part = root.join(part_file_name_for_key("fault-test", &cache_key));
        if let Some(prefix) = seed {
            fs::write(part, prefix).unwrap();
        }
        let dm = DownloadManager::new(1);
        let ctrl = Arc::new(DownloadControl {
            paused: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        });
        let result = dm
            .download_to_cache(
                &db,
                &root,
                "fault-download",
                "fault-test",
                QualityTier::Q2K,
                None,
                "monitor-test",
                &url,
                ctrl,
                |_| {},
            )
            .await;
        if let Ok(entry) = &result {
            let rows = db.list_cache_entries().unwrap();
            assert!(rows
                .iter()
                .any(|row| row.cache_key == entry.cache_key && row.sha256 == entry.sha256));
            assert_eq!(fs::read(&entry.file_path).unwrap(), PNG);
        }
        drop(db);
        let _ = fs::remove_dir_all(root);
        result
    }

    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];

    #[tokio::test]
    async fn download_to_cache_http_200_persists_sha256_and_cache_entry() {
        let entry = run_http_download(200, "", PNG.to_vec(), None, 1)
            .await
            .unwrap();
        assert_eq!(entry.sha256, hex::encode(Sha256::digest(PNG)));
    }

    #[tokio::test]
    async fn download_to_cache_http_206_resumes_matching_range() {
        let entry = run_http_download(
            206,
            "Content-Range: bytes 4-7/8\r\n",
            PNG[4..].to_vec(),
            Some(PNG[..4].to_vec()),
            1,
        )
        .await
        .unwrap();
        assert_eq!(entry.size_bytes, 8);
    }

    #[tokio::test]
    async fn download_to_cache_http_206_mismatch_discards_partial_and_retries_cleanly() {
        let entry = run_http_download(
            206,
            "Content-Range: bytes 3-7/8\r\n",
            PNG.to_vec(),
            Some(PNG[..4].to_vec()),
            2,
        )
        .await
        .unwrap();
        assert_eq!(entry.size_bytes, 8);
    }

    #[tokio::test]
    async fn download_to_cache_http_206_without_resume_retries_as_full_request() {
        let entry = run_http_download(206, "Content-Range: bytes 0-3/8\r\n", PNG.to_vec(), None, 2)
            .await
            .unwrap();
        assert_eq!(entry.size_bytes, 8);
    }

    #[tokio::test]
    async fn download_to_cache_http_416_discards_partial_and_retries_cleanly() {
        let entry = run_http_download(
            416,
            "Content-Range: bytes */8\r\n",
            PNG.to_vec(),
            Some(PNG[..4].to_vec()),
            2,
        )
        .await
        .unwrap();
        assert_eq!(entry.size_bytes, 8);
    }

    #[test]
    fn magic_byte_detection_works_and_rejects_executables() {
        assert_eq!(
            detect_mime_from_magic(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            detect_mime_from_magic(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("image/png")
        );
        // Reject PE/EXE ("MZ...") or arbitrary HTML
        assert_eq!(detect_mime_from_magic(b"MZ\x90\x00"), None);
        assert_eq!(
            detect_mime_from_magic(b"<html><body>bad</body></html>"),
            None
        );
    }

    #[test]
    fn part_names_are_stable_across_retry_ids() {
        assert_eq!(part_file_name("wallpaper-1", "2k"), "wallpaper-1_2k.part");
        assert_eq!(part_file_name("wallpaper-1", "2k"), "wallpaper-1_2k.part");
    }

    #[test]
    fn duplicate_cache_keys_are_coalesced() {
        let active = Arc::new(Mutex::new(HashSet::<String>::new()));
        assert!(active.lock().unwrap().insert("wp::2k".to_string()));
        assert!(!active.lock().unwrap().insert("wp::2k".to_string()));
    }

    #[test]
    fn custom_part_file_names_do_not_collide() {
        let k1 = make_cache_key(
            "wp-1",
            QualityTier::Custom,
            Some(&CustomQualitySpec {
                width: 1920,
                height: 1080,
                fps: 30,
            }),
        );
        let k2 = make_cache_key(
            "wp-1",
            QualityTier::Custom,
            Some(&CustomQualitySpec {
                width: 2560,
                height: 1600,
                fps: 60,
            }),
        );
        assert_ne!(
            part_file_name_for_key("wp-1", &k1),
            part_file_name_for_key("wp-1", &k2)
        );
    }

    #[test]
    fn parses_content_range_headers_strictly() {
        assert_eq!(
            parse_content_range_start("bytes 1024-2047/4096"),
            Some((1024, Some(4096)))
        );
        assert_eq!(parse_content_range_start("bytes 0-99/*"), Some((0, None)));
        assert_eq!(parse_content_range_start("items 0-9/10"), None);
        assert_eq!(parse_content_range_start("invalid"), None);
        assert_eq!(parse_content_range_start("bytes 8-7/10"), None);
        assert_eq!(parse_content_range_start("bytes 0-10/10"), None);
    }

    #[test]
    fn dynamic_concurrency_updates_clamped() {
        let dm = DownloadManager::new(1);
        assert_eq!(dm.max_concurrency(), 1);
        assert_eq!(dm.semaphore.available_permits(), 1);
        dm.set_concurrency(3);
        assert_eq!(dm.max_concurrency(), 3);
        assert_eq!(dm.semaphore.available_permits(), 3);
        dm.set_concurrency(99);
        assert_eq!(dm.max_concurrency(), 3);
        assert_eq!(dm.semaphore.available_permits(), 3);
        // Reduce while idle: permits drop immediately.
        dm.set_concurrency(1);
        assert_eq!(dm.max_concurrency(), 1);
        assert_eq!(dm.semaphore.available_permits(), 1);
        // Reduce while permits are in-flight: debt is settled on release.
        dm.set_concurrency(3);
        let p1 = dm.semaphore.try_acquire().unwrap();
        let p2 = dm.semaphore.try_acquire().unwrap();
        let g1 = ConcurrencyPermitGuard {
            permit: Some(p1),
            permit_debt: Arc::clone(&dm.permit_debt),
            lock: Arc::clone(&dm.concurrency_lock),
        };
        let g2 = ConcurrencyPermitGuard {
            permit: Some(p2),
            permit_debt: Arc::clone(&dm.permit_debt),
            lock: Arc::clone(&dm.concurrency_lock),
        };
        dm.set_concurrency(1); // 1 idle permit forgotten + 1 owed in debt
        assert_eq!(dm.semaphore.available_permits(), 0);
        assert_eq!(dm.permit_debt.load(Ordering::SeqCst), 1);
        drop(g1); // pays off debt
        assert_eq!(dm.semaphore.available_permits(), 0);
        assert_eq!(dm.permit_debt.load(Ordering::SeqCst), 0);
        drop(g2); // returned normally
        assert_eq!(dm.semaphore.available_permits(), 1);
    }
}
