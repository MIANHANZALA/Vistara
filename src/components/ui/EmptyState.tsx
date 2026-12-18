import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import { Panel } from './Surface'

interface EmptyStateProps {
  icon: LucideIcon
  title: string
  description: string
  action?: ReactNode
}

export default function EmptyState({ icon: Icon, title, description, action }: EmptyStateProps) {
  return (
    <Panel className="flex flex-col items-center justify-center px-6 py-14 text-center">
      <div className="flex size-12 items-center justify-center rounded-2xl border border-line-2 bg-raised text-fg-2">
        <Icon className="size-5" />
      </div>
      <h3 className="mt-4 font-display text-[17px] font-bold tracking-[-0.02em] text-fg">
        {title}
      </h3>
      <p className="mt-1.5 max-w-sm text-[13px] text-fg-3">{description}</p>
      {action && <div className="mt-5">{action}</div>}
    </Panel>
  )
}
