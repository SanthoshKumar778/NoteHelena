import { journalCommand, type Activity, type ActivityInput } from "./journal";
import { productivityCommand } from "./productivity";

export type Tag = { id: string; name: string };
export type HistorySort = "newest" | "oldest" | "title" | "edited";
export type HistoryCursor = {
  id: string; title: string; date: string; startAt: number | null; createdAt: number; updatedAt: number;
};
export type HistoryFilter = {
  search: string;
  start: string | null;
  end: string | null;
  category: string | null;
  completed: boolean | null;
  tagIds: string[];
  sort: HistorySort;
};
export type HistoricalActivity = { activity: Activity; tags: Tag[] };
export type HistoryPage = { records: HistoricalActivity[]; next: HistoryCursor | null };
export type HistoryOptions = { categories: string[]; tags: Tag[] };

export function historyOptions() {
  return productivityCommand<HistoryOptions>("history_options");
}
export function searchHistory(filter: HistoryFilter, cursor: HistoryCursor | null) {
  return productivityCommand<HistoryPage>("search_history", { filter: { ...filter, cursor } });
}
export function saveHistoryActivity(input: ActivityInput, tagIds: string[], expectedUpdatedAt: number) {
  return journalCommand<Activity>("save_history_activity", { input, tagIds, expectedUpdatedAt });
}
export function saveTag(input: Tag, create: boolean) {
  return productivityCommand<void>("save_tag", { input, create });
}
export function deleteTag(id: string) {
  return productivityCommand<void>("delete_tag", { id });
}
