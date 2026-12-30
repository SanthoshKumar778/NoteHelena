import { Moon, PanelLeftClose, PanelLeftOpen, Sun } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { Button, Tooltip } from "../components/controls";
import { useSidebar, type Theme } from "../lib/preferences";
import { Sidebar } from "./Sidebar";
import type { PageId } from "./navigation";

type Props = {
  page: { id: PageId; title: string };
  theme: Theme;
  setTheme: (theme: Theme) => void;
  children: ReactNode;
};

export function AppShell({ page, theme, setTheme, children }: Props) {
  const { collapsed, toggleSidebar } = useSidebar();
  const scroller = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const lastPage = useRef(page.id);

  useEffect(() => {
    if (lastPage.current === page.id) return;
    lastPage.current = page.id;
    scroller.current?.scrollTo(0, 0);
    heading.current?.focus({ preventScroll: true });
  }, [page.id]);

  const toggleLabel = collapsed ? "Expand sidebar" : "Collapse sidebar";
  const themeLabel = theme === "dark" ? "Use light theme" : "Use dark theme";
  const SidebarIcon = collapsed ? PanelLeftOpen : PanelLeftClose;
  const ThemeIcon = theme === "dark" ? Sun : Moon;

  return (
    <div className="flex h-dvh overflow-hidden">
      <Sidebar activePage={page.id} collapsed={collapsed} />
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="z-10 flex h-16 shrink-0 items-center gap-3 border-b border-line bg-ivory px-3 sm:px-5">
          <Tooltip label={toggleLabel}>
            <Button
              aria-label={toggleLabel}
              aria-controls="app-sidebar"
              aria-expanded={!collapsed}
              variant="ghost"
              iconOnly
              onClick={toggleSidebar}
            >
              <SidebarIcon size={19} aria-hidden="true" />
            </Button>
          </Tooltip>
          <h1 ref={heading} tabIndex={-1} className="min-w-0 flex-1 text-base font-semibold">{page.title}</h1>
          <Tooltip label={themeLabel}>
            <Button
              aria-label={themeLabel}
              variant="secondary"
              iconOnly
              onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
            >
              <ThemeIcon size={17} aria-hidden="true" />
            </Button>
          </Tooltip>
        </header>
        <main ref={scroller} className="@container min-h-0 min-w-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-360 p-4 @xl:p-6 @4xl:p-8">{children}</div>
        </main>
      </div>
    </div>
  );
}
