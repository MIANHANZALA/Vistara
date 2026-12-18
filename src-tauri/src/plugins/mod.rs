use crate::db::PluginState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::config::{safe_join, sanitize_id};
use crate::error::{VistaraError, VistaraResult};

pub const ENGINE_API_MAJOR: u64 = 1;

const ALLOWED_PERMISSIONS: &[&str] = &["mouse_input", "system_metrics", "audio_reactive"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub author: String,
    pub kind: String, // "html" | "shader" | "particles"
    pub entry: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub enabled: bool,
    pub compatible: bool,
    pub compatibility_note: Option<String>,
    pub entry_path: String,
    pub settings_json: String,
}

pub fn check_api_compatibility(api_version: &str) -> (bool, Option<String>) {
    let major = api_version
        .split('.')
        .next()
        .and_then(|s| s.parse::<u64>().ok());
    match major {
        Some(m) if m == ENGINE_API_MAJOR => (true, None),
        Some(m) => (
            false,
            Some(format!(
                "Requires Vistara Plugin API v{m}.x (current engine supports v{ENGINE_API_MAJOR}.x)"
            )),
        ),
        None => (false, Some("Invalid apiVersion format".into())),
    }
}

pub fn validate_manifest(manifest: &PluginManifest, plugin_dir: &Path) -> VistaraResult<()> {
    if manifest.id.trim().is_empty() || manifest.name.trim().is_empty() {
        return Err(VistaraError::Validation(
            "Plugin id and name are required".into(),
        ));
    }
    let version_parts = manifest.version.split('.').collect::<Vec<_>>();
    if version_parts.len() != 3
        || version_parts[0] != "1"
        || version_parts
            .iter()
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(VistaraError::Validation(
            "Plugin version must use semver 1.x".into(),
        ));
    }
    if manifest.kind != "html" && manifest.kind != "shader" && manifest.kind != "particles" {
        return Err(VistaraError::Validation(format!(
            "Unsupported plugin kind: {}",
            manifest.kind
        )));
    }
    for perm in &manifest.permissions {
        if !ALLOWED_PERMISSIONS.contains(&perm.as_str()) {
            return Err(VistaraError::Security(format!(
                "Forbidden plugin permission requested: {perm}"
            )));
        }
    }
    let joined = safe_join(plugin_dir, &manifest.entry)?;
    if !joined.is_file() {
        return Err(VistaraError::Validation(
            "Plugin entry file is missing".into(),
        ));
    }
    let canon_dir = fs::canonicalize(plugin_dir)?;
    let canon_entry = fs::canonicalize(&joined)?;
    if !canon_entry.starts_with(&canon_dir) {
        return Err(VistaraError::Security(
            "Plugin entry resolves outside plugin directory".into(),
        ));
    }
    Ok(())
}

pub fn discover_plugins(plugins_root: &Path) -> Vec<InstalledPlugin> {
    discover_plugins_with_states(plugins_root, &[])
}

pub fn discover_plugins_with_states(
    plugins_root: &Path,
    states: &[PluginState],
) -> Vec<InstalledPlugin> {
    let mut results = builtin_plugins();
    if !plugins_root.exists() {
        let _ = fs::create_dir_all(plugins_root);
        merge_plugin_states(&mut results, states);
        return results;
    }

    if let Ok(entries) = fs::read_dir(plugins_root) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let manifest_path = dir.join("vistara-plugin.json");
            if !manifest_path.exists() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&manifest_path) {
                if let Ok(manifest) = serde_json::from_str::<PluginManifest>(&raw) {
                    if validate_manifest(&manifest, &dir).is_ok() {
                        let (compatible, note) = check_api_compatibility(&manifest.api_version);
                        let entry_path = dir.join(&manifest.entry).to_string_lossy().to_string();
                        let persisted = states.iter().find(|s| s.plugin_id == manifest.id).cloned();
                        let enabled = persisted.as_ref().map(|s| s.enabled).unwrap_or(compatible);
                        results.push(InstalledPlugin {
                            manifest,
                            enabled,
                            compatible,
                            compatibility_note: note,
                            entry_path,
                            settings_json: persisted
                                .map(|s| s.settings_json)
                                .unwrap_or_else(|| "{}".into()),
                        });
                    }
                }
            }
        }
    }

    merge_plugin_states(&mut results, states);
    results
}

fn merge_plugin_states(plugins: &mut [InstalledPlugin], states: &[PluginState]) {
    for plugin in plugins {
        if let Some(state) = states
            .iter()
            .find(|state| state.plugin_id == plugin.manifest.id)
        {
            plugin.enabled = state.enabled;
            plugin.settings_json = state.settings_json.clone();
        }
    }
}

