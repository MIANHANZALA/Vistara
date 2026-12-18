# Online Catalog Providers & Licensing

Vistara uses a documented provider architecture in `src-tauri/src/catalog/mod.rs`:

1. **Vistara Open (`vistara-open`)**
   - Bundled MIT/CC0 live WebGL2 shaders, particle fields, audio-reactive spectrum, system telemetry HUD, and curated Unsplash Open static scenes.
   - Works offline with zero API keys.

2. **Wallhaven Public API v1 (`wallhaven`)**
   - Queries `https://wallhaven.cc/api/v1/search` with `purity=100` (SFW-only enforced).
   - Public SFW queries work without an API key; users may optionally supply a personal API key in **Settings → Downloads, Cache & API**.
   - **Attribution & Terms**: Wallhaven images remain the property of their respective uploaders/creators and are downloaded on-demand for personal desktop use only; Vistara does not redistribute Wallhaven assets.
   - **Offline Behavior**: If Wallhaven is unreachable, Vistara surfaces a non-blocking provider notice and falls back to the Vistara Open / cached catalog.
