use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::config::safe_join;
use crate::db::{CacheEntryRecord, Database, ImportedWallpaperRecord};
use crate::downloads::{detect_mime_from_magic, extension_for_mime};
use crate::error::{VistaraError, VistaraResult};

const MAX_IMPORT_BYTES: u64 = 512 * 1024 * 1024;

pub fn import_local_wallpaper(
    db: &Database,
    source_path: &Path,
    library_root: &Path,
) -> VistaraResult<ImportedWallpaperRecord> {
    let metadata = fs::metadata(source_path)?;
    if !metadata.is_file() {
        return Err(VistaraError::Validation(
            "Selected path is not a file".into(),
        ));
    }
    if metadata.len() > MAX_IMPORT_BYTES {
        return Err(VistaraError::Validation("Wallpaper exceeds 512 MB".into()));
    }
    let mut source = File::open(source_path)?;
    let mut header = [0u8; 16];
    let n = source.read(&mut header)?;
    let mime_type = detect_mime_from_magic(&header[..n]).ok_or_else(|| {
        VistaraError::Validation("Unsupported or invalid wallpaper file type".into())
    })?;
    let kind = if mime_type.starts_with("video/") {
        "live"
    } else {
        "static"
    };
    let ext = extension_for_mime(mime_type);
    let id = uuid::Uuid::new_v4().to_string();
    fs::create_dir_all(library_root)?;
    let target = safe_join(library_root, &format!("{id}.{ext}"))?;
    source.rewind()?;
    let mut dest = File::create(&target)?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;
    let mut buf = [0u8; 64 * 1024];
    let result = (|| -> VistaraResult<()> {
        loop {
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total = total.saturating_add(n as u64);
            if total > MAX_IMPORT_BYTES {
                return Err(VistaraError::Validation("Wallpaper exceeds 512 MB".into()));
            }
            hasher.update(&buf[..n]);
            dest.write_all(&buf[..n])?;
        }
        dest.flush()?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&target);
        return Err(err);
    }
    let (width, height) = if kind == "static" {
        image::image_dimensions(&target)?
    } else {
        (1920, 1080)
    };
    let title = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported wallpaper")
        .to_string();
    let record = ImportedWallpaperRecord {
        id: id.clone(),
        title,
        kind: kind.into(),
        file_path: target.to_string_lossy().into_owned(),
        mime_type: mime_type.into(),
        width,
        height,
        size_bytes: total,
        sha256: hex::encode(hasher.finalize()),
        created_at: chrono::Utc::now().timestamp(),
    };
    if let Err(err) = db.insert_imported_wallpaper(&record) {
        let _ = fs::remove_file(&target);
        return Err(err);
    }
    let cache = CacheEntryRecord {
        cache_key: format!("imported:{id}"),
        wallpaper_id: id,
        quality: "original".into(),
        custom_spec: None,
        file_path: record.file_path.clone(),
        mime_type: record.mime_type.clone(),
        size_bytes: total,
        sha256: record.sha256.clone(),
        cached_at: record.created_at,
        last_accessed_at: record.created_at,
    };
    if let Err(err) = db.upsert_cache_entry(&cache) {
        let _ = db.delete_imported_wallpaper(&record.id);
        let _ = fs::remove_file(&target);
        return Err(err);
    }
    Ok(record)
}

pub fn remove_imported_wallpaper(
    db: &Database,
    id: &str,
    library_root: &Path,
) -> VistaraResult<()> {
    let Some(record) = db
        .list_imported_wallpapers()?
        .into_iter()
        .find(|r| r.id == id)
    else {
        return Err(VistaraError::NotFound(id.into()));
    };
    let root = library_root
        .canonicalize()
        .unwrap_or_else(|_| library_root.to_path_buf());
    let path = Path::new(&record.file_path);
    let canonical = path.canonicalize().map_err(VistaraError::Io)?;
    if !canonical.starts_with(&root) {
        return Err(VistaraError::Security(
            "Imported file is outside Vistara's library".into(),
        ));
    }
    fs::remove_file(canonical)?;
    db.delete_imported_wallpaper(id)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("vistara-import-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn imports_valid_image_and_keeps_source() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("source.png");
        image::DynamicImage::new_rgb8(3, 2).save(&src).unwrap();
        let db = Database::open_in_memory().unwrap();
        let rec = import_local_wallpaper(&db, &src, &root.join("library")).unwrap();
        assert_eq!((rec.width, rec.height), (3, 2));
        assert!(src.exists());
        assert_eq!(db.list_imported_wallpapers().unwrap().len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_invalid_magic_bytes() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("bad.jpg");
        File::create(&src)
            .unwrap()
            .write_all(b"not an image")
            .unwrap();
        let db = Database::open_in_memory().unwrap();
        assert!(import_local_wallpaper(&db, &src, &root.join("library")).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn remove_preserves_original_source() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("source.png");
        image::DynamicImage::new_rgb8(2, 2).save(&src).unwrap();
        let db = Database::open_in_memory().unwrap();
        let lib = root.join("library");
        let rec = import_local_wallpaper(&db, &src, &lib).unwrap();
        remove_imported_wallpaper(&db, &rec.id, &lib).unwrap();
        assert!(src.exists());
        assert!(!Path::new(&rec.file_path).exists());
        assert!(db.list_imported_wallpapers().unwrap().is_empty());
        let _ = fs::remove_dir_all(root);
    }
}
