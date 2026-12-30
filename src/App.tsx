import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";
import { AppShell } from "./layout/AppShell";
import { currentPage } from "./layout/navigation";
import { useTheme } from "./lib/preferences";
import { getStorageStatus } from "./lib/storage";
import { useJournalOverview } from "./lib/journalOverview";
import { ActivityHistory } from "./pages/ActivityHistory";
import { Analytics } from "./pages/Analytics";
import { Goals } from "./pages/Goals";
import { CalendarPage } from "./pages/calendar/CalendarPage";
import { Dashboard } from "./pages/Dashboard";
import { shiftDay, todayKey } from "./pages/calendar/dates";
import { Settings, type StorageState } from "./pages/Settings";

export default function App() {
  const [page, setPage] = useState(currentPage);
  const [visitedCalendar, setVisitedCalendar] = useState(() => currentPage().id === "calendar");
  const [storage, setStorage] = useState<StorageState>(() =>
    isTauri() ? { state: "loading" } : { state: "browser" },
  );
  const { theme, setTheme } = useTheme();
  const today = todayKey();
  const [journalRevision, setJournalRevision] = useState(0);
  const onJournalChange = useCallback(() => setJournalRevision((revision) => revision + 1), []);
  const showsOverview = page.id === "dashboard" || page.id === "analytics" || page.id === "activity";
  const overview = useJournalOverview(shiftDay(today, -34), shiftDay(today, 1), showsOverview, journalRevision);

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
        <p role="alert" className="inline-alert mb-4">{storage.message}</p>
      )}
      {visitedCalendar && <CalendarPage active={page.id === "calendar"} onChange={onJournalChange} />}
      {page.id === "dashboard" && <Dashboard today={today} {...overview} />}
      {page.id === "analytics" && <Analytics today={today} {...overview} />}
      {page.id === "activity" && <ActivityHistory today={today} {...overview} />}
      {page.id === "goals" && <Goals />}
      {page.id === "settings" && <Settings theme={theme} setTheme={setTheme} storage={storage} />}
    </AppShell>
  );
}
