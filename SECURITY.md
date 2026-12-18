# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| `1.0.x` | Yes |
| `< 1.0.0` | No (upgrade to `1.0.0`) |

## Reporting a Vulnerability
Please report security issues **privately** by opening a **GitHub Security Advisory** on the repository's **Security** tab. Do **not** open public GitHub issues for active or unpatched vulnerabilities.

Include:
- A clear description of the vulnerability and affected component
- Steps or a minimal proof-of-concept to reproduce
- Potential impact (e.g., path traversal, IPC validation bypass, plugin sandbox escape)

## Security Architecture Boundaries
- **Downloads & Imports**: Remote assets stream to deterministic `.part` files, validate magic bytes (`JPEG`, `PNG`, `WebP`, `BMP`, `MP4`, `WebM`), verify SHA-256 checksums, and enforce `safe_join` path-traversal protection. Cache pruning and cache-clear commands explicitly skip `imported_wallpapers`.
- **Plugins**: Manifests (`vistara-plugin.json`) are validated against a strict capability allowlist (`mouse_input`, `system_metrics`, `audio_reactive`). Filesystem, shell, and network permissions, as well as symlinks escaping the plugin directory, are rejected.
- **IPC**: All Tauri commands validate paths, identifiers, and numeric bounds in Rust before touching the filesystem, registry, or Win32 APIs.
