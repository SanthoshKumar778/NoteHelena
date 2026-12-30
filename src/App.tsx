import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";
import { AppShell } from "./layout/AppShell";
import { currentPage } from "./layout/navigation";
import { useTheme } from "./lib/preferences";
import { getStorageStatus } from "./lib/storage";
import { getDashboardOverview, useProductivityQuery, type Grain } from "./lib/productivity";
import { ActivityHistory } from "./pages/ActivityHistory";
import { Analytics } from "./pages/Analytics";
import { Goals } from "./pages/Goals";
import { CalendarPage } from "./pages/calendar/CalendarPage";
import { Dashboard } from "./pages/Dashboard";
import { todayKey } from "./pages/calendar/dates";
import { Settings, type StorageState } from "./pages/Settings";

export default function App() {
  const [page, setPage] = useState(currentPage);
  const [visitedCalendar, setVisitedCalendar] = useState(() => currentPage().id === "calendar");
  const [visitedHistory, setVisitedHistory] = useState(() => currentPage().id === "activity");
  const [storage, setStorage] = useState<StorageState>(() =>
    isTauri() ? { state: "loading" } : { state: "browser" },
  );
  const { theme, setTheme } = useTheme();
  const [today, setToday] = useState(todayKey);
  const [journalRevision, setJournalRevision] = useState(0);
  const onJournalChange = useCallback(() => setJournalRevision((revision) => revision + 1), []);
  const [historyRevision, setHistoryRevision] = useState(0);
  const onHistoryChange = useCallback(() => {
    setHistoryRevision((revision) => revision + 1);
    onJournalChange();
  }, [onJournalChange]);
  const [goalRevision, setGoalRevision] = useState(0);
  const [habitRevision, setHabitRevision] = useState(0);
  const onHabitChange = () => setHabitRevision((revision) => revision + 1);
  const onGoalChange = () => setGoalRevision((revision) => revision + 1);
  const [activityRequest, setActivityRequest] = useState(0);
  const [chosenDate, setAnchor] = useState<string | null>(null);
  const [grain, setGrain] = useState<Grain>("week");
  const anchor = chosenDate && chosenDate <= today ? chosenDate : today;
  const loadDashboard = useCallback(() => getDashboardOverview(today, anchor, grain), [today, anchor, grain]);
  const dashboard = useProductivityQuery(loadDashboard, page.id === "dashboard", journalRevision + goalRevision);
  const explorer = { today, anchor, grain, setAnchor, setGrain, ...dashboard };

  function addTodayActivity() {
    setActivityRequest((request) => request + 1);
    window.location.hash = "calendar";
  }

  useEffect(() => {
    const refreshDate = () => setToday(todayKey());
    const timer = window.setInterval(refreshDate, 30_000);
    window.addEventListener("focus", refreshDate);
    return () => { window.clearInterval(timer); window.removeEventListener("focus", refreshDate); };
  }, []);

  useEffect(() => {
    function onHashChange() {
      const next = currentPage();
      if (next.id === "calendar") setVisitedCalendar(true);
      if (next.id === "activity") setVisitedHistory(true);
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
      {visitedCalendar && <CalendarPage active={page.id === "calendar"} addRequest={activityRequest} historyRevision={historyRevision} onChange={onJournalChange} />}
      {page.id === "dashboard" && <Dashboard {...explorer} onAddActivity={addTodayActivity} onGoalSaved={onGoalChange} habitRevision={habitRevision} onHabitChange={onHabitChange} />}
      {page.id === "analytics" && <Analytics today={today} revision={journalRevision + goalRevision} />}
      {visitedHistory && <ActivityHistory active={page.id === "activity"} revision={journalRevision} onChange={onHistoryChange} />}
      {page.id === "goals" && <Goals today={today} revision={goalRevision} onChange={onGoalChange} habitRevision={habitRevision} onHabitChange={onHabitChange} />}
      {page.id === "settings" && <Settings theme={theme} setTheme={setTheme} storage={storage} />}
    </AppShell>
  );
}
