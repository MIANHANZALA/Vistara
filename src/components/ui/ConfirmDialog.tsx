import { AlertTriangle } from 'lucide-react'
import Button from './Button'
import Dialog from './Dialog'

interface ConfirmDialogProps {
  open: boolean
  title: string
  description: string
  confirmLabel?: string
  danger?: boolean
  onConfirm: () => void
  onCancel: () => void
}

export default function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel = 'Confirm',
  danger = false,
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  if (!open) return null

  return (
    <Dialog onClose={onCancel} labelledBy="confirm-dialog-title" className="max-w-md p-5">
      <div className="flex items-start gap-3.5">
        <div className="flex size-10 shrink-0 items-center justify-center rounded-2xl border border-line-2 bg-raised text-warn">
          <AlertTriangle className="size-5" />
        </div>
        <div>
          <h3 id="confirm-dialog-title" className="font-display text-[17px] font-bold text-fg">
            {title}
          </h3>
          <p className="mt-1 text-[13px] leading-relaxed text-fg-3">{description}</p>
        </div>
      </div>

      <div className="mt-5 flex items-center justify-end gap-2">
        <Button variant="secondary" size="sm" onClick={onCancel}>
          Cancel
        </Button>
        <Button
          variant={danger ? 'danger' : 'primary'}
          size="sm"
          onClick={() => {
            onConfirm()
            onCancel()
          }}
        >
          {confirmLabel}
        </Button>
      </div>
    </Dialog>
  )
}
