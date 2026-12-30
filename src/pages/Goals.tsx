import { Repeat, Target } from "lucide-react";
import { EmptyState, PageIntro, Panel } from "../components/surfaces";

export function Goals() {
  return (
    <>
      <PageIntro>Goals <em>&amp; habits</em></PageIntro>
      <div className="editorial-columns">
        <Panel aria-labelledby="goal-list" className="bg-linear-to-br from-raised to-wash p-[clamp(1rem,3.2vw,2.25rem)]">
          <h2 id="goal-list" className="section-title">Goals</h2>
          <EmptyState className="mt-3 min-h-32" icon={Target} title="No goals to track" description="Goals and milestones will appear here." />
        </Panel>
        <section aria-labelledby="habit-list">
          <div className="section-rule">
            <h2 id="habit-list" className="section-title">Habits</h2>
          </div>
          <EmptyState className="mt-3" icon={Repeat} title="No habits to track" description="Habit schedules and check-ins will appear here." />
        </section>
      </div>
    </>
  );
}
