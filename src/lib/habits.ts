import { productivityCommand } from "./productivity";

export type Frequency = "daily" | "weekly" | "selected";
export type HabitStatus = "completed" | "missed";
export type HabitInput = {
  id: string;
  name: string;
  description: string;
  category: string;
  startDate: string;
  frequency: Frequency;
  days: number[];
};
export type Habit = HabitInput & {
  paused: boolean;
  pausedToday: boolean;
  scheduleChangeDate: string | null;
  dueToday: boolean;
  todayStatus: HabitStatus | null;
  currentStreak: number;
  longestStreak: number;
};
export type HabitDay = { date: string; scheduled: boolean; legacyLogDate: boolean; status: HabitStatus | null };
export const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
export function todayHabits(today: string) {
  return productivityCommand<Pick<Habit, "id" | "name" | "todayStatus">[]>("today_habits", { today });
}

export function listHabits(today: string) {
  return productivityCommand<Habit[]>("list_habits", { today });
}
export function saveHabit(input: HabitInput, today: string, create: boolean) {
  return productivityCommand<void>("save_habit", { input, today, create });
}
export function pauseHabit(id: string, today: string, paused: boolean) {
  return productivityCommand<void>("pause_habit", { id, today, paused });
}
export function deleteHabit(id: string) {
  return productivityCommand<void>("delete_habit", { id });
}
export function setHabitLog(id: string, day: string, today: string, status: HabitStatus | null) {
  return productivityCommand<void>("set_habit_log", { id, day, today, status });
}
export function habitHistory(id: string, month: string, today: string) {
  return productivityCommand<HabitDay[]>("habit_history", { id, month, today });
}
