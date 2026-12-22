import { invoke, isTauri } from "@tauri-apps/api/core";

export type GitStatus =
  | { state: "checking" }
  | { state: "ready"; version: string }
  | { state: "preview" }
  | { state: "error"; code: "GIT_UNAVAILABLE" | "GIT_TIMEOUT" | "GIT_FAILED" };

function isGitInfo(value: unknown): value is { version: string } {
  return (
    typeof value === "object" &&
    value !== null &&
    "version" in value &&
    typeof value.version === "string" &&
    /^\d+\.\d+[a-zA-Z0-9.+-]*$/.test(value.version)
  );
}

export async function checkGit(): Promise<GitStatus> {
  if (!isTauri()) return { state: "preview" };
  try {
    const result = await invoke<unknown>("check_git");
    if (isGitInfo(result)) return { state: "ready", version: result.version };
  } catch (error) {
    if (error === "GIT_UNAVAILABLE" || error === "GIT_TIMEOUT") {
      return { state: "error", code: error };
    }
  }
  return { state: "error", code: "GIT_FAILED" };
}

export async function selectFolder(): Promise<string | null> {
  if (!isTauri()) return "proyecto-demo";
  const result = await invoke<unknown>("select_folder");
  if (result === null || typeof result === "string") return result;
  throw new Error("Invalid folder selection");
}
