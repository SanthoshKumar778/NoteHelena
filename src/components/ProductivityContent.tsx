import { Database } from "lucide-react";
import type { ReactNode } from "react";
import type { QueryResult } from "../lib/productivity";
import { Button } from "./controls";
import { EmptyState } from "./surfaces";

export function ProductivityContent<T>({
  result, retry, children,
}: { result: QueryResult<T>; retry: () => void; children: (data: T) => ReactNode }) {
  if (result.status === "ready") return children(result.data);
  if (result.status === "desktop") {
    return <EmptyState icon={Database} title="Desktop storage required" description="Open NoteHelena on your desktop to see your saved data." />;
  }
  if (result.status === "error") {
    return (
      <div className="space-y-3">
        <p role="alert" className="inline-alert">{result.message}</p>
        <Button onClick={retry}>Retry loading</Button>
      </div>
    );
  }
  return <p role="status" className="py-4 text-sm text-muted">Loading productivity data…</p>;
}
