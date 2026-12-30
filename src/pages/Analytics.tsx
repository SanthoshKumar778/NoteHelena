import { useCallback, useState } from "react";
import { ProductivityContent } from "../components/ProductivityContent";
import { PageIntro } from "../components/surfaces";
import { useProductivityQuery } from "../lib/productivity";
import { getActivityReport, type ReportRequest, type ReportSelection } from "../lib/reports";
import { ReportFilters } from "./reports/ReportFilters";
import { ReportView } from "./reports/ReportView";

export function Analytics({ today, revision }: { today: string; revision: number }) {
  const [selection, setSelection] = useState<ReportSelection>({ kind: "preset", anchor: today, grain: "week" });
  const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
  const request: ReportRequest = { today, timeZone, selection };
  const load = useCallback(() => getActivityReport({ today, timeZone, selection }), [today, timeZone, selection]);
  const query = useProductivityQuery(load, true, revision);

  return (
    <>
      <PageIntro>Analytics <em>&amp; reports</em></PageIntro>
      <div className="space-y-5">
        <ReportFilters today={today} selection={selection} onChange={setSelection} />
        <ProductivityContent {...query}>
          {(report) => <ReportView report={report} request={request} />}
        </ProductivityContent>
      </div>
    </>
  );
}
