import { CheckCircle2, Info, X } from 'lucide-react'
import type { ToastMessage } from '../../types/vistara'
import { cn } from '../../lib/cn'

interface ToastContainerProps {
  toasts: ToastMessage[]
  onDismiss: (id: string) => void
}

export default function ToastContainer({ toasts, onDismiss }: ToastContainerProps) {
  if (toasts.length === 0) return null

  return (
    <div className="pointer-events-none fixed right-4 bottom-4 z-50 flex flex-col gap-2">
      {toasts.map((t) => (
        <div
          key={t.id}
          className={cn(
            'glass animate-toast-in pointer-events-auto flex min-w-[270px] max-w-[360px] items-start gap-2.5 rounded-2xl border border-line-2 px-3.5 py-2.5 shadow-pop [--g-glass:var(--g-glass-strong)]'
          )}
        >
          {t.tone === 'success' ? (
            <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-ok" />
          ) : (
            <Info className="mt-0.5 size-4 shrink-0 text-fg-2" />
          )}
          <div className="min-w-0 flex-1">
            <p className="text-[12.5px] font-semibold text-fg">{t.title}</p>
            {t.detail && <p className="mt-0.5 text-[11.5px] text-fg-3">{t.detail}</p>}
          </div>
          <button
            type="button"
            onClick={() => onDismiss(t.id)}
            className="cursor-pointer rounded-lg p-1 text-fg-3 transition-colors hover:bg-[var(--g-ghost-hover)] hover:text-fg"
            aria-label="Dismiss notification"
          >
            <X className="size-3.5" />
          </button>
        </div>
      ))}
    </div>
  )
}
