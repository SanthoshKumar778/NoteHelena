import {
  ArrowRight, BookOpen, CalendarDays, ChartNoAxesCombined, CircleCheck, History, Sprout, Target,
} from "lucide-react";
import { ButtonLink } from "../components/controls";
import { Card, EmptyState } from "../components/surfaces";

const overview = [
  { title: "Journal", status: "No entry to display", icon: BookOpen, href: "#calendar" },
  { title: "Calendar", status: "No agenda to display", icon: CalendarDays, href: "#calendar" },
  { title: "Habits", status: "No check-ins to display", icon: CircleCheck, href: "#goals" },
  { title: "Goals", status: "No goals to display", icon: Target, href: "#goals" },
];

function ProgressCard({ period }: { period: "Weekly" | "Monthly" }) {
  const id = `${period.toLowerCase()}-progress`;
  return (
    <Card aria-labelledby={id} className="p-4 @xl:p-5">
      <h2 id={id} className="font-semibold">{period} progress</h2>
      <div className="progress-grid mt-3 rounded-control border border-line">
        <EmptyState
          icon={ChartNoAxesCombined}
          title={period === "Weekly" ? "No activity to chart" : "No progress to chart"}
          description={period === "Weekly" ? "Weekly trends will appear here as you log activity." : "Monthly trends will appear here once there’s progress to report."}
          className="min-h-36"
        />
      </div>
    </Card>
  );
}

export function Dashboard() {
  const today = new Intl.DateTimeFormat(undefined, { dateStyle: "full" }).format(new Date());

  return (
    <div className="space-y-6">
      <section aria-labelledby="welcome" className="relative isolate overflow-hidden rounded-panel border border-hero-border bg-hero p-5 @xl:p-7">
        <div aria-hidden="true" className="pointer-events-none absolute -right-1 top-1/2 -z-10 hidden size-34 -translate-y-1/2 place-items-center rounded-full border border-hero-border bg-sage text-accent hero-orbit @2xl:right-14 @2xl:grid">
          <Sprout size={71} strokeWidth={1.1} />
        </div>
        <div className="max-w-lg">
          <p className="mb-2 flex items-center gap-2 text-sm font-medium text-muted-ink">
            <CalendarDays aria-hidden="true" size={16} /> {today}
          </p>
          <h2 id="welcome" className="font-display text-3xl text-forest @xl:text-4xl">Welcome to NoteHelena</h2>
          <p className="mt-2 text-sm text-muted-ink">Your journal, plans, and progress in one place.</p>
          <ButtonLink href="#calendar" variant="primary" className="mt-4">
            Open calendar <ArrowRight aria-hidden="true" size={15} />
          </ButtonLink>
        </div>
      </section>

      <section aria-labelledby="overview">
        <h2 id="overview" className="mb-3 text-lg font-semibold">Today’s overview</h2>
        <div className="grid grid-cols-1 gap-3 @sm:grid-cols-2 @3xl:grid-cols-4">
          {overview.map(({ title, status, icon: Icon, href }) => (
            <Card key={title}>
              <a href={href} className="flex h-full flex-wrap items-center gap-3 rounded-panel p-3.5 hover:bg-sage/40">
                <span className="grid size-9 shrink-0 place-items-center rounded-control bg-sage text-forest">
                  <Icon aria-hidden="true" size={17} strokeWidth={1.8} />
                </span>
                <span className="min-w-0">
                  <span className="block text-sm font-semibold">{title}</span>
                  <span className="mt-0.5 block text-xs text-muted-ink">{status}</span>
                </span>
              </a>
            </Card>
          ))}
        </div>
      </section>

      <div className="grid gap-4 @2xl:grid-cols-2">
        <ProgressCard period="Weekly" />
        <ProgressCard period="Monthly" />
        <Card aria-labelledby="recent-activity" className="p-4 @xl:p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 id="recent-activity" className="font-semibold">Recent activity</h2>
            <a href="#activity" className="text-sm font-semibold text-accent hover:underline">View history</a>
          </div>
          <EmptyState icon={History} title="No recent activity" description="Journal entries, events and check-ins will appear here." />
        </Card>
        <Card aria-labelledby="goal-progress" className="p-4 @xl:p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 id="goal-progress" className="font-semibold">Goal progress</h2>
            <a href="#goals" className="text-sm font-semibold text-accent hover:underline">View goals</a>
          </div>
          <EmptyState icon={Target} title="No goals to track" description="Active goals and their milestones will appear here." />
        </Card>
      </div>
    </div>
  );
}
