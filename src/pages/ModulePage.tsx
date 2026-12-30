import type { LucideIcon } from "lucide-react";
import { Card, EmptyState } from "../components/surfaces";

const emptyPages = {
  calendar: { title: "No agenda to display", description: "Calendar events and daily journal entries will appear here." },
  analytics: { title: "No reports to display", description: "Reports will appear here once there is activity to analyze." },
  goals: { title: "No goals to track", description: "Goals, milestones, and habit check-ins will appear here." },
  activity: { title: "No history to display", description: "Recorded activity will appear here." },
} as const;

export function ModulePage({ id, icon }: { id: keyof typeof emptyPages; icon: LucideIcon }) {
  return (
    <Card className="max-w-3xl">
      <EmptyState icon={icon} {...emptyPages[id]} className="min-h-56" />
    </Card>
  );
}
