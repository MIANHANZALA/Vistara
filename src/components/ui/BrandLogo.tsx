import { cn } from '../../lib/cn'

interface BrandLogoProps {
  size?: number
  subtitle?: string
  showWordmark?: boolean
  className?: string
}

export default function BrandLogo({
  size = 30,
  subtitle = 'Wallpaper Engine',
  showWordmark = true,
  className,
}: BrandLogoProps) {
  return (
    <div className={cn('inline-flex items-center gap-2.5 select-none', className)}>
      <span
        style={{ width: size, height: size }}
        className="inline-flex shrink-0 items-center justify-center rounded-[10px] border border-line-2 bg-raised text-fg shadow-card"
      >
        <svg viewBox="0 0 64 64" className="size-[68%]" fill="none" aria-hidden="true">
          <rect
            x="10"
            y="12"
            width="44"
            height="40"
            rx="10"
            stroke="currentColor"
            strokeOpacity="0.26"
            strokeWidth="2.5"
          />
          <path
            d="M20 23.5L32 43L44 23.5"
            stroke="currentColor"
            strokeWidth="4.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <path
            d="M27.5 23.5L32 31L36.5 23.5"
            stroke="currentColor"
            strokeOpacity="0.45"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </span>
      {showWordmark && (
        <div className="leading-tight">
          <span className="block font-display text-[15.5px] font-bold tracking-[-0.025em] text-fg">
            Vistara
          </span>
          {subtitle && (
            <span className="block text-[10.5px] font-medium text-fg-3">{subtitle}</span>
          )}
        </div>
      )}
    </div>
  )
}
