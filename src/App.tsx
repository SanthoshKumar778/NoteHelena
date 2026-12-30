import { useEffect, useState } from "react";
import { getStorageStatus, type StorageStatus } from "./lib/storage";

export default function App() {
  const [status, setStatus] = useState<StorageStatus>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    getStorageStatus().then(
      (result) => { if (active) setStatus(result); },
      (failure: Error) => { if (active) setError(failure.message); },
    );
    return () => { active = false; };
  }, []);

  return (
    <div className="min-h-screen bg-cream text-ink">
      <header className="bg-forest px-8 py-5 text-xl font-semibold text-cream">NoteHelena</header>
      <main className="mx-auto max-w-3xl px-8 py-12">
        <h1 className="text-3xl font-semibold">Local storage</h1>
        <section className="mt-6 rounded-xl bg-sage p-6">
          {error ? (
            <p role="alert" className="text-error">{error}</p>
          ) : (
            <p role="status" className="text-muted-ink">
              {status ? `Ready · SQLite schema ${status.schemaVersion}` : "Checking local storage…"}
            </p>
          )}
        </section>
      </main>
    </div>
  );
}
