use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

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
    let staging = safe_join(library_root, &format!(".staging-{id}.{ext}"))?;
    let target = safe_join(library_root, &format!("{id}.{ext}"))?;
    source.rewind()?;
    let mut dest = File::create(&staging)?;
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
    drop(dest);
    if let Err(err) = result {
        let _ = fs::remove_file(&staging);
        return Err(err);
    }
    let (width, height) = if kind == "static" {
        match image::image_dimensions(&staging) {
            Ok(dims) => dims,
            Err(err) => {
                let _ = fs::remove_file(&staging);
                return Err(err.into());
            }
        }
    } else {
        (1920, 1080)
    };
    if let Err(err) = fs::rename(&staging, &target) {
        let _ = fs::remove_file(&staging);
        return Err(err.into());
    }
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
        thumbnail_path: if kind == "static" {
            generate_image_thumbnail(&target, &library_root.join("thumbs"), &id)
        } else {
            None
        },
        file_exists: true,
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

pub fn generate_image_thumbnail(image_path: &Path, thumbs_dir: &Path, id: &str) -> Option<String> {
    let result = (|| -> Result<PathBuf, Box<dyn std::error::Error>> {
        fs::create_dir_all(thumbs_dir)?;
        let image = image::open(image_path)?;
        let thumbnail = image.thumbnail(640, 400);
        let target = thumbs_dir.join(format!("{id}.jpg"));
        thumbnail.save_with_format(&target, image::ImageFormat::Jpeg)?;
        Ok(target)
    })();
    result.ok().map(|p| p.to_string_lossy().into_owned())
}

pub fn resolve_imported_metadata(rec: &mut ImportedWallpaperRecord, library_root: &Path) {
    rec.file_exists = Path::new(&rec.file_path).is_file();
    if rec.kind == "static" && rec.file_exists {
        let thumbnail = library_root.join("thumbs").join(format!("{}.jpg", rec.id));
        rec.thumbnail_path = if thumbnail.is_file() {
            Some(thumbnail.to_string_lossy().into_owned())
        } else {
            generate_image_thumbnail(
                Path::new(&rec.file_path),
                &library_root.join("thumbs"),
                &rec.id,
            )
        };
    } else {
        rec.thumbnail_path = None;
    }
}

pub fn remove_imported_wallpaper(
    db: &Database,
    id: &str,
    library_root: &Path,
) -> VistaraResult<()> {
    let Some(record) = db.get_imported_wallpaper(id)? else {
        return Err(VistaraError::NotFound(id.into()));
    };
    let root = library_root
        .canonicalize()
        .unwrap_or_else(|_| library_root.to_path_buf());
    let path = Path::new(&record.file_path);
    if path.exists() {
        let canonical = path.canonicalize().map_err(VistaraError::Io)?;
        if !canonical.starts_with(&root) {
            return Err(VistaraError::Security(
                "Imported file is outside Vistara's library".into(),
            ));
        }
        fs::remove_file(canonical)?;
    }
    let thumbnail = library_root.join("thumbs").join(format!("{id}.jpg"));
    if thumbnail.exists() {
        let _ = fs::remove_file(thumbnail);
    }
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
        assert!(rec.file_exists);
        assert!(rec
            .thumbnail_path
            .as_ref()
            .is_some_and(|p| Path::new(p).is_file()));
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
        let thumbnail = rec.thumbnail_path.clone().unwrap();
        remove_imported_wallpaper(&db, &rec.id, &lib).unwrap();
        assert!(src.exists());
        assert!(!Path::new(&rec.file_path).exists());
        assert!(!Path::new(&thumbnail).exists());
        assert!(db.list_imported_wallpapers().unwrap().is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn imports_valid_mp4_as_live() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("source.mp4");
        File::create(&src)
            .unwrap()
            .write_all(b"\0\0\0\x18ftypisom")
            .unwrap();
        let db = Database::open_in_memory().unwrap();
        let rec = import_local_wallpaper(&db, &src, &root.join("library")).unwrap();
        assert_eq!(rec.kind, "live");
        assert!(rec.file_exists);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_managed_file_resolves_false_and_removes_record() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("source.png");
        image::DynamicImage::new_rgb8(2, 2).save(&src).unwrap();
        let lib = root.join("library");
        let db = Database::open_in_memory().unwrap();
        let mut rec = import_local_wallpaper(&db, &src, &lib).unwrap();
        fs::remove_file(&rec.file_path).unwrap();
        crate::library::resolve_imported_metadata(&mut rec, &lib);
        assert!(!rec.file_exists);
        remove_imported_wallpaper(&db, &rec.id, &lib).unwrap();
        assert!(db.get_imported_wallpaper(&rec.id).unwrap().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn cache_operations_preserve_imported_file() {
        let root = temp_dir();
        fs::create_dir_all(&root).unwrap();
        let src = root.join("source.png");
        image::DynamicImage::new_rgb8(2, 2).save(&src).unwrap();
        let db = Database::open_in_memory().unwrap();
        let rec = import_local_wallpaper(&db, &src, &root.join("library")).unwrap();
        let key = format!("imported:{}", rec.id);
        db.prune_cache_to_limit(0, &[]).unwrap();
        assert!(Path::new(&rec.file_path).is_file());
        db.delete_cache_entry(&key).unwrap();
        assert!(Path::new(&rec.file_path).is_file());
        db.verify_cache_integrity().unwrap();
        assert!(Path::new(&rec.file_path).is_file());
        let _ = fs::remove_dir_all(root);
    }
}
