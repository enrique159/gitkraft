import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  demoRepository,
  demoStatus,
  demoHistory,
  demoCommit,
  demoDiff,
} from "./repository-demo";

export interface Repository {
  id: string;
  name: string;
  root: string;
}
export interface LocalFile {
  id: number;
  path: string;
  originalPath: string | null;
  index: string | null;
  worktree: string | null;
  conflict: boolean;
  untracked: boolean;
  submodule: boolean;
}
export interface Status {
  version: string;
  branch: string | null;
  head: string | null;
  operation: string | null;
  files: LocalFile[];
}
export interface CommitRow {
  id: string;
  parents: string[];
  subject: string;
  author: string;
  date: string;
  refs: string[];
  shallow: boolean;
}
export interface Page {
  version: string;
  cursor: string | null;
  rows: CommitRow[];
}
export interface CommitFile {
  id: number;
  path: string;
  originalPath: string | null;
  status: string;
}
export interface Commit {
  id: string;
  version: string;
  author: string;
  date: string;
  message: string;
  parents: string[];
  parent: string | null;
  shallow: boolean;
  files: CommitFile[];
}
export type Side = "index" | "worktree" | "untracked" | "conflict" | "commit";
export interface Diff {
  kind:
    "patch" | "untracked" | "binary" | "symlink" | "unsupported" | "conflict";
  text: string;
  truncated: boolean;
  canExpand: boolean;
}
export interface DiffRequest {
  repoId: string;
  side: Side;
  version: string;
  fileId: number;
  blocks: number;
}

const errors = {
  GIT_UNAVAILABLE: "No se encontró Git. Comprueba la instalación.",
  GIT_FAILED:
    "Git no pudo completar la lectura. Comprueba el acceso al repositorio y vuelve a intentarlo.",
  GIT_TIMEOUT: "Git tardó demasiado en responder. Vuelve a intentarlo.",
  NOT_REPOSITORY: "La carpeta elegida no pertenece a un repositorio Git.",
  BARE_REPOSITORY:
    "El repositorio es bare. Elige uno con directorio de trabajo.",
  REPOSITORY_UNAVAILABLE:
    "No se pudo acceder al repositorio. Revisa que la carpeta siga disponible.",
  SCOPE_CHANGED:
    "Cambió la ubicación del repositorio o de sus metadatos. Vuelve a abrirlo para confirmar el alcance.",
  INVALID_SESSION:
    "La sesión ya no está disponible. Vuelve a abrir el repositorio.",
  STATE_CHANGED:
    "Los datos cambiaron. Actualiza el repositorio y repite la selección.",
  LIMIT_REACHED: "La lectura superó el límite de tamaño de esta vista.",
  CANCELLED: "La lectura se canceló. Vuelve a intentarlo.",
} as const;

export function repositoryError(
  value: unknown,
  fallback = "No se pudo completar la lectura.",
): string {
  return typeof value === "string" && Object.hasOwn(errors, value)
    ? errors[value as keyof typeof errors]
    : fallback;
}

type Guard = (value: unknown) => boolean;
const string: Guard = (value) => typeof value === "string";
const boolean: Guard = (value) => typeof value === "boolean";
const integer: Guard = (value) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
const nullable =
  (guard: Guard): Guard =>
  (value) =>
    value === null || guard(value);
const array =
  (guard: Guard): Guard =>
  (value) =>
    Array.isArray(value) && value.every(guard);
const shape =
  (fields: Record<string, Guard>): Guard =>
  (value) =>
    typeof value === "object" &&
    value !== null &&
    Object.entries(fields).every(([key, guard]) =>
      guard((value as Record<string, unknown>)[key]),
    );
const repository = shape({ id: string, name: string, root: string });
const file = { id: integer, path: string, originalPath: nullable(string) };
const status = shape({
  version: string,
  branch: nullable(string),
  head: nullable(string),
  operation: nullable(string),
  files: array(
    shape({
      ...file,
      index: nullable(string),
      worktree: nullable(string),
      conflict: boolean,
      untracked: boolean,
      submodule: boolean,
    }),
  ),
});
const identity = {
  id: string,
  author: string,
  date: string,
  parents: array(string),
  shallow: boolean,
};
const page = shape({
  version: string,
  cursor: nullable(string),
  rows: array(shape({ ...identity, subject: string, refs: array(string) })),
});
const commit = shape({
  ...identity,
  version: string,
  message: string,
  parent: nullable(string),
  files: array(shape({ ...file, status: string })),
});
const diff = shape({
  kind: (value) =>
    typeof value === "string" &&
    [
      "patch",
      "untracked",
      "binary",
      "symlink",
      "unsupported",
      "conflict",
    ].includes(value),
  text: string,
  truncated: boolean,
  canExpand: boolean,
});

async function read<T>(
  command: string,
  guard: Guard,
  args?: Record<string, unknown>,
): Promise<T> {
  const value = await invoke<unknown>(command, args);
  if (!guard(value)) throw new Error("Invalid repository response");
  return value as T;
}

export async function openRepository(): Promise<Repository | null> {
  return isTauri()
    ? read("open_repository", nullable(repository))
    : demoRepository;
}
export async function closeRepository(repoId: string): Promise<void> {
  if (isTauri()) await invoke("close_repository", { repoId });
}
export async function getStatus(repoId: string): Promise<Status> {
  return isTauri() ? read("get_status", status, { repoId }) : demoStatus;
}
export async function listCommits(
  repoId: string,
  cursor: string | null,
  knownVersion: string | null,
): Promise<Page> {
  return isTauri()
    ? read("list_commits", page, { repoId, cursor, knownVersion })
    : demoHistory;
}
export async function getCommit(
  repoId: string,
  id: string,
  parent: string | null,
): Promise<Commit> {
  return isTauri()
    ? read("get_commit", commit, { repoId, id, parent })
    : demoCommit(id, parent);
}
export async function getDiff(request: DiffRequest): Promise<Diff> {
  return isTauri() ? read("get_diff", diff, { request }) : demoDiff(request);
}
