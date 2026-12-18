import type { ElementType, HTMLAttributes, ReactNode } from 'react'
import { cn } from '../../lib/cn'

interface PanelProps extends HTMLAttributes<HTMLElement> {
  as?: ElementType
  children: ReactNode
}

export function Panel({ as: Tag = 'section', className, children, ...props }: PanelProps) {
  return (
    <Tag className={cn('card rounded-card', className)} {...props}>
      {children}
    </Tag>
  )
}

interface PanelHeaderProps {
  eyebrow?: string
  title: string
  action?: ReactNode
  className?: string
}

export function PanelHeader({ eyebrow, title, action, className }: PanelHeaderProps) {
  return (
    <div className={cn('relative flex items-center justify-between gap-3 px-5 pt-5 pb-2', className)}>
      <div className="min-w-0">
        {eyebrow && <p className="kicker">{eyebrow}</p>}
        <h2 className="mt-0.5 font-display text-[17px] font-bold tracking-[-0.02em] text-fg">
          {title}
        </h2>
      </div>
      {action}
    </div>
  )
}
