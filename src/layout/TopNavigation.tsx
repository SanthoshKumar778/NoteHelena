import { Tooltip } from "../components/controls";
import { navigation, type PageId } from "./navigation";

export function TopNavigation({ page, compact }: { page: PageId; compact: boolean }) {
  return (
    <nav id="main-navigation" aria-label="Main navigation" className="top-nav" data-compact={compact}>
      {navigation.map(({ id, title, icon: Icon }) => {
        const link = (
          <a
            href={`#${id}`}
            aria-label={compact ? title : undefined}
            aria-current={id === page ? "page" : undefined}
            className="top-nav-link"
          >
            <Icon aria-hidden="true" size={16} strokeWidth={1.65} className="shrink-0" />
            {!compact && title}
          </a>
        );

        return compact ? <Tooltip key={id} label={title}>{link}</Tooltip> : <span key={id}>{link}</span>;
      })}
    </nav>
  );
}
