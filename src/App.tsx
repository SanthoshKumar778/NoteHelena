import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { AppShell } from "./layout/AppShell";
import { currentPage } from "./layout/navigation";
import { useTheme } from "./lib/preferences";
import { getStorageStatus } from "./lib/storage";
import { CalendarPage } from "./pages/calendar/CalendarPage";
import { Dashboard } from "./pages/Dashboard";
import { ModulePage } from "./pages/ModulePage";
import { Settings, type StorageState } from "./pages/Settings";

export default function App() {
  const [page, setPage] = useState(currentPage);
  const [visitedCalendar, setVisitedCalendar] = useState(() => currentPage().id === "calendar");
  const [storage, setStorage] = useState<StorageState>(() =>
    isTauri() ? { state: "loading" } : { state: "browser" },
  );
  const { theme, setTheme } = useTheme();

  useEffect(() => {
    function onHashChange() {
      const next = currentPage();
      if (next.id === "calendar") setVisitedCalendar(true);
      setPage(next);
    }
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useEffect(() => {
    const title = `${page.title} · NoteHelena`;
    document.title = title;
    if (isTauri()) void getCurrentWindow().setTitle(title).catch(console.error);
  }, [page.title]);

  useEffect(() => {
    if (!isTauri()) return;

    let active = true;
    getStorageStatus().then(
      (status) => { if (active) setStorage({ state: "ready", status }); },
      (error: Error) => { if (active) setStorage({ state: "error", message: error.message }); },
    );
    return () => { active = false; };
  }, []);

  return (
    <AppShell page={page} theme={theme} setTheme={setTheme}>
      {storage.state === "error" && page.id !== "settings" && (
        <p role="alert" className="mb-4 rounded-control border border-error p-3 text-sm text-error">{storage.message}</p>
      )}
      {visitedCalendar && <CalendarPage active={page.id === "calendar"} />}
      {page.id === "calendar" ? null : page.id === "dashboard" ? <Dashboard /> :
        page.id === "settings" ? <Settings theme={theme} setTheme={setTheme} storage={storage} /> :
        <ModulePage id={page.id} icon={page.icon} />}
    </AppShell>
  );
}
