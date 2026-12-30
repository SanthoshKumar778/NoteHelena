import { PageIntro } from "../components/surfaces";
import { PeriodExplorer, type ExplorerProps } from "./productivity/PeriodExplorer";

export function Analytics(props: ExplorerProps) {
  return (
    <>
      <PageIntro>Analytics <em>&amp; reports</em></PageIntro>
      <PeriodExplorer {...props} />
    </>
  );
}
