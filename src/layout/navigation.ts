import {
  CalendarDays, ChartNoAxesCombined, History, LayoutGrid, Settings, Target,
  type LucideIcon,
} from "lucide-react";

export type PageId = "dashboard" | "calendar" | "analytics" | "goals" | "activity" | "settings";

export const navigation: readonly { id: PageId; title: string; icon: LucideIcon }[] = [
  { id: "dashboard", title: "Dashboard", icon: LayoutGrid },
  { id: "calendar", title: "Calendar", icon: CalendarDays },
  { id: "analytics", title: "Analytics", icon: ChartNoAxesCombined },
  { id: "goals", title: "Goals", icon: Target },
  { id: "activity", title: "Activity history", icon: History },
  { id: "settings", title: "Settings", icon: Settings },
];

export function currentPage() {
  const id = window.location.hash.slice(1);
  return navigation.find((page) => page.id === id) ?? navigation[0];
}
