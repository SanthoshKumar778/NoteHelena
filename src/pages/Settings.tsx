import { Database, Palette } from "lucide-react";
import { RadioInput } from "../components/controls";
import { Badge, Card } from "../components/surfaces";
import type { Theme } from "../lib/preferences";
import type { StorageStatus } from "../lib/storage";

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
  { value: "light", label: "Light", description: "Warm cream and ivory surfaces." },
  { value: "dark", label: "Dark", description: "Deep green surfaces with soft contrast." },
] as const;

export function Settings({ theme, setTheme, storage }: Props) {
  return (
    <div className="max-w-3xl space-y-4">
      <Card className="p-5">
        <fieldset>
          <legend className="mb-3 flex items-center gap-2 font-semibold">
            <Palette aria-hidden="true" size={18} className="text-accent" /> Appearance
          </legend>
          <div className="grid gap-3 @xl:grid-cols-2">
            {themes.map(({ value, label, description }) => (
              <RadioInput
                key={value} name="theme" value={value} label={label} description={description}
                checked={theme === value} onChange={() => setTheme(value)}
              />
            ))}
          </div>
        </fieldset>
      </Card>
      <Card aria-labelledby="local-storage" className="p-5">
        <h2 id="local-storage" className="mb-3 flex items-center gap-2 font-semibold">
          <Database aria-hidden="true" size={18} className="text-accent" /> Local storage
        </h2>
        {storage.state === "ready" && <Badge role="status">Ready · SQLite schema {storage.status.schemaVersion}</Badge>}
        {storage.state === "loading" && <p role="status" className="text-sm text-muted-ink">Checking local storage…</p>}
        {storage.state === "error" && <p role="alert" className="text-sm text-error">{storage.message}</p>}
        {storage.state === "browser" && <p className="text-sm text-muted-ink">Open the desktop app to check local storage.</p>}
      </Card>
    </div>
  );
}
