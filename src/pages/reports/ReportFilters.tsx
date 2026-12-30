import { ChevronDown, ChevronLeft, ChevronRight } from "lucide-react";
import { useState } from "react";
import { Button, Tooltip } from "../../components/controls";
import type { ReportGrain, ReportSelection } from "../../lib/reports";
import { shiftDay } from "../calendar/dates";
import { daysInclusive, firstReportDate, shiftPeriod, startOfPeriod } from "../productivity/ranges";

export function ReportFilters({
  today, selection, onChange,
}: { today: string; selection: ReportSelection; onChange: (selection: ReportSelection) => void }) {
  const [custom, setCustom] = useState({ start: today, end: today });
  const [error, setError] = useState<string>();
  const [editingCustom, setEditingCustom] = useState(false);
  const usingCustom = editingCustom || selection.kind === "custom";
  const anchor = selection.kind === "preset" ? selection.anchor : selection.end;
  const span = selection.kind === "custom" ? daysInclusive(selection.start, selection.end) : 1;
  const current = selection.kind === "custom" ? selection.end === today :
    startOfPeriod(anchor, selection.grain) === startOfPeriod(today, selection.grain);
  const previous = selection.kind === "preset" ? shiftPeriod(anchor, selection.grain, -1) :
    shiftDay(selection.start, -span);
  const next = selection.kind === "preset" ? shiftPeriod(anchor, selection.grain, 1) :
    shiftDay(selection.end, span);

  function applyCustom(start: string, end: string) {
    if (start < firstReportDate || !end || end < start || end > today) {
      setError("Choose dates in order, ending on or before today.");
      return;
    }
    setError(undefined);
    setEditingCustom(false);
    setCustom({ start, end });
    onChange({ kind: "custom", start, end });
  }

  function move(direction: -1 | 1) {
    if (selection.kind === "preset") {
      const target = direction === -1 ? previous : next;
      if (target) onChange({ ...selection, anchor: target > today ? today : target });
    } else {
      const end = direction === -1 ? shiftDay(selection.start, -1) : next;
      if (!end) return;
      const bounded = end > today ? today : end;
      const start = direction === -1 ? shiftDay(selection.start, -span) : shiftDay(selection.end, 1);
      applyCustom(start, bounded);
    }
  }

  function reset() {
    if (selection.kind === "preset") onChange({ ...selection, anchor: today });
    else applyCustom(shiftDay(today, 1 - span), today);
  }

  return (
    <section aria-label="Report date range" className="space-y-3 border-b border-strong-rule pb-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <label className="flex flex-wrap items-center gap-2 text-sm font-semibold">
          Report period
          <span className="relative inline-flex font-normal">
            <select value={usingCustom ? "custom" : selection.grain}
              className="min-h-9 appearance-none rounded-control border border-rule bg-raised py-1.5 pr-7 pl-2.5 text-sm text-ink"
              onChange={(event) => {
                setError(undefined);
                const value = event.target.value;
                setEditingCustom(value === "custom");
                if (value !== "custom") onChange({ kind: "preset", grain: value as ReportGrain, anchor });
              }}>
              <option value="day">Daily</option>
              <option value="week">Weekly</option>
              <option value="month">Monthly</option>
              <option value="year">Yearly</option>
              <option value="custom">Custom range</option>
            </select>
            <ChevronDown size={13} aria-hidden="true" className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2 text-muted" />
          </span>
        </label>
        <div className="flex flex-wrap gap-1.5">
          <Tooltip label="Previous report period">
            <Button aria-label="Previous report period" iconOnly disabled={editingCustom || !previous || previous < firstReportDate} onClick={() => move(-1)}>
              <ChevronLeft size={17} aria-hidden="true" />
            </Button>
          </Tooltip>
          <Tooltip label="Next report period">
            <Button aria-label="Next report period" iconOnly disabled={editingCustom || !next || current} onClick={() => move(1)}>
              <ChevronRight size={17} aria-hidden="true" />
            </Button>
          </Tooltip>
          <Button disabled={editingCustom || current} onClick={reset}>Current period</Button>
        </div>
      </div>
      {usingCustom && (
        <form className="flex flex-wrap items-end gap-2.5" onSubmit={(event) => { event.preventDefault(); applyCustom(custom.start, custom.end); }}>
          <label className="grid gap-1 text-sm font-medium">
            From
            <input type="date" required min={firstReportDate} max={today} value={custom.start} className="entry-field"
              onChange={(event) => setCustom((range) => ({ ...range, start: event.target.value }))} />
          </label>
          <label className="grid gap-1 text-sm font-medium">
            Through
            <input type="date" required min={firstReportDate} max={today} value={custom.end} className="entry-field"
              onChange={(event) => setCustom((range) => ({ ...range, end: event.target.value }))} />
          </label>
          <Button type="submit" variant="primary">Apply range</Button>
        </form>
      )}
      {error && <p className="inline-alert" role="alert">{error}</p>}
    </section>
  );
}
