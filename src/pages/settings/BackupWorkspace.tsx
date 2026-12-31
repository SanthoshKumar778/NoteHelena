import { Archive, FolderOpen, HardDrive, RefreshCw, ShieldCheck } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "../../components/controls";
import { Badge, EmptyState, Panel } from "../../components/surfaces";
import {
  backupProgressLabels as progressText, cancelRestore, cleanupBackups, createManualBackup, getBackupOverview, getBackupProgress, openStorageFolder,
  registerBackup, stageRestore, verifyBackup, type BackupItem, type BackupKind, type BackupProgress,
} from "../../lib/backups";
import { useProductivityQuery } from "../../lib/productivity";
import { BackupConfirmation } from "./BackupConfirmation";

const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });
const units = ["B", "KiB", "MiB", "GiB", "TiB"] as const;

function size(bytes: number) {
  const unit = bytes === 0 ? 0 : Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${number.format(bytes / 1024 ** unit)} ${units[unit]}`;
}

const sections: { kind: BackupKind; title: string }[] = [
  { kind: "automatic", title: "Automatic" },
  { kind: "manual", title: "Manual" },
  { kind: "safety", title: "Pre-restore safety" },
];

type Confirmation = { kind: "restore"; item: BackupItem } | { kind: "cleanup" };

export function BackupWorkspace({ storageReady }: { storageReady: boolean }) {
  const [revision, setRevision] = useState(0);
  const [progress, setProgress] = useState<BackupProgress>();
  const [working, setWorking] = useState<string>();
  const [confirmation, setConfirmation] = useState<Confirmation>();
  const [notice, setNotice] = useState<{ message: string; error?: true }>();
  const inFlight = useRef(false);
  const lastProgress = useRef<BackupProgress | undefined>(undefined);
  const { result, latest, retry } = useProductivityQuery(getBackupOverview, true, revision);
  const stage = progress?.stage;
  const busy = Boolean(working || stage);
  const available = latest ?? (result.status === "ready" ? result.data : undefined);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    async function update() {
      let delay = working ? 500 : 4000;
      try {
        const status = await getBackupProgress();
        if (!active) return;
        if (status.stage) delay = 500;
        const previous = lastProgress.current;
        if (previous && status.revision !== previous.revision) setRevision((current) => current + 1);
        if (!previous || status.stage !== previous.stage || status.bytes !== previous.bytes ||
            status.total !== previous.total || status.revision !== previous.revision) {
          lastProgress.current = status;
          setProgress(status);
        }
      } catch {
        // The overview and command responses surface storage errors.
      } finally {
        if (active) timer = window.setTimeout(() => { void update(); }, delay);
      }
    }
    void update();
    return () => { active = false; window.clearTimeout(timer); };
  }, [working]);

  async function run(label: string, action: () => Promise<string | undefined>) {
    if (inFlight.current) return;
    inFlight.current = true;
    setWorking(label);
    setNotice(undefined);
    try {
      const message = await action();
      if (message) setNotice({ message });
    } catch (error) {
      setNotice({ message: error instanceof Error ? error.message : "The backup operation could not finish.", error: true });
    } finally {
      setRevision((current) => current + 1);
      setWorking(undefined);
      inFlight.current = false;
    }
  }

  function confirm() {
    if (!confirmation) return;
    setConfirmation(undefined);
    if (confirmation.kind === "restore") {
      const { item } = confirmation;
      void run("Preparing restore…", async () => {
        await stageRestore(item.id);
        return "Restore staged. Close and reopen NoteHelena when you’re ready to switch profiles.";
      });
    } else {
      void run("Checking old backups…", async () => {
        const removed = await cleanupBackups();
        return removed ? `Removed ${removed} superseded automatic ${removed === 1 ? "backup" : "backups"}.` :
          "No automatic backups qualify for cleanup.";
      });
    }
  }

  return (
    <section aria-labelledby="recovery-heading" className="space-y-4">
      <div className="section-rule">
        <h2 id="recovery-heading" tabIndex={-1} className="section-title flex items-center gap-2.5">
          <Archive aria-hidden="true" size={21} className="text-accent" /> Backups and recovery
        </h2>
        <Button variant="ghost" aria-label="Refresh storage and backups" onClick={retry}>
          <RefreshCw aria-hidden="true" size={15} /> Refresh
        </Button>
      </div>
      <div className="space-y-2" aria-live="polite">
        {busy && (
          <div className="soft-inset space-y-2 p-3 text-sm">
            <p>{stage ? progressText[stage] : working}</p>
            {stage && progress && progress.total > 0 && (
              <progress className="progress-meter" aria-label={progressText[stage]}
                value={Math.min(progress.bytes, progress.total)} max={progress.total} />
            )}
          </div>
        )}
        {notice && <p role={notice.error ? "alert" : "status"} className={notice.error ? "inline-alert" : "text-sm text-accent"}>
          {notice.message}
        </p>}
        {result.status === "error" && <p role="alert" className="inline-alert">{result.message}</p>}
        {result.status === "loading" && !available && <p role="status" className="text-sm text-muted">Loading local storage…</p>}
        {available?.lastRestore && <p role={available.lastRestore.completed ? "status" : "alert"}
          className={available.lastRestore.completed ? "soft-inset p-3 text-sm" : "inline-alert"}>
          {available.lastRestore.message}
        </p>}
        {available?.pending && (
          <div className="soft-inset space-y-2 p-3">
            <p className="flex items-center gap-2 font-semibold text-accent"><ShieldCheck aria-hidden="true" size={18} /> Restore ready for restart</p>
            <p className="text-sm wrap-anywhere text-muted">
              Close and reopen NoteHelena to restore the backup from {date.format(available.pending.createdAt)}.
              Existing profile files stay in place. If the current database is healthy, NoteHelena also creates a safety backup before the switch.
            </p>
            <Button disabled={busy} onClick={() => { void run("Cancelling restore…", async () => {
              await cancelRestore();
              return "Scheduled restore cancelled.";
            }); }}>Cancel scheduled restore</Button>
          </div>
        )}
      </div>
      {Boolean(available?.retainedStages) && (
        <div className="soft-inset space-y-2 p-3 text-sm">
          <p>{available?.retainedStages} staged {available?.retainedStages === 1 ? "copy is" : "copies are"} available for manual recovery.</p>
          <Button disabled={busy} onClick={() => { void run("Opening profiles…", async () => {
            await openStorageFolder("recovery_profiles");
            return undefined;
          }); }}>Open profiles folder</Button>
        </div>
      )}
      {available && (
        <div className="backup-storage-grid">
          <Panel className="min-w-0 p-4 @lg:p-5" aria-labelledby="storage-usage">
            <h3 id="storage-usage" className="flex items-center gap-2 font-display text-2xl">
              <HardDrive aria-hidden="true" size={18} className="text-accent" /> Storage usage
            </h3>
            <dl className="mt-3 divide-y divide-rule text-sm">
              {[
                ["Database", available.databaseBytes], ["Attachments", available.attachmentBytes],
                ["Automatic backups", available.automaticBytes], ["Manual backups", available.manualBytes],
                ["Safety backups", available.safetyBytes], ["Total app storage", available.totalBytes],
              ].map(([label, bytes]) => (
                <div key={label} className="flex flex-wrap justify-between gap-x-2 py-1.5 last:font-semibold">
                  <dt>{label}</dt><dd className="tabular-nums">{bytes === null ? "Unavailable" : size(Number(bytes))}</dd>
                </div>
              ))}
            </dl>
            <p className="mt-2 text-xs text-muted">
              {available.freeBytes === null ? "Free space is unavailable." : `${size(available.freeBytes)} free on the app data drive.`}
            </p>
          </Panel>
          <Panel className="min-w-0 p-4 @lg:p-5" aria-labelledby="storage-folders">
            <h3 id="storage-folders" className="font-display text-2xl">Storage locations</h3>
            <dl className="mt-3 space-y-3 text-sm">
              {([
                ["Attachments", "attachments", available.attachmentsPath],
                ["Managed backups", "backups", available.backupsPath],
                ["Last manual destination", "manual", available.manualPath],
              ] as const).map(([label, folder, path]) => (
                <div key={folder} className="flex flex-wrap items-start justify-between gap-1.5">
                  <div className="min-w-0 max-w-full">
                    <dt className="font-semibold">{label}</dt>
                    <dd className="text-xs wrap-anywhere text-muted">{path ?? "Folder unavailable"}</dd>
                    {folder === "attachments" && path && <dd className="text-xs text-muted">Backups include UUID-named files from this profile folder.</dd>}
                  </div>
                  <Button variant="ghost" aria-label={`Open ${label.toLowerCase()} folder`} disabled={!path}
                    onClick={() => { void run("Opening folder…", async () => {
                      await openStorageFolder(folder);
                      return undefined;
                    }); }}>
                    <FolderOpen aria-hidden="true" size={15} /> Open
                  </Button>
                </div>
              ))}
            </dl>
          </Panel>
        </div>
      )}
      <div className="section-rule items-start">
        <div className="min-w-0">
          <h3 className="font-display text-[1.75rem]">Backup library</h3>
          <p className="mt-1 text-sm text-muted">Automatic backups run daily while NoteHelena is open. Normally, the latest seven verified copies are retained.</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="primary" disabled={busy || !storageReady || Boolean(available?.pending)}
            onClick={() => { void run("Choose a destination folder…", async () => {
              const item = await createManualBackup();
              return item ? `Backup verified and saved as ${item.filename}.` : undefined;
            }); }}>Back up now</Button>
          <Button disabled={busy} onClick={() => { void run("Choose a backup archive…", async () => {
            const item = await registerBackup();
            return item ? "Backup verified and added to your library." : undefined;
          }); }}>Find backup file</Button>
          {storageReady && available?.canCleanup && <Button variant="ghost" disabled={busy}
            onClick={() => setConfirmation({ kind: "cleanup" })}>Clean up old backups</Button>}
        </div>
      </div>
      {available?.catalogRecovery && (
        <p role="status" className="inline-alert">
          The damaged backup catalog was set aside. The library shows verified managed archives and backups you add.
          Automatic cleanup is paused until you review the library and confirm cleanup. Use Find backup file to reconnect external archives.
        </p>
      )}
      {available && <>
        {available.automatic.error && <p role="alert" className="inline-alert">
          Automatic backup could not finish. {available.automatic.error}
        </p>}
        {available.items.length === 0 && <EmptyState icon={Archive} title="No backups in the library"
          description="Create a manual backup or open an existing NoteHelena archive." />}
        {sections.map(({ kind, title }) => {
          const items = available.items.filter((item) => item.kind === kind);
          if (items.length === 0) return null;
          return (
            <section key={kind} aria-label={`${title} backups`} className="min-w-0">
              <h4 className="border-b border-rule pb-2 font-display text-2xl">{title}</h4>
              <ul className="divide-y divide-rule">
                {items.map((item) => (
                  <li key={item.id} className="backup-record">
                    <div className="min-w-0">
                      <p className="font-semibold">Created <time dateTime={new Date(item.createdAt).toISOString()}>{date.format(item.createdAt)}</time></p>
                      <p className="mt-1 text-xs wrap-anywhere text-muted" title={item.path}>{item.filename}</p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      <Badge>{item.verification === "verified" ? "Verified (cached)" : item.verification === "unavailable" ? "Unavailable" : "Needs verification"}</Badge>
                      <span className="text-sm tabular-nums text-muted">{size(item.size)}</span>
                      {item.verifiedAt !== null && <span className="text-xs text-muted">
                        Last verified <time dateTime={new Date(item.verifiedAt).toISOString()}>{date.format(item.verifiedAt)}</time>
                      </span>}
                      {item.verifiedAt === null && item.verification === "verified" &&
                        <span className="text-xs text-muted">Verification time unavailable</span>}
                    </div>
                    <div className="flex flex-wrap gap-1">
                      <Button variant="ghost" disabled={busy || item.verification === "unavailable"}
                        onClick={() => { void run("Verifying backup…", async () => {
                          const verified = await verifyBackup(item.id);
                          return verified.verifiedAt === null ? "Backup integrity verified." :
                            `Backup integrity verified. Checked at ${date.format(verified.verifiedAt)}.`;
                        }); }}>Verify</Button>
                      <Button disabled={busy || Boolean(available.pending) || item.verification === "unavailable" ||
                        (available.catalogRecovery && item.verification !== "verified")}
                        onClick={() => setConfirmation({ kind: "restore", item })}>Restore</Button>
                    </div>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
      </>}
      {confirmation?.kind === "restore" && <BackupConfirmation title="Restore this backup?" action="Validate and stage restore"
        onCancel={() => setConfirmation(undefined)} onConfirm={confirm}>
        <p>Restore will recheck the archive from {date.format(confirmation.item.createdAt)}.</p>
        <p>On restart, NoteHelena will switch to the validated profile. It preserves existing profile files and creates a safety backup if the current database is healthy. Keep this app open until staging finishes.</p>
      </BackupConfirmation>}
      {confirmation?.kind === "cleanup" && <BackupConfirmation title="Clean up old backups?" action="Remove eligible backups"
        onCancel={() => setConfirmation(undefined)} onConfirm={confirm}>
        <p>NoteHelena will recheck the automatic backups and keep at least seven verified copies. Manual and safety archives are kept.</p>
      </BackupConfirmation>}
    </section>
  );
}
