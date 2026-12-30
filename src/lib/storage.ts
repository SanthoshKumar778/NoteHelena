import { invoke } from "@tauri-apps/api/core";

export type StorageStatus = { schemaVersion: number };

export async function getStorageStatus(): Promise<StorageStatus> {
  try {
    return await invoke<StorageStatus>("storage_status");
  } catch (error) {
    if (typeof error === "object" && error !== null && "message" in error &&
        typeof error.message === "string") {
      throw new Error(error.message);
    }
    throw new Error("Open NoteHelena in its desktop window to check local storage.");
  }
}
