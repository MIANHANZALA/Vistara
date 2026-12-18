import { Sliders } from 'lucide-react'
import type { CustomQualitySpec, QualityTier } from '../../types/vistara'
import { cn } from '../../lib/cn'

interface QualitySelectorProps {
  value: QualityTier
  onChange: (tier: QualityTier) => void
  customSpec: CustomQualitySpec
  onCustomChange: (spec: CustomQualitySpec) => void
  sizesMb?: Record<Exclude<QualityTier, 'custom'>, number>
  isLive?: boolean
  compact?: boolean
  className?: string
}

const QUALITY_OPTIONS: Array<{ tier: QualityTier; label: string; sub: string }> = [
  { tier: 'live-1080', label: 'Live 1080', sub: '1920×1080' },
  { tier: '2k', label: '2K', sub: '2560×1440' },
  { tier: '4k', label: '4K', sub: '3840×2160' },
  { tier: 'custom', label: 'Custom', sub: 'Manual' },
]

export function estimateCustomSizeMb(
  spec: CustomQualitySpec,
  base4kMb = 36,
  isLive = false
): number {
  const pixelsRatio = (spec.width * spec.height) / (3840 * 2160)
  const fpsFactor = isLive ? spec.fps / 60 : 1
  return Math.max(4, Math.round(base4kMb * pixelsRatio * fpsFactor))
}

export default function QualitySelector({
  value,
  onChange,
  customSpec,
  onCustomChange,
  sizesMb,
  isLive = false,
  compact = false,
  className,
}: QualitySelectorProps) {
  return (
    <div className={cn('space-y-2.5', className)}>
      <div className="grid grid-cols-4 gap-1.5">
        {QUALITY_OPTIONS.map((opt) => {
          const active = value === opt.tier
          const sizeLabel =
            opt.tier === 'custom'
              ? `${estimateCustomSizeMb(customSpec, sizesMb?.['4k'] ?? 32, isLive)} MB`
              : sizesMb
                ? `${sizesMb[opt.tier]} MB`
                : opt.sub

          return (
            <button
              key={opt.tier}
              type="button"
              onClick={() => onChange(opt.tier)}
              className={cn(
                'flex cursor-pointer flex-col items-start rounded-xl border px-2.5 py-2 text-left transition-all duration-250 ease-brand',
                active
                  ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                  : 'border-line bg-bg/40 text-fg-3 hover:border-line-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg-2'
              )}
            >
              <span className="flex items-center gap-1 text-[12px] font-semibold">
                {opt.tier === 'custom' && <Sliders className="size-3" />}
                {opt.label}
              </span>
              {!compact && (
                <span className="mt-0.5 font-mono text-[10px] text-fg-3 tabular-nums">
                  {sizeLabel}
                </span>
              )}
            </button>
          )
        })}
      </div>

      {value === 'custom' && (
        <div className="grid grid-cols-3 gap-2 rounded-xl border border-line bg-bg/55 p-2.5">
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">Width (px)</span>
            <input
              type="number"
              min={1280}
              max={7680}
              step={10}
              value={customSpec.width}
              onChange={(e) =>
                onCustomChange({
                  ...customSpec,
                  width: Math.max(1280, Math.min(7680, Number(e.target.value) || 3840)),
                })
              }
              className="mt-1 h-8 w-full rounded-lg border border-line-2 bg-surface px-2 font-mono text-[12px] text-fg tabular-nums"
            />
          </label>
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">Height (px)</span>
            <input
              type="number"
              min={720}
              max={4320}
              step={10}
              value={customSpec.height}
              onChange={(e) =>
                onCustomChange({
                  ...customSpec,
                  height: Math.max(720, Math.min(4320, Number(e.target.value) || 2160)),
                })
              }
              className="mt-1 h-8 w-full rounded-lg border border-line-2 bg-surface px-2 font-mono text-[12px] text-fg tabular-nums"
            />
          </label>
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">
              {isLive ? 'Target FPS' : 'Scale FPS'}
            </span>
            <input
              type="number"
              min={24}
              max={144}
              step={6}
              value={customSpec.fps}
              onChange={(e) =>
                onCustomChange({
                  ...customSpec,
                  fps: Math.max(24, Math.min(144, Number(e.target.value) || 60)),
                })
              }
              className="mt-1 h-8 w-full rounded-lg border border-line-2 bg-surface px-2 font-mono text-[12px] text-fg tabular-nums"
            />
          </label>
        </div>
      )}
    </div>
  )
}
