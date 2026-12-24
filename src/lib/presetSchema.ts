import type { WallpaperCustomization } from '../types/vistara'

function isFiniteNumber(v: unknown): v is number {
  return typeof v === 'number' && Number.isFinite(v)
}

function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v))
}

const VALID_KEYS = new Set([
  'wallpaperId',
  'blurPx',
  'brightness',
  'contrast',
  'saturation',
  'hueDeg',
  'speed',
  'parallaxStrength',
  'particleCount',
  'mouseInteractive',
  'volume',
  'muted',
  'overlayText',
  'overlayOpacity',
])

export function validatePresetJson(
  rawText: string,
  wallpaperId: string,
  defaults: WallpaperCustomization
): { ok: true; value: WallpaperCustomization } | { ok: false; error: string } {
  let parsed: unknown
  try {
    parsed = JSON.parse(rawText)
  } catch {
    return { ok: false, error: 'Clipboard does not contain valid JSON.' }
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    return { ok: false, error: 'Preset JSON must be an object.' }
  }
  const obj = parsed as Record<string, unknown>
  const unknown = Object.keys(obj).find((key) => !VALID_KEYS.has(key))
  if (unknown) return { ok: false, error: `Unknown preset field "${unknown}".` }
  const knownCount = Object.keys(obj).filter((k) => VALID_KEYS.has(k)).length
  if (knownCount === 0) {
    return { ok: false, error: 'JSON object contains no recognized Vistara preset fields.' }
  }

  const num = (
    key: string,
    min: number,
    max: number,
    fallback: number
  ): { ok: true; v: number } | { ok: false; err: string } => {
    if (!(key in obj)) return { ok: true, v: fallback }
    const val = obj[key]
    if (!isFiniteNumber(val)) {
      return { ok: false, err: `Field "${key}" must be a finite number.` }
    }
    return { ok: true, v: clamp(val, min, max) }
  }

  const bool = (
    key: string,
    fallback: boolean
  ): { ok: true; v: boolean } | { ok: false; err: string } => {
    if (!(key in obj)) return { ok: true, v: fallback }
    const val = obj[key]
    if (typeof val !== 'boolean') {
      return { ok: false, err: `Field "${key}" must be a boolean.` }
    }
    return { ok: true, v: val }
  }

  const blurPx = num('blurPx', 0, 40, defaults.blurPx)
  if (!blurPx.ok) return { ok: false, error: blurPx.err }
  const brightness = num('brightness', 0.2, 2.0, defaults.brightness)
  if (!brightness.ok) return { ok: false, error: brightness.err }
  const contrast = num('contrast', 0.2, 2.0, defaults.contrast)
  if (!contrast.ok) return { ok: false, error: contrast.err }
  const saturation = num('saturation', 0, 3.0, defaults.saturation)
  if (!saturation.ok) return { ok: false, error: saturation.err }
  const hueDeg = num('hueDeg', -180, 180, defaults.hueDeg)
  if (!hueDeg.ok) return { ok: false, error: hueDeg.err }
  const speed = num('speed', 0.25, 4.0, defaults.speed)
  if (!speed.ok) return { ok: false, error: speed.err }
  const parallaxStrength = num('parallaxStrength', 0, 2.0, defaults.parallaxStrength)
  if (!parallaxStrength.ok) return { ok: false, error: parallaxStrength.err }
  const particleCount = num('particleCount', 0, 300, defaults.particleCount)
  if (!particleCount.ok) return { ok: false, error: particleCount.err }
  const volume = num('volume', 0, 1, defaults.volume)
  if (!volume.ok) return { ok: false, error: volume.err }
  const overlayOpacity = num('overlayOpacity', 0, 1, defaults.overlayOpacity)
  if (!overlayOpacity.ok) return { ok: false, error: overlayOpacity.err }

  const muted = bool('muted', defaults.muted)
  if (!muted.ok) return { ok: false, error: muted.err }
  const mouseInteractive = bool('mouseInteractive', defaults.mouseInteractive)
  if (!mouseInteractive.ok) return { ok: false, error: mouseInteractive.err }

  let overlayText = defaults.overlayText
  if ('overlayText' in obj) {
    if (typeof obj.overlayText !== 'string' || obj.overlayText.length > 200) {
      return { ok: false, error: 'Field "overlayText" must be a string (max 200 chars).' }
    }
    overlayText = obj.overlayText
  }

  return {
    ok: true,
    value: {
      wallpaperId,
      blurPx: blurPx.v,
      brightness: brightness.v,
      contrast: contrast.v,
      saturation: saturation.v,
      hueDeg: hueDeg.v,
      speed: speed.v,
      parallaxStrength: parallaxStrength.v,
      particleCount: Math.round(particleCount.v),
      mouseInteractive: mouseInteractive.v,
      volume: volume.v,
      muted: muted.v,
      overlayText,
      overlayOpacity: overlayOpacity.v,
    },
  }
}

export function safeFiniteNumber(value: unknown, fallback = 0): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback
}
