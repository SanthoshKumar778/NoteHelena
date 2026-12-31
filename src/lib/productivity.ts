import { invoke, isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Activity } from "./journal";
import { invokeError } from "./storage";

export type Counts = { completed: number; pending: number };
export type Grain = "day" | "week" | "month";
export type DayCounts = { date: string; counts: Counts };
export type Period = { start: string; lastDay: string; counts: Counts; days: DayCounts[] };
export type CategoryCounts = { category: string; counts: Counts };
export type Milestone = { id: string; label: string; completed: boolean };
export const goalStatuses = { not_started: "Not Started", in_progress: "In Progress", completed: "Completed", archived: "Archived" } as const;
export type ActivityPreview = Pick<Activity, "id" | "title" | "date" | "category" | "completed" | "startTime" | "endTime">;

export type GoalStatus = keyof typeof goalStatuses;
export type Goal = {
  id: string;
  title: string;
  description: string;
  targetDate: string | null;
  startDate: string;
  category: string;
  status: GoalStatus;
  progress: number;
  timing: "overdue" | "upcoming" | null;
  completed: boolean;
  updatedAt: number;
  milestones: Milestone[];
};

export type GoalInput = Omit<Goal, "completed" | "milestones" | "status" | "progress" | "timing" | "updatedAt"> & { milestones: string[] };

export type DashboardOverview = {
  today: Counts;
  thisWeek: Counts;
  thisMonth: Counts;
  allTime: Counts;
  current: Period;
  previous: Period;
  categories: CategoryCounts[];
  todayActivities: ActivityPreview[];
  recentActivities: ActivityPreview[];
  goals: Goal[];
};

export type QueryResult<T> =
  | { status: "loading" | "desktop" }
  | { status: "error"; message: string }
  | { status: "ready"; data: T };

export async function productivityCommand<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw invokeError(error, "Could not access your productivity data. Try again.");
  }
}

export function getDashboardOverview(today: string, anchor: string, grain: Grain) {
  return productivityCommand<DashboardOverview>("get_dashboard_overview", { today, anchor, grain });
}

export function listGoals() {
  return productivityCommand<Goal[]>("list_goals");
}

export function createGoal(input: GoalInput) {
  return productivityCommand<void>("create_goal", { input });
}

export function setGoalProgress(goalId: string, milestoneId: string | null, completed: boolean) {
  return productivityCommand<void>("set_goal_progress", { goalId, milestoneId, completed });
}

export function updateGoal(input: Omit<Goal, "completed" | "milestones" | "timing" | "updatedAt"> & {
  milestoneEdit: {
    expectedUpdatedAt: number;
    rows: { id: string | null; label: string }[];
    confirmRemoval: boolean;
  };
}) {
  return productivityCommand<void>("update_goal", { input });
}

export function deleteGoal(id: string) {
  return productivityCommand<void>("delete_goal", { id });
}

export function goalAchievements(id: string) {
  return productivityCommand<number[]>("goal_achievements", { id });
}

export function useProductivityQuery<T>(load: () => Promise<T>, active: boolean, revision: number) {
  const available = isTauri();
  const [attempt, setAttempt] = useState(0);
  const [query, setQuery] = useState<{
    load: () => Promise<T>;
    revision: number;
    attempt: number;
    result: QueryResult<T>;
  }>();

  useEffect(() => {
    if (!available || !active) return;

    let current = true;
    const finish = (result: QueryResult<T>) => {
      if (current) setQuery({ load, revision, attempt, result });
    };
    load().then(
      (data) => finish({ status: "ready", data }),
      (error: Error) => finish({ status: "error", message: error.message }),
    );
    return () => { current = false; };
  }, [available, active, load, revision, attempt]);

  const result: QueryResult<T> = !available ? { status: "desktop" } :
    query && query.load === load && query.revision === revision && query.attempt === attempt ?
      query.result : { status: "loading" };

  const latest = query?.result.status === "ready" ? query.result.data : undefined;
  return { result, latest, retry: () => setAttempt((count) => count + 1) };
}

export function recorded(counts: Counts) {
  return counts.completed + counts.pending;
}
