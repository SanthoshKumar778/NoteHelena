import { isTauri } from "@tauri-apps/api/core";
import { AlignLeft, Grid2X2, Moon, Sprout, Sun } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { Button, Tooltip } from "../components/controls";
import { useNavigationDensity, type Theme } from "../lib/preferences";
import { TopNavigation } from "./TopNavigation";
import type { PageId } from "./navigation";
import { WindowTitleBar } from "./WindowTitleBar";

type Props = {
  page: { id: PageId; title: string };
  theme: Theme;
  setTheme: (theme: Theme) => void;
  children: ReactNode;
};

export function AppShell({ page, theme, setTheme, children }: Props) {
  const { compact, toggleDensity } = useNavigationDensity();
  const scroller = useRef<HTMLElement>(null);
  const lastPage = useRef(page.id);

  useEffect(() => {
    if (lastPage.current === page.id) return;
    lastPage.current = page.id;
    const main = scroller.current;
    if (!main) return;
    main.scrollTo(0, 0);
    const focusHeading = () => {
      const heading = [...main.querySelectorAll<HTMLElement>("[data-page-heading]")]
        .find((candidate) => !candidate.closest("[hidden]") && candidate.getClientRects().length > 0);
      heading?.focus({ preventScroll: true });
      return Boolean(heading);
    };
    if (focusHeading()) return;
    const observer = new MutationObserver(() => {
      if (focusHeading()) observer.disconnect();
    });
    observer.observe(main, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden", "style"] });
    return () => observer.disconnect();
  }, [page.id]);

  const densityLabel = compact ? "Show navigation labels" : "Use compact navigation";
  const themeLabel = theme === "dark" ? "Use light theme" : "Use dark theme";
  const DensityIcon = compact ? AlignLeft : Grid2X2;
  const ThemeIcon = theme === "dark" ? Sun : Moon;

  return (
    <div className="workspace">
      <a className="skip-workspace" href="#workspace-main" onClick={(event) => {
        event.preventDefault();
        scroller.current?.focus();
      }}>Skip to workspace</a>
      <div className="ambient-fog" aria-hidden="true"><span /><span /><span /></div>
      <header className="app-chrome relative z-20 shrink-0">
        {isTauri() && <WindowTitleBar title={`${page.title} · NoteHelena`} />}
        <div className="chrome-layout mx-auto max-w-360 px-[clamp(0.8rem,2.7vw,2.5rem)]">
          <a href="#dashboard" aria-label="NoteHelena home" className="flex w-fit min-w-0 items-center gap-2.5 [grid-area:brand]">
            <span className="grid size-9 shrink-0 place-items-center rounded-control border border-caramel/55 bg-mocha text-latte">
              <Sprout aria-hidden="true" size={19} strokeWidth={1.65} />
            </span>
            <span className="font-display text-[1.85rem] leading-none tracking-[-0.025em]">NoteHelena</span>
          </a>
          <TopNavigation page={page.id} compact={compact} />
          <div className="flex items-center justify-end gap-1 [grid-area:controls]">
            <Tooltip label={densityLabel} align="end">
              <Button aria-label={densityLabel} aria-controls="main-navigation" variant="chrome" iconOnly onClick={toggleDensity}>
                <DensityIcon size={17} aria-hidden="true" />
              </Button>
            </Tooltip>
            <Tooltip label={themeLabel} align="end">
              <Button aria-label={themeLabel} variant="chrome" iconOnly onClick={() => setTheme(theme === "dark" ? "light" : "dark")}>
                <ThemeIcon size={17} aria-hidden="true" />
              </Button>
            </Tooltip>
          </div>
        </div>
      </header>
      <main ref={scroller} id="workspace-main" tabIndex={-1} aria-label={page.title} className="@container relative min-h-0 min-w-0 flex-1 overflow-y-auto">
        <div className="workbench">{children}</div>
      </main>
    </div>
  );
}
