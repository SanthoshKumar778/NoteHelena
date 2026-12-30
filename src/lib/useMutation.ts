import { useRef, useState } from "react";

export function useMutation(onChange: () => void) {
  const pending = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  async function run(operation: () => Promise<void>) {
    if (pending.current) return false;
    pending.current = true;
    setBusy(true);
    setError(undefined);
    try {
      await operation();
      onChange();
      return true;
    } catch (error) {
      setError(error instanceof Error ? error.message : "Could not save your changes. Try again.");
      return false;
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  return { busy, error, run };
}
