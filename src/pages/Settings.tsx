import { Database, Palette } from "lucide-react";
import { RadioInput } from "../components/controls";
import { Badge, PageIntro, Panel } from "../components/surfaces";
import type { Theme } from "../lib/preferences";
import type { StorageStatus } from "../lib/storage";
import { BackupWorkspace } from "./settings/BackupWorkspace";

export type StorageState =
  | { state: "loading" }
  | { state: "ready"; status: StorageStatus }
  | { state: "error"; message: string }
  | { state: "browser" };

type Props = {
  theme: Theme;
  setTheme: (value: Theme) => void;
  storage: StorageState;
};

const themes = [
  { value: "light", label: "Light", description: "Latte and warm ivory surfaces." },
  { value: "dark", label: "Dark", description: "Espresso shadows and caramel accents." },
] as const;

export function Settings({ theme, setTheme, storage }: Props) {
  return (
    <>
      <PageIntro>Settings</PageIntro>
      <div className="editorial-columns">
        <Panel className="p-[clamp(1rem,3vw,2rem)]">
          <fieldset>
            <legend className="section-title mb-5 flex items-center gap-2.5">
              <Palette aria-hidden="true" size={20} strokeWidth={1.5} className="text-accent" />
              Appearance
            </legend>
            <div className="grid gap-3">
              {themes.map(({ value, label, description }) => (
                <RadioInput
                  key={value} name="theme" value={value} label={label} description={description} preview={value}
                  checked={theme === value} onChange={() => setTheme(value)}
                />
              ))}
            </div>
          </fieldset>
        </Panel>
        <section aria-labelledby="local-storage">
          <div className="section-rule">
            <h2 id="local-storage" className="section-title flex items-center gap-2.5">
              <Database aria-hidden="true" size={20} strokeWidth={1.5} className="text-accent" /> Local storage
            </h2>
          </div>
          <div className="pt-4">
            {storage.state === "ready" && <Badge role="status">Ready · SQLite schema {storage.status.schemaVersion}</Badge>}
            {storage.state === "loading" && <p role="status" className="text-sm text-muted">Checking local storage…</p>}
            {storage.state === "error" && <p role="alert" className="inline-alert">{storage.message}</p>}
            {storage.state === "browser" && <p className="text-sm text-muted">Open the desktop app to check local storage.</p>}
          </div>
        </section>
      </div>
      {(storage.state === "ready" || storage.state === "error") && <div className="mt-7"><BackupWorkspace storageReady={storage.state === "ready"} /></div>}
    </>
  );
}
