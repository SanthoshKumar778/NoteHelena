import { PageIntro } from "../components/surfaces";
import { GoalManagement } from "./goals/GoalManagement";
import { Habits } from "./goals/Habits";

export function Goals({ today, revision, habitRevision, onChange, onHabitChange }: {
  today: string; revision: number; habitRevision: number; onChange: () => void; onHabitChange: () => void;
}) {
  return (
    <>
      <PageIntro>Goals <em>&amp; habits</em></PageIntro>
      <div className="editorial-columns">
        <GoalManagement revision={revision} onChange={onChange} />
        <Habits today={today} revision={habitRevision} onChange={onHabitChange} />
      </div>
    </>
  );
}
