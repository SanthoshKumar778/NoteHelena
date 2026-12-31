import { invoke } from "@tauri-apps/api/core";
import { invokeError } from "./storage";

export type ActivityInput = {
  id: string;
  title: string;
  description: string;
  date: string;
  category: string;
  startTime: string;
  endTime: string;
  timeZone: string;
  completed: boolean;
};

export type Activity = Omit<ActivityInput, "timeZone"> & {
  timeZone: string | null;
  createdAt: number;
  updatedAt: number;
};

export type ActivityConflict = { activity: Activity; tagIds: string[] | null };

export class ActivityConflictError extends Error {
  constructor(message: string, readonly current: ActivityConflict) {
    super(message);
  }
}

export async function journalCommand<T>(command: string, args: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error &&
        error.code === "activity_conflict" && "conflict" in error) {
      throw new ActivityConflictError(invokeError(error, "Activity changed.").message, error.conflict as ActivityConflict);
    }
    throw invokeError(error, "The journal operation failed. Try again.");
  }
}

export function getCalendarWindow(start: string, end: string, day: string) {
  return journalCommand<{ counts: [string, number][]; activities: Activity[] }>("calendar_window", { start, end, day });
}

export function saveActivity(input: ActivityInput, expectedUpdatedAt: number | null) {
  return journalCommand<Activity>("save_activity", { input, expectedUpdatedAt });
}

export function deleteActivity(id: string) {
  return journalCommand<void>("delete_activity", { id });
}

export function dayOrder(a: Activity, b: Activity) {
  return a.startTime.localeCompare(b.startTime) || a.createdAt - b.createdAt || a.id.localeCompare(b.id);
}
