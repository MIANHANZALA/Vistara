# Security Policy

## Reporting a Vulnerability
Please report security issues privately by opening a GitHub Security Advisory or contacting the maintainers directly. Do not open public issues for active vulnerabilities.

## Security Boundaries
- **Downloads**: All remote assets are streamed to `.part` temporary files, validated against magic bytes (`JPEG`, `PNG`, `WebP`, `BMP`, `MP4`, `WebM`), hashed with SHA-256, and protected against path traversal (`safe_join`).
- **Plugins**: Manifests are validated against an allowlist (`mouse_input`, `system_metrics`, `audio_reactive`). Filesystem, shell, and network permissions are rejected.
- **IPC**: All Tauri commands validate paths, identifiers, and numeric bounds on the Rust side.
