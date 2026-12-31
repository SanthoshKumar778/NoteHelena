import { invoke, isTauri } from "@tauri-apps/api/core";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { ActivityLeaveProvider, UnsavedActivityDialog, useActivityLeaveController } from "./lib/activityLeave";
import { AppShell } from "./layout/AppShell";
import { currentPage } from "./layout/navigation";
import { useTheme } from "./lib/preferences";
import { backupProgressLabels, getBackupProgress, type BackupProgress } from "./lib/backups";
import { getStorageStatus } from "./lib/storage";
import { getDashboardOverview, useProductivityQuery, type Grain } from "./lib/productivity";
import { CalendarPage } from "./pages/calendar/CalendarPage";
import { Dashboard } from "./pages/Dashboard";
import { todayKey } from "./pages/calendar/dates";
import type { StorageState } from "./pages/Settings";

const ActivityHistory = lazy(() => import("./pages/ActivityHistory").then((module) => ({ default: module.ActivityHistory })));
const Analytics = lazy(() => import("./pages/Analytics").then((module) => ({ default: module.Analytics })));
const Goals = lazy(() => import("./pages/Goals").then((module) => ({ default: module.Goals })));
const Settings = lazy(() => import("./pages/Settings").then((module) => ({ default: module.Settings })));
const loadingPage = <p role="status" className="py-4 text-sm text-muted">Opening workspace…</p>;

export default function App() {
  const { context, canLeave, hasDirtyEdit, request, error: closeError } = useActivityLeaveController();
  const [page, setPage] = useState(currentPage);
  const acceptedPage = useRef(page);
  const navigating = useRef(false);
  const [visitedCalendar, setVisitedCalendar] = useState(() => currentPage().id === "calendar");
  const [visitedHistory, setVisitedHistory] = useState(() => currentPage().id === "activity");
  const [storage, setStorage] = useState<StorageState>(() =>
    isTauri() ? { state: "loading" } : { state: "browser" },
  );
  const [startupStage, setStartupStage] = useState<BackupProgress["stage"]>(null);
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
  const onHabitChange = useCallback(() => setHabitRevision((revision) => revision + 1), []);
  const onGoalChange = useCallback(() => setGoalRevision((revision) => revision + 1), []);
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
    function show(next: ReturnType<typeof currentPage>) {
      acceptedPage.current = next;
      if (next.id === "calendar") setVisitedCalendar(true);
      if (next.id === "activity") setVisitedHistory(true);
      setPage(next);
    }

    function onHashChange() {
      const next = currentPage();
      if (next.id === acceptedPage.current.id) return;
      if (!navigating.current && !hasDirtyEdit()) { show(next); return; }
      window.history.replaceState(null, "", `#${acceptedPage.current.id}`);
      if (navigating.current) return;
      navigating.current = true;
      void canLeave().then((allowed) => {
        if (!allowed) return;
        window.history.pushState(null, "", `#${next.id}`);
        show(next);
      }).finally(() => { navigating.current = false; });
    }
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, [canLeave, hasDirtyEdit]);

  useEffect(() => {
    const title = `${page.title} · NoteHelena`;
    document.title = title;
    if (isTauri()) void invoke("set_page_title", { page: page.id }).catch(() => {});
  }, [page.id, page.title]);

  useEffect(() => {
    if (!isTauri()) return;

    let active = true;
    getStorageStatus().then(
      (status) => { if (active) setStorage({ state: "ready", status }); },
      (error: Error) => { if (active) setStorage({ state: "error", message: error.message }); },
    );
    return () => { active = false; };
  }, []);

  useEffect(() => {
    if (storage.state !== "loading") return;
    let active = true;
    let timer: number | undefined;
    async function update() {
      try {
        const progress = await getBackupProgress();
        if (active) setStartupStage(progress.stage);
      } catch {
        // Storage status reports startup failures.
      } finally {
        if (active) timer = window.setTimeout(() => { void update(); }, 600);
      }
    }
    void update();
    return () => { active = false; window.clearTimeout(timer); };
  }, [storage.state]);

  return (
    <ActivityLeaveProvider value={context}>
      <AppShell page={page} theme={theme} setTheme={setTheme}>
        {request && <UnsavedActivityDialog request={request} />}
        {closeError && <p role="alert" className="inline-alert">{closeError}</p>}
        {storage.state === "loading" && startupStage && (
          <p role="status" className="inline-alert mb-4">
            {backupProgressLabels[startupStage]} Keep NoteHelena open while recovery finishes.
          </p>
        )}
        {storage.state === "error" && page.id !== "settings" && (
          <p role="alert" className="inline-alert mb-4">{storage.message}</p>
        )}
        {visitedCalendar && <CalendarPage active={page.id === "calendar"} addRequest={activityRequest} historyRevision={historyRevision} onChange={onJournalChange} />}
        {page.id === "dashboard" && <Dashboard {...explorer} onAddActivity={addTodayActivity} onGoalSaved={onGoalChange} habitRevision={habitRevision} onHabitChange={onHabitChange} />}
        {visitedHistory && <Suspense fallback={page.id === "activity" ? loadingPage : null}>
          <ActivityHistory active={page.id === "activity"} revision={journalRevision} onChange={onHistoryChange} />
        </Suspense>}
        <Suspense fallback={loadingPage}>
          {page.id === "analytics" && <Analytics today={today} revision={journalRevision + goalRevision} />}
          {page.id === "goals" && <Goals today={today} revision={goalRevision} onChange={onGoalChange} habitRevision={habitRevision} onHabitChange={onHabitChange} />}
          {page.id === "settings" && <Settings theme={theme} setTheme={setTheme} storage={storage} />}
        </Suspense>
      </AppShell>
    </ActivityLeaveProvider>
  );
}
