import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from "lucide-react";
import { Button, Tooltip } from "../../components/controls";
import { Card } from "../../components/surfaces";
import { calendarMonth, formatDate, shiftMonth } from "./dates";

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const monthControls = [
  { label: "Previous year", offset: -12, icon: ChevronsLeft },
  { label: "Previous month", offset: -1, icon: ChevronLeft },
  { label: "Next month", offset: 1, icon: ChevronRight },
  { label: "Next year", offset: 12, icon: ChevronsRight },
];

export function MonthView({
  month, today, selected, counts, select, busy,
}: {
  month: ReturnType<typeof calendarMonth>;
  today: string;
  selected: string;
  counts: ReadonlyMap<string, number>;
  select: (date: string) => void;
  busy: boolean;
}) {
  return (
    <Card aria-labelledby="calendar-month" className="h-fit p-3 @lg:p-4">
      <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
        <h2 id="calendar-month" aria-live="polite" className="font-display text-xl text-forest">{month.label}</h2>
        <div className="flex flex-wrap items-center gap-1">
          {monthControls.map(({ label, offset, icon: Icon }) => {
            const target = shiftMonth(selected, offset);
            return (
              <Tooltip key={label} label={label}>
                <Button
                  variant="ghost" iconOnly aria-label={label} disabled={busy || !target}
                  onClick={() => { if (target) select(target); }}
                >
                  <Icon aria-hidden="true" size={17} />
                </Button>
              </Tooltip>
            );
          })}
          <Button disabled={busy} onClick={() => select(today)}>Today</Button>
        </div>
      </div>
      <div className="grid grid-cols-7 gap-1 @lg:gap-1.5">
        {weekdays.map((day) => (
          <span key={day} className="py-1 text-center text-xs font-medium text-muted-ink">{day}</span>
        ))}
        {Array.from({ length: month.leading }, (_, i) => <span key={i} aria-hidden="true" />)}
        {month.days.map((day) => {
          const count = counts.get(day);
          const active = day === selected;
          return (
            <button
              key={day}
              type="button"
              aria-label={`${formatDate(day)}${count ? `, ${count} ${count === 1 ? "activity" : "activities"}` : ""}`}
              aria-current={day === today ? "date" : undefined}
              aria-pressed={active}
              disabled={busy}
              onClick={() => select(day)}
              className={[
                "relative grid min-h-10 min-w-0 content-start place-items-center rounded-control border py-1.5 text-sm font-medium @lg:min-h-13",
                active ? "border-accent bg-accent text-on-accent" :
                  day === today ? "border-accent bg-sage text-forest" : "border-line hover:bg-sage",
              ].join(" ")}
            >
              <span>{Number(day.slice(-2))}</span>
              {count !== undefined && (
                <span aria-hidden="true" className={`max-w-full truncate rounded-full px-1 text-[0.65rem] font-semibold leading-3 ${active ? "bg-ivory/20" : "bg-sage text-forest"}`}>
                  {count > 99 ? "99+" : count}
                </span>
              )}
            </button>
          );
        })}
      </div>
    </Card>
  );
}
