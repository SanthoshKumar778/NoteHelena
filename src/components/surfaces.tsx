import type { ComponentProps } from "react";
import type { LucideIcon } from "lucide-react";

export function Card({ className = "", ...props }: ComponentProps<"section">) {
  return (
    <section className={`min-w-0 rounded-panel border border-line bg-ivory shadow-panel ${className}`} {...props} />
  );
}

export function Badge({ className = "", ...props }: ComponentProps<"span">) {
  return (
    <span className={`inline-flex items-center gap-1.5 rounded-full bg-sage px-2.5 py-1 text-xs font-semibold text-forest ${className}`} {...props} />
  );
}

export function EmptyState({
  icon: Icon, title, description, className = "",
}: { icon: LucideIcon; title: string; description: string; className?: string }) {
  return (
    <div className={`grid min-w-0 place-items-center content-center gap-2 px-4 py-5 text-center ${className}`}>
      <span className="grid size-9 place-items-center rounded-control bg-sage text-forest">
        <Icon aria-hidden="true" size={17} strokeWidth={1.7} />
      </span>
      <p className="text-sm font-semibold">{title}</p>
      <p className="max-w-60 text-xs leading-relaxed text-muted-ink">{description}</p>
    </div>
  );
}
