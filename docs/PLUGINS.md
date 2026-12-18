# Vistara Plugin & Scripting Guide

Plugins live under `%LOCALAPPDATA%\Vistara\plugins\<plugin-id>\` and must include a `vistara-plugin.json` manifest:

```json
{
  "id": "my-shader-wallpaper",
  "name": "My Shader Wallpaper",
  "version": "1.0.0",
  "apiVersion": "1.0",
  "author": "Your Name",
  "kind": "html",
  "entry": "index.html",
  "permissions": ["mouse_input", "system_metrics"],
  "description": "Custom interactive wallpaper"
}
```

## Security Restrictions
- Only `mouse_input`, `system_metrics`, and `audio_reactive` permissions are allowed.
- Requests for filesystem, shell, or unrestricted network permissions are rejected at discovery time.
- Entry paths are validated with `safe_join` to block `..` traversal or absolute paths.
- Compatibility requires `apiVersion` major `1`.
