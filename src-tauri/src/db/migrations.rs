use rusqlite::Connection;

use crate::error::VistaraResult;

pub fn run_migrations(conn: &Connection) -> VistaraResult<()> {
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA synchronous = NORMAL;

        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );
        "#,
    )?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current_version < 1 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS wallpapers (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                author TEXT NOT NULL,
                kind TEXT NOT NULL,
                category TEXT NOT NULL,
                provider TEXT NOT NULL,
                aspect_ratio TEXT NOT NULL,
                native_resolution TEXT NOT NULL,
                fps INTEGER,
                license TEXT NOT NULL,
                image_url TEXT NOT NULL,
                metadata_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS favorites (
                wallpaper_id TEXT PRIMARY KEY,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                wallpaper_id TEXT NOT NULL,
                quality TEXT NOT NULL,
                custom_spec_json TEXT,
                target_monitor_id TEXT NOT NULL,
                status TEXT NOT NULL,
                total_bytes INTEGER NOT NULL,
                downloaded_bytes INTEGER NOT NULL,
                sha256 TEXT,
                error_message TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS cache_entries (
                cache_key TEXT PRIMARY KEY,
                wallpaper_id TEXT NOT NULL,
                quality TEXT NOT NULL,
                custom_spec_json TEXT,
                file_path TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                cached_at INTEGER NOT NULL,
                last_accessed_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS monitor_configs (
                monitor_id TEXT PRIMARY KEY,
                active_wallpaper_id TEXT,
                active_quality TEXT NOT NULL,
                custom_spec_json TEXT,
                fit_mode TEXT NOT NULL,
                paused INTEGER NOT NULL DEFAULT 0,
                fps_override INTEGER,
                volume REAL NOT NULL DEFAULT 0.0,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                rotation_minutes INTEGER NOT NULL DEFAULT 30,
                shuffle INTEGER NOT NULL DEFAULT 0,
                transition TEXT NOT NULL DEFAULT 'fade',
                day_start_hour INTEGER,
                night_start_hour INTEGER,
                active INTEGER NOT NULL DEFAULT 0,
                items_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS recent_wallpapers (
                wallpaper_id TEXT PRIMARY KEY,
                applied_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS plugins (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                manifest_json TEXT NOT NULL,
                installed_at INTEGER NOT NULL
            );

            INSERT INTO schema_migrations (version, applied_at)
            VALUES (1, strftime('%s', 'now'));
            "#,
        )?;
    }

    if current_version < 2 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS wallpaper_customizations (
                wallpaper_id TEXT PRIMARY KEY, preset_json TEXT NOT NULL, updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS automation_schedules (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, monitor_id TEXT NOT NULL,
                playlist_id TEXT NOT NULL, days_mask INTEGER NOT NULL, start_hour INTEGER NOT NULL,
                end_hour INTEGER NOT NULL, power_trigger TEXT NOT NULL, transition TEXT NOT NULL,
                transition_ms INTEGER NOT NULL, enabled INTEGER NOT NULL, updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS plugin_states (
                plugin_id TEXT PRIMARY KEY, enabled INTEGER NOT NULL, settings_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (2, strftime('%s', 'now'));
            "#,
        )?;
    }

    if current_version < 3 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS imported_wallpapers (
                id TEXT PRIMARY KEY, title TEXT NOT NULL, kind TEXT NOT NULL,
                file_path TEXT NOT NULL, mime_type TEXT NOT NULL, width INTEGER NOT NULL,
                height INTEGER NOT NULL, size_bytes INTEGER NOT NULL, sha256 TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (3, strftime('%s', 'now'));
            "#,
        )?;
    }

    if current_version < 4 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS monitor_previous_wallpapers (
                monitor_id TEXT PRIMARY KEY,
                wallpaper_path TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (4, strftime('%s', 'now'));
            "#,
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v1_to_v2_preserves_existing_rows() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO favorites(wallpaper_id,created_at) VALUES('kept',123)",
            [],
        )
        .unwrap();
        conn.execute_batch("DROP TABLE wallpaper_customizations; DROP TABLE automation_schedules; DROP TABLE plugin_states; DELETE FROM schema_migrations WHERE version=2;").unwrap();
        run_migrations(&conn).unwrap();
        let id: String = conn
            .query_row("SELECT wallpaper_id FROM favorites", [], |r| r.get(0))
            .unwrap();
        assert_eq!(id, "kept");
        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(version, 4);
    }
}
