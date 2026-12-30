import type { ComponentProps, ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

export function PageIntro({ children }: { children: ReactNode }) {
  return (
    <header className="page-intro">
      <h1 data-page-heading tabIndex={-1} className="page-title">{children}</h1>
    </header>
  );
}

export function Panel({ className = "", ...props }: ComponentProps<"section">) {
  return <section className={`paper-panel ${className}`} {...props} />;
}

export function Badge({ className = "", ...props }: ComponentProps<"span">) {
  return (
    <span className={`inline-flex items-center gap-1.5 rounded-full border border-rule bg-wash px-2.5 py-1 text-xs font-semibold text-ink ${className}`} {...props} />
  );
}

export function EmptyState({
  icon: Icon, title, description, className = "",
}: { icon: LucideIcon; title: string; description?: string; className?: string }) {
  return (
    <div className={`grid min-w-0 content-center justify-items-start gap-2.5 py-4 ${className}`}>
      <Icon aria-hidden="true" size={24} strokeWidth={1.3} className="text-accent" />
      <p className="font-display text-[1.65rem] leading-tight">{title}</p>
      {description && <p className="max-w-80 text-sm leading-relaxed text-muted">{description}</p>}
    </div>
  );
}
