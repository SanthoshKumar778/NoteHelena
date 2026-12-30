import { useEffect, useRef, type ReactNode } from "react";
import { Button } from "../../components/controls";

export function BackupConfirmation({ title, children, action, onConfirm, onCancel }: {
  title: string;
  children: ReactNode;
  action: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
    cancel.current?.focus();
    const opened = dialog.current;
    return () => opened?.close();
  }, []);

  return (
    <dialog ref={dialog} aria-labelledby="backup-confirmation-title" className="backup-confirmation paper-panel"
      onCancel={(event) => { event.preventDefault(); onCancel(); }}>
      <h2 id="backup-confirmation-title" className="section-title">{title}</h2>
      <div className="my-4 space-y-2 text-sm text-muted">{children}</div>
      <div className="flex flex-wrap gap-2">
        <Button variant="danger" onClick={onConfirm}>{action}</Button>
        <Button ref={cancel} onClick={onCancel}>Cancel</Button>
      </div>
    </dialog>
  );
}
