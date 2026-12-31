import { invoke } from "@tauri-apps/api/core";
import { invokeError } from "./storage";

export type BackupKind = "automatic" | "manual" | "safety";
export type BackupItem = {
  id: string;
  kind: BackupKind;
  createdAt: number;
  schemaVersion: number;
  filename: string;
  path: string;
  size: number;
  verification: "verified" | "needs_verification" | "unavailable";
};

export type BackupOverview = {
  items: BackupItem[];
  databaseBytes: number | null;
  attachmentBytes: number | null;
  automaticBytes: number;
  manualBytes: number;
  safetyBytes: number;
  totalBytes: number | null;
  freeBytes: number | null;
  attachmentsPath: string | null;
  backupsPath: string;
  manualPath: string;
  canCleanup: boolean;
  catalogRecovery: boolean;
  automatic: { attemptedAt: number | null; error: string | null };
  pending: { filename: string; createdAt: number } | null;
  lastRestore: { completed: boolean; message: string } | null;
};

export type BackupProgress = {
  stage: "snapshot" | "writing" | "verifying" | "staging" | "safety_backup" | "cleanup" | null;
  bytes: number;
  total: number;
  revision: number;
};

async function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(name, args);
  } catch (error) {
    throw invokeError(error, "The backup operation could not finish. Try again.");
  }
}

export const getBackupOverview = () => command<BackupOverview>("backup_overview");
export const getBackupProgress = () => command<BackupProgress>("backup_progress");
export const createManualBackup = () => command<BackupItem | null>("create_manual_backup");
export const registerBackup = () => command<BackupItem | null>("register_backup");
export const verifyBackup = (id: string) => command<BackupItem>("verify_backup", { id });
export const stageRestore = (id: string) => command<void>("stage_backup_restore", { id, confirmed: true });
export const cancelRestore = () => command<void>("cancel_backup_restore");
export const cleanupBackups = () => command<number>("cleanup_backups");
export const openStorageFolder = (folder: "attachments" | "backups" | "manual") =>
  command<void>("open_storage_folder", { folder });
