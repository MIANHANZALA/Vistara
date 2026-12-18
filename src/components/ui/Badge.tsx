import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'

type BadgeTone = 'neutral' | 'live' | 'ok' | 'info' | 'warn'

const TONES: Record<BadgeTone, string> = {
  neutral: 'border-line-2 bg-bg/70 text-fg-2',
  live: 'border-ok/35 bg-ok/12 text-ok',
  ok: 'border-ok/35 bg-ok/12 text-ok',
  info: 'border-info/35 bg-info/12 text-info',
  warn: 'border-warn/35 bg-warn/12 text-warn',
}

interface BadgeProps {
  tone?: BadgeTone
  className?: string
  children: ReactNode
}

export default function Badge({ tone = 'neutral', className, children }: BadgeProps) {
  return (
    <span
      className={cn(
        'inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 font-mono text-[10.5px] font-medium tracking-tight backdrop-blur-md',
        TONES[tone],
        className
      )}
    >
      {children}
    </span>
  )
}
