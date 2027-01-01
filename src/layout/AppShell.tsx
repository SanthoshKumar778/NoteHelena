import { isTauri } from "@tauri-apps/api/core";
import { AlignLeft, ChevronLeft, ChevronRight, Grid2X2, Moon, Sun } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { Button, Tooltip } from "../components/controls";
import { useNavigationDensity, type Theme } from "../lib/preferences";
import { AmbientSmoke } from "./AmbientSmoke";
import { HelenAssistant } from "./HelenAssistant";
import { TopNavigation } from "./TopNavigation";
import type { PageId } from "./navigation";
import { useEdgeNavigation } from "./useEdgeNavigation";
import { WindowControls } from "./WindowControls";

type Props = {
  page: { id: PageId; title: string };
  theme: Theme;
  setTheme: (theme: Theme) => void;
  children: ReactNode;
};

export function AppShell({ page, theme, setTheme, children }: Props) {
  const desktop = isTauri();
  const { compact, toggleDensity } = useNavigationDensity();
  const { handlers: edgeHandlers, preview } = useEdgeNavigation(page.id);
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
      <AmbientSmoke />
      <header className="app-chrome relative z-20 shrink-0">
        <div className="chrome-layout">
          <TopNavigation page={page.id} compact={compact} />
          <div className="chrome-spacer" aria-hidden="true" data-tauri-drag-region={desktop ? "deep" : undefined} />
          <div className="flex shrink-0 items-center gap-1">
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
            <HelenAssistant />
          </div>
          {desktop && <WindowControls />}
        </div>
      </header>
      <main ref={scroller} id="workspace-main" tabIndex={-1} aria-label={page.title} className="workspace-main @container relative min-h-0 min-w-0 flex-1 overflow-y-auto" {...edgeHandlers}>
        <div className="workbench">{children}</div>
      </main>
      {preview && (
        <div className="edge-navigation-hint" data-edge={preview.edge} aria-hidden="true">
          {preview.edge === "left" && <ChevronLeft size={18} />}
          {preview.destination.title}
          {preview.edge === "right" && <ChevronRight size={18} />}
        </div>
      )}
    </div>
  );
}
