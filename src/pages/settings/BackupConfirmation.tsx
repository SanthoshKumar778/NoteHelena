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
    const trigger = document.activeElement;
    dialog.current?.showModal();
    cancel.current?.focus();
    const opened = dialog.current;
    return () => {
      opened?.close();
      if (trigger instanceof HTMLElement && trigger.isConnected && !trigger.matches(":disabled")) trigger.focus();
      else document.getElementById("recovery-heading")?.focus();
    };
  }, []);

  return (
    <dialog ref={dialog} aria-labelledby="backup-confirmation-title" aria-describedby="backup-confirmation-details" className="backup-confirmation paper-panel"
      onCancel={(event) => { event.preventDefault(); onCancel(); }}>
      <h2 id="backup-confirmation-title" className="section-title">{title}</h2>
      <div id="backup-confirmation-details" className="my-4 space-y-2 text-sm text-muted">{children}</div>
      <div className="flex flex-wrap gap-2">
        <Button variant="danger" onClick={onConfirm}>{action}</Button>
        <Button ref={cancel} onClick={onCancel}>Cancel</Button>
      </div>
    </dialog>
  );
}
