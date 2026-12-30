import { invoke } from "@tauri-apps/api/core";

export type StorageStatus = { schemaVersion: number };

export function invokeError(error: unknown, fallback: string): Error {
  if (typeof error === "object" && error !== null && "message" in error &&
      typeof error.message === "string") {
    return new Error(error.message);
  }
  return new Error(fallback);
}

export async function getStorageStatus(): Promise<StorageStatus> {
  try {
    return await invoke<StorageStatus>("storage_status");
  } catch (error) {
    throw invokeError(error, "Open NoteHelena in its desktop window to check local storage.");
  }
}