pub fn install_plugin_from_dir(
    source_dir: &Path,
    plugins_root: &Path,
) -> VistaraResult<InstalledPlugin> {
    let raw = fs::read_to_string(source_dir.join("vistara-plugin.json"))?;
    let manifest: PluginManifest = serde_json::from_str(&raw)?;
    validate_manifest(&manifest, source_dir)?;
    if sanitize_id(&manifest.id)? != manifest.id {
        return Err(VistaraError::Security(
            "Plugin id must be a safe filename identifier".into(),
        ));
    }
    let destination = safe_join(plugins_root, &manifest.id)?;
    if destination.exists() {
        return Err(VistaraError::Validation("Plugin already installed".into()));
    }
    fs::create_dir_all(&destination)?;
    let result = (|| -> VistaraResult<()> {
        for item in fs::read_dir(source_dir)? {
            let item = item?;
            let ty = item.file_type()?;
            let name = item.file_name();
            if ty.is_symlink() {
                return Err(VistaraError::Security(
                    "Plugin symlinks are forbidden".into(),
                ));
            }
            let name = name.to_string_lossy();
            let target = safe_join(&destination, &name)?;
            if ty.is_dir() {
                copy_plugin_tree(&item.path(), &target)?;
            } else if ty.is_file() {
                fs::copy(item.path(), target)?;
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&destination);
        return Err(e);
    }
    let (compatible, note) = check_api_compatibility(&manifest.api_version);
    let entry_path = destination
        .join(&manifest.entry)
        .to_string_lossy()
        .into_owned();
    Ok(InstalledPlugin {
        manifest,
        enabled: compatible,
        compatible,
        compatibility_note: note,
        entry_path,
        settings_json: "{}".into(),
    })
}

fn copy_plugin_tree(src: &Path, dst: &Path) -> VistaraResult<()> {
    fs::create_dir_all(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let ty = item.file_type()?;
        if ty.is_symlink() {
            return Err(VistaraError::Security(
                "Plugin symlinks are forbidden".into(),
            ));
        }
        let target = safe_join(dst, &item.file_name().to_string_lossy())?;
        if ty.is_dir() {
            copy_plugin_tree(&item.path(), &target)?;
        } else if ty.is_file() {
            fs::copy(item.path(), target)?;
        }
    }
    Ok(())
}

pub fn remove_plugin(plugin_id: &str, plugins_root: &Path) -> VistaraResult<()> {
    if sanitize_id(plugin_id)? != plugin_id {
        return Err(VistaraError::Security(
            "Plugin id must be a safe filename identifier".into(),
        ));
    }
    let path = safe_join(plugins_root, plugin_id)?;
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn builtin_plugins() -> Vec<InstalledPlugin> {
    vec![
        InstalledPlugin {
            manifest: PluginManifest {
                id: "vistara-webgl-shaders".into(),
                name: "Vistara WebGL2 Shaders".into(),
                version: "1.0.0".into(),
                api_version: "1.0".into(),
                author: "Vistara Core".into(),
                kind: "shader".into(),
                entry: "builtin://shader".into(),
                permissions: vec!["mouse_input".into()],
                description: "GPU-accelerated GLSL fragment shaders with pointer parallax.".into(),
            },
            enabled: true,
            compatible: true,
            compatibility_note: None,
            entry_path: "builtin://shader".into(),
            settings_json: "{}".into(),
        },
        InstalledPlugin {
            manifest: PluginManifest {
                id: "vistara-sysmon-hud".into(),
                name: "Telemetry Horizon HUD".into(),
                version: "1.0.0".into(),
                api_version: "1.0".into(),
                author: "Vistara Systems".into(),
                kind: "html".into(),
                entry: "builtin://sysmon".into(),
                permissions: vec!["system_metrics".into(), "mouse_input".into()],
                description: "Real-time CPU, RAM, and display telemetry wallpaper overlay.".into(),
            },
            enabled: true,
            compatible: true,
            compatibility_note: None,
            entry_path: "builtin://sysmon".into(),
            settings_json: "{}".into(),
        },
        InstalledPlugin {
            manifest: PluginManifest {
                id: "vistara-audio-spectrum".into(),
                name: "Harmonic Spectrum".into(),
                version: "1.0.0".into(),
                api_version: "1.0".into(),
                author: "Vistara Audio Lab".into(),
                kind: "particles".into(),
                entry: "builtin://audio".into(),
                permissions: vec!["audio_reactive".into(), "mouse_input".into()],
                description: "Low-overhead frequency visualizer and ambient wave field.".into(),
            },
            enabled: true,
            compatible: true,
            compatibility_note: None,
            entry_path: "builtin://audio".into(),
            settings_json: "{}".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn rejects_dangerous_plugin_permissions_and_traversal() {
        let base = PathBuf::from("C:\\Vistara\\plugins\\demo");
        let bad_perm = PluginManifest {
            id: "bad".into(),
            name: "Bad Plugin".into(),
            version: "1.0.0".into(),
            api_version: "1.0".into(),
            author: "x".into(),
            kind: "html".into(),
            entry: "index.html".into(),
            permissions: vec!["shell_exec".into()],
            description: String::new(),
        };
        assert!(validate_manifest(&bad_perm, &base).is_err());

        let bad_entry = PluginManifest {
            entry: "../../windows/system32/cmd.exe".into(),
            permissions: vec!["mouse_input".into()],
            ..bad_perm
        };
        assert!(validate_manifest(&bad_entry, &base).is_err());
    }

    #[test]
    fn checks_api_compatibility() {
        assert!(check_api_compatibility("1.2").0);
        assert!(!check_api_compatibility("2.0").0);
    }

    #[test]
    fn installs_and_removes_valid_plugin_tree() {
        let root =
            std::env::temp_dir().join(format!("vistara-plugin-test-{}", uuid::Uuid::new_v4()));
        let src = root.join("source");
        let dst = root.join("installed");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("index.html"), "<h1>ok</h1>").unwrap();
        fs::write(src.join("vistara-plugin.json"),r#"{"id":"test-plugin","name":"Test","version":"1.0.0","apiVersion":"1.0","author":"test","kind":"html","entry":"index.html"}"#).unwrap();
        let installed = install_plugin_from_dir(&src, &dst).unwrap();
        assert!(Path::new(&installed.entry_path).exists());
        remove_plugin("test-plugin", &dst).unwrap();
        assert!(!dst.join("test-plugin").exists());
        let _ = fs::remove_dir_all(root);
    }
}
