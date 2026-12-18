use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::config::QualityTier;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogWallpaper {
    pub id: String,
    pub title: String,
    pub author: String,
    pub kind: String,                  // "live" | "static"
    pub live_renderer: Option<String>, // "shader" | "particles" | "video" | "sysmon" | "audio" | "plugin"
    pub shader_preset: Option<String>,
    pub category: String,
    pub collection_ids: Vec<String>,
    pub image_url: String,
    pub source_urls: HashMap<String, String>, // "live-1080" | "2k" | "4k" -> URL
    pub fallback_gradient: String,
    pub aspect_ratio: String,
    pub native_resolution: String,
    pub fps: Option<u32>,
    pub motion_style: Option<String>,
    pub duration_sec: Option<u32>,
    pub license: String,
    pub downloads: u64,
    pub featured: bool,
    pub palette: Vec<String>,
    pub tags: Vec<String>,
    pub sizes_mb: HashMap<String, u32>,
    pub provider: String, // "vistara-open" | "wallhaven"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearchQuery {
    pub query: String,
    pub kind: String, // "all" | "live" | "static"
    pub category: String,
    pub aspect_ratio: String,
    pub min_resolution: String,
    pub sort: String,     // "trending" | "downloads" | "newest"
    pub provider: String, // "all" | "vistara-open" | "wallhaven"
    pub page: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearchResult {
    pub items: Vec<CatalogWallpaper>,
    pub provider_note: Option<String>,
    pub wallhaven_active: bool,
}

pub fn curated_open_wallpapers() -> Vec<CatalogWallpaper> {
    let mut list = Vec::new();

    let mut add_live = |id: &str,
                        title: &str,
                        author: &str,
                        shader_preset: &str,
                        live_renderer: &str,
                        category: &str,
                        cols: Vec<&str>,
                        img: &str,
                        grad: &str,
                        ratio: &str,
                        res: &str,
                        fps: u32,
                        motion: &str,
                        dl: u64,
                        featured: bool,
                        palette: Vec<&str>,
                        tags: Vec<&str>| {
        let mut source_urls = HashMap::new();
        source_urls.insert(
            "live-1080".into(),
            format!("vistara://live/{live_renderer}/{shader_preset}?q=1080"),
        );
        source_urls.insert(
            "2k".into(),
            format!("vistara://live/{live_renderer}/{shader_preset}?q=2k"),
        );
        source_urls.insert(
            "4k".into(),
            format!("vistara://live/{live_renderer}/{shader_preset}?q=4k"),
        );

        let mut sizes_mb = HashMap::new();
        sizes_mb.insert("live-1080".into(), 18);
        sizes_mb.insert("2k".into(), 32);
        sizes_mb.insert("4k".into(), 64);

        list.push(CatalogWallpaper {
            id: id.into(),
            title: title.into(),
            author: author.into(),
            kind: "live".into(),
            live_renderer: Some(live_renderer.into()),
            shader_preset: Some(shader_preset.into()),
            category: category.into(),
            collection_ids: cols.into_iter().map(String::from).collect(),
            image_url: img.into(),
            source_urls,
            fallback_gradient: grad.into(),
            aspect_ratio: ratio.into(),
            native_resolution: res.into(),
            fps: Some(fps),
            motion_style: Some(motion.into()),
            duration_sec: Some(24),
            license: "Open Vistara MIT/CC0".into(),
            downloads: dl,
            featured,
            palette: palette.into_iter().map(String::from).collect(),
            tags: tags.into_iter().map(String::from).collect(),
            sizes_mb,
            provider: "vistara-open".into(),
        });
    };

    add_live(
        "obsidian-ridges",
        "Obsidian Ridges",
        "Vistara Motion Lab",
        "obsidian-aurora",
        "shader",
        "Nature",
        vec!["quiet-horizons", "ambient-flow"],
        "https://images.unsplash.com/photo-1464822759023-fed622ff2c3b?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #0f1722 0%, #26384a 48%, #0c1016 100%)",
        "16:9",
        "3840×2160",
        60,
        "WebGL2 Atmospheric Drift",
        48290,
        true,
        vec!["#131C26", "#2C4257", "#6E859C", "#CBD6E2"],
        vec!["mountains", "shader", "webgl2", "dark"],
    );

    add_live(
        "nordic-fjord-mist",
        "Nordic Fjord Mist",
        "Soren Halvorsen",
        "liquid-horizon",
        "shader",
        "Nature",
        vec!["quiet-horizons", "ambient-flow"],
        "https://images.unsplash.com/photo-1506744038136-46273834b3fb?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #101f26 0%, #274a57 50%, #0d161b 100%)",
        "21:9",
        "3440×1440",
        60,
        "GLSL Water & Mist",
        39120,
        false,
        vec!["#101D24", "#2A4B59", "#6C8E99", "#DCE5E8"],
        vec!["fjord", "water", "ultrawide", "shader"],
    );

    add_live(
        "abyssal-swell",
        "Abyssal Swell",
        "Mateo Alvarez",
        "fluid-silk",
        "shader",
        "Abstract",
        vec!["ambient-flow"],
        "https://images.unsplash.com/photo-1518837695005-2083093ee35b?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #0b1824 0%, #193b54 50%, #091119 100%)",
        "16:9",
        "3840×2160",
        60,
        "Oceanic Shader Flow",
        44100,
        false,
        vec!["#0B1824", "#1A3D57", "#4B7A99", "#A8C7DB"],
        vec!["ocean", "waves", "fluid", "live"],
    );

    add_live(
        "solstice-aurora-drift",
        "Solstice Aurora Drift",
        "Freja Lindstrom",
        "constellation-particles",
        "particles",
        "Space",
        vec!["deep-cosmos", "ambient-flow"],
        "https://images.unsplash.com/photo-1531366936337-7c912a4589a7?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #0b161b 0%, #173a3c 50%, #0a1016 100%)",
        "16:9",
        "3840×2160",
        60,
        "Interactive Particle Field",
        61200,
        false,
        vec!["#0B161B", "#1C4748", "#4F8A82", "#BCE3DB"],
        vec!["aurora", "particles", "interactive", "space"],
    );

    add_live(
        "telemetry-horizon-hud",
        "Telemetry Horizon HUD",
        "Vistara Systems",
        "system-monitor",
        "sysmon",
        "Minimal",
        vec!["obsidian-forms"],
        "https://images.unsplash.com/photo-1550684848-fac1c5b4e853?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #0d1016 0%, #1b2230 50%, #090b10 100%)",
        "16:9",
        "3840×2160",
        30,
        "Live CPU / RAM Telemetry",
        37400,
        false,
        vec!["#0D1016", "#1B2230", "#68A8FF", "#E8EBF0"],
        vec!["sysmon", "cpu", "ram", "telemetry", "minimal"],
    );

    add_live(
        "pulse-harmonic-spectrum",
        "Harmonic Spectrum",
        "Vistara Audio Lab",
        "audio-spectrum",
        "audio",
        "Dark Surfaces",
        vec!["ambient-flow", "obsidian-forms"],
        "https://images.unsplash.com/photo-1557682250-33bd709cbe85?auto=format&fit=crop&w=1600&q=85",
        "linear-gradient(135deg, #12151e 0%, #272f42 52%, #0c0e14 100%)",
        "16:9",
        "3840×2160",
        60,
        "Audio-Reactive Bars",
        33900,
        false,
        vec!["#12151E", "#272F42", "#5FC983", "#E8EBF0"],
        vec!["audio-reactive", "spectrum", "dark", "live"],
    );

    let mut add_static = |id: &str,
                          title: &str,
                          author: &str,
                          category: &str,
                          cols: Vec<&str>,
                          base_url: &str,
                          grad: &str,
                          ratio: &str,
                          res: &str,
                          dl: u64,
                          palette: Vec<&str>,
                          tags: Vec<&str>| {
        let mut source_urls = HashMap::new();
        source_urls.insert(
            "live-1080".into(),
            format!("{base_url}?auto=format&fit=crop&w=1920&q=90"),
        );
        source_urls.insert(
            "2k".into(),
            format!("{base_url}?auto=format&fit=crop&w=2560&q=92"),
        );
        source_urls.insert(
            "4k".into(),
            format!("{base_url}?auto=format&fit=crop&w=3840&q=95"),
        );

        let mut sizes_mb = HashMap::new();
        sizes_mb.insert("live-1080".into(), 2);
        sizes_mb.insert("2k".into(), 4);
        sizes_mb.insert("4k".into(), 8);

        list.push(CatalogWallpaper {
            id: id.into(),
            title: title.into(),
            author: author.into(),
            kind: "static".into(),
            live_renderer: None,
            shader_preset: None,
            category: category.into(),
            collection_ids: cols.into_iter().map(String::from).collect(),
            image_url: format!("{base_url}?auto=format&fit=crop&w=1400&q=85"),
            source_urls,
            fallback_gradient: grad.into(),
            aspect_ratio: ratio.into(),
            native_resolution: res.into(),
            fps: None,
            motion_style: None,
            duration_sec: None,
            license: "Unsplash Open".into(),
            downloads: dl,
            featured: false,
            palette: palette.into_iter().map(String::from).collect(),
            tags: tags.into_iter().map(String::from).collect(),
            sizes_mb,
            provider: "vistara-open".into(),
        });
    };

    add_static(
        "monolith-glass-facade",
        "Monolith Glass Facade",
        "Kenji Takahashi",
        "Architecture",
        vec!["obsidian-forms", "concrete-monolith"],
        "https://images.unsplash.com/photo-1486406146926-c627a92ad1ab",
        "linear-gradient(135deg, #11151d 0%, #273142 55%, #0c0e13 100%)",
        "16:9",
        "3840×2160",
        31450,
        vec!["#11151D", "#293345", "#5C6B82", "#C5CEDB"],
        vec!["architecture", "glass", "minimal"],
    );

    add_static(
        "carina-deep-field",
        "Carina Deep Field",
        "Astrolabe Collective",
        "Space",
        vec!["deep-cosmos"],
        "https://images.unsplash.com/photo-1462331940025-496dfbfc7564",
        "linear-gradient(135deg, #090b16 0%, #242145 52%, #090b12 100%)",
        "21:9",
        "5120×2160",
        52800,
        vec!["#0B0D18", "#2A254B", "#6A5B8E", "#D5CEE8"],
        vec!["nebula", "space", "ultrawide"],
    );

    add_static(
        "concrete-atrium-light",
        "Concrete Atrium Light",
        "Clara Vestergaard",
        "Minimal",
        vec!["concrete-monolith"],
        "https://images.unsplash.com/photo-1513694203232-719a280e022f",
        "linear-gradient(135deg, #1b1e24 0%, #373c46 52%, #14161b 100%)",
        "16:9",
        "3840×2160",
        22910,
        vec!["#1B1E24", "#393E48", "#777E8C", "#D8DCE3"],
        vec!["minimal", "light", "interior"],
    );

    add_static(
        "patagonia-granite-dawn",
        "Patagonia Granite Dawn",
        "Lucas Meyer",
        "Nature",
        vec!["quiet-horizons"],
        "https://images.unsplash.com/photo-1470770841072-f978cf4d019e",
        "linear-gradient(135deg, #161d26 0%, #344454 52%, #11161d 100%)",
        "21:9",
        "3440×1440",
        27430,
        vec!["#161D26", "#334354", "#728394", "#D7DFE8"],
        vec!["lake", "dawn", "alpine", "ultrawide"],
    );

    add_static(
        "monochrome-dune-ridge",
        "Monochrome Dune Ridge",
        "Amir Mansour",
        "Monochrome",
        vec!["silver-gelatin"],
        "https://images.unsplash.com/photo-1509316785289-025f5b846b35",
        "linear-gradient(135deg, #17181c 0%, #3a3d45 50%, #121316 100%)",
        "16:9",
        "3840×2160",
        19840,
        vec!["#17181C", "#383B42", "#7E828C", "#E0E2E6"],
        vec!["dunes", "monochrome", "minimal"],
    );

    add_static(
        "graphite-topo-contours",
        "Graphite Contours",
        "Studio Graphite",
        "Minimal",
        vec!["obsidian-forms"],
        "https://images.unsplash.com/photo-1519681393784-d120267933ba",
        "linear-gradient(135deg, #0d1017 0%, #1d2536 52%, #0a0c12 100%)",
        "16:9",
        "3840×2160",
        33750,
        vec!["#0D1017", "#1E2638", "#5B6B87", "#C8D3E6"],
        vec!["night", "stars", "peak"],
    );

    list
}

#[derive(Debug, Deserialize)]
struct WallhavenResponse {
    data: Vec<WallhavenItem>,
}

#[derive(Debug, Deserialize)]
struct WallhavenItem {
    id: String,
    resolution: String,
    dimension_x: u32,
    dimension_y: u32,
    file_size: u64,
    views: u64,
    favorites: u64,
    category: String,
    path: String,
    thumbs: WallhavenThumbs,
    colors: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct WallhavenThumbs {
    large: String,
}

/// Searches the documented Wallhaven v1 public API.
pub async fn search_wallhaven(
    client: &Client,
    q: &CatalogSearchQuery,
    api_key: &str,
) -> Result<Vec<CatalogWallpaper>, String> {
    let sorting = match q.sort.as_str() {
        "downloads" => "favorites",
        "newest" => "date_added",
        _ => "toplist",
    };

    let mut params: Vec<(&str, String)> = vec![
        ("sorting", sorting.to_string()),
        ("purity", "100".to_string()),
        ("page", q.page.max(1).to_string()),
    ];

    let search_term = if !q.query.trim().is_empty() {
        q.query.trim().to_string()
    } else if q.category != "All" {
        q.category.to_lowercase()
    } else {
        String::new()
    };
    if !search_term.is_empty() {
        params.push(("q", search_term));
    }

    match q.min_resolution.as_str() {
        "1080p" => params.push(("atleast", "1920x1080".into())),
        "2k" => params.push(("atleast", "2560x1440".into())),
        "4k" => params.push(("atleast", "3840x2160".into())),
        _ => {}
    }

    if q.aspect_ratio != "all" {
        params.push(("ratios", q.aspect_ratio.replace(':', "x")));
    }

    if !api_key.trim().is_empty() {
        params.push(("apikey", api_key.trim().to_string()));
    }

    let resp = client
        .get("https://wallhaven.cc/api/v1/search")
        .query(&params)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Wallhaven request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Wallhaven API returned HTTP {}", resp.status()));
    }

    let payload: WallhavenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Wallhaven JSON parse failed: {e}"))?;

    Ok(payload
        .data
        .into_iter()
        .map(|item| {
            let ratio = crate::platform::classify_aspect_ratio(item.dimension_x, item.dimension_y);
            let mb = ((item.file_size as f64) / (1024.0 * 1024.0))
                .ceil()
                .max(1.0) as u32;
            let mut source_urls = HashMap::new();
            source_urls.insert("live-1080".into(), item.path.clone());
            source_urls.insert("2k".into(), item.path.clone());
            source_urls.insert("4k".into(), item.path.clone());

            let mut sizes_mb = HashMap::new();
            sizes_mb.insert("live-1080".into(), mb);
            sizes_mb.insert("2k".into(), mb);
            sizes_mb.insert("4k".into(), mb);

            CatalogWallpaper {
                id: format!("wh-{}", item.id),
                title: format!("Wallhaven #{}", item.id),
                author: "Wallhaven Community".into(),
                kind: "static".into(),
                live_renderer: None,
                shader_preset: None,
                category: if item.category.is_empty() {
                    "Minimal".into()
                } else {
                    let mut c = item.category.chars();
                    match c.next() {
                        None => "Minimal".into(),
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    }
                },
                collection_ids: vec![],
                image_url: item.thumbs.large,
                source_urls,
                fallback_gradient: "linear-gradient(135deg, #151820 0%, #242936 100%)".into(),
                aspect_ratio: ratio,
                native_resolution: item.resolution,
                fps: None,
                motion_style: None,
                duration_sec: None,
                license: "Wallhaven Public".into(),
                downloads: item.views.max(item.favorites),
                featured: false,
                palette: item.colors.into_iter().take(4).collect(),
                tags: vec!["wallhaven".into(), "online".into()],
                sizes_mb,
                provider: "wallhaven".into(),
            }
        })
        .collect())
}

pub fn pick_source_url(wp: &CatalogWallpaper, quality: QualityTier) -> Option<String> {
    let key = match quality {
        QualityTier::Live1080 => "live-1080",
        QualityTier::Q2K => "2k",
        QualityTier::Q4K | QualityTier::Custom => "4k",
    };
    wp.source_urls
        .get(key)
        .or_else(|| wp.source_urls.get("4k"))
        .or_else(|| wp.source_urls.get("2k"))
        .or_else(|| wp.source_urls.values().next())
        .cloned()
}
