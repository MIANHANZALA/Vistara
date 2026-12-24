import { describe, expect, it } from 'vitest'
import { WALLPAPERS } from '../../data/catalog'
import { filterWallpapers } from '../filterWallpapers'
import { CUSTOM_LIMITS, estimateCustomSizeMb, parseClampedDimension } from '../../components/ui/QualitySelector'
import { defaultCustomization, formatQualityLabel, makeCacheKey } from '../../state/VistaraContext'
import { computeDropdownPosition } from '../../components/ui/Select'
import { isLocalWallpaper } from '../../components/wallpaper/WallpaperMedia'
import { safeFiniteNumber, validatePresetJson } from '../presetSchema'
import type { QualityTier } from '../../types/vistara'

describe('Vistara core frontend helpers', () => {
  it('filters wallpapers by kind, aspect ratio, and query', () => {
    const liveOnly = filterWallpapers(
      WALLPAPERS,
      {
        query: '',
        kind: 'all',
        category: 'All',
        aspectRatio: 'all',
        minResolution: 'all',
        sort: 'trending',
        provider: 'all',
      },
      'live'
    )
    expect(liveOnly.length).toBeGreaterThan(0)
    expect(liveOnly.every((w) => w.kind === 'live')).toBe(true)

    const ultrawide = filterWallpapers(WALLPAPERS, {
      query: 'fjord',
      kind: 'all',
      category: 'All',
      aspectRatio: '21:9',
      minResolution: 'all',
      sort: 'trending',
      provider: 'all',
    })
    expect(ultrawide.length).toBe(1)
    expect(ultrawide[0].id).toBe('nordic-fjord-mist')
  })

  it('estimates custom quality size proportionally without returning zero', () => {
    const mb1080 = estimateCustomSizeMb({ width: 1920, height: 1080, fps: 30 }, 100, true)
    const mb4k = estimateCustomSizeMb({ width: 3840, height: 2160, fps: 60 }, 100, true)
    expect(mb1080).toBeGreaterThanOrEqual(4)
    expect(mb4k).toBe(100)
    expect(mb1080).toBeLessThan(mb4k)
  })

  it('formats quality labels and cache keys deterministically', () => {
    expect(formatQualityLabel('live-1080')).toBe('Live 1080')
    expect(formatQualityLabel('2k')).toBe('2K')
    expect(formatQualityLabel('4k')).toBe('4K')
    expect(formatQualityLabel('custom', { width: 3440, height: 1440, fps: 60 })).toBe(
      'Custom 3440×1440'
    )
    expect(makeCacheKey('obsidian-ridges', '4k')).toBe('obsidian-ridges::4k')
    expect(
      makeCacheKey('obsidian-ridges', 'custom', { width: 2560, height: 1080, fps: 60 })
    ).toBe('obsidian-ridges::custom::2560x1080@60')
  })

  it('creates clean default customization presets', () => {
    const preset = defaultCustomization('obsidian-ridges')
    expect(preset.wallpaperId).toBe('obsidian-ridges')
    expect(preset.brightness).toBe(1)
    expect(preset.blurPx).toBe(0)
    expect(preset.mouseInteractive).toBe(true)
  })

  it('computes fixed portal dropdown position without viewport clipping', () => {
    const normal = computeDropdownPosition(
      { top: 100, bottom: 132, left: 200, right: 360, width: 160 },
      1280,
      800,
      4
    )
    expect(normal.openUpward).toBe(false)
    expect(normal.top).toBe(138)
    expect(normal.left).toBe(200)

    const nearBottom = computeDropdownPosition(
      { top: 730, bottom: 762, left: 1180, right: 1270, width: 140 },
      1280,
      800,
      5
    )
    expect(nearBottom.openUpward).toBe(true)
    expect(nearBottom.left).toBeLessThanOrEqual(1280 - nearBottom.minWidth - 8)
  })

  it('distinguishes local imported wallpapers from remote catalog wallpapers', () => {
    expect(isLocalWallpaper({ sourceType: 'local', provider: 'local-import' })).toBe(true)
    expect(isLocalWallpaper({ provider: 'local-import' })).toBe(true)
    expect(isLocalWallpaper({ sourceType: 'remote', provider: 'vistara-open' })).toBe(false)
    expect(isLocalWallpaper({ provider: 'wallhaven' })).toBe(false)
    expect(formatQualityLabel('original' as QualityTier)).toBe('Original')
  })

  it('parses and clamps custom resolution and FPS inputs cleanly', () => {
    expect(parseClampedDimension('2560', CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max, 3840)).toBe(2560)
    expect(parseClampedDimension('', CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max, 3840)).toBe(3840)
    expect(parseClampedDimension('100', CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max, 3840)).toBe(640)
    expect(parseClampedDimension('99999', CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max, 3840)).toBe(7680)
    expect(parseClampedDimension(' 1440px ', CUSTOM_LIMITS.height.min, CUSTOM_LIMITS.height.max, 2160)).toBe(1440)
    expect(parseClampedDimension('12', CUSTOM_LIMITS.fps.min, CUSTOM_LIMITS.fps.max, 60)).toBe(15)
    expect(parseClampedDimension('240', CUSTOM_LIMITS.fps.min, CUSTOM_LIMITS.fps.max, 60)).toBe(144)
  })

  it('validates preset JSON strictly and guards finite numbers', () => {
    const defaults = defaultCustomization('wp-1')
    expect(validatePresetJson('not-json', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('[]', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('{"brightness":"bright"}', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('{"blurPx":null}', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('{"overlayText":123}', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('{"unknown":1}', 'wp-1', defaults).ok).toBe(false)
    expect(validatePresetJson('{"brightness":1.2,"unknown":1}', 'wp-1', defaults).ok).toBe(false)

    const valid = validatePresetJson(
      '{"blurPx":12,"brightness":1.2,"muted":false,"overlayText":"Vistara"}',
      'wp-1',
      defaults
    )
    expect(valid.ok).toBe(true)
    if (valid.ok) {
      expect(valid.value.wallpaperId).toBe('wp-1')
      expect(valid.value.blurPx).toBe(12)
      expect(valid.value.muted).toBe(false)
      expect(valid.value.overlayText).toBe('Vistara')
    }

    expect(safeFiniteNumber(undefined, 0)).toBe(0)
    expect(safeFiniteNumber(Number.NaN, 0)).toBe(0)
    expect(safeFiniteNumber(Number.POSITIVE_INFINITY, 0)).toBe(0)
    expect(safeFiniteNumber(42.5, 0)).toBe(42.5)
  })
})
