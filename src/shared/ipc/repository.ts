import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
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
  indexVersion: string;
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
export type FileContext =
  | { source: "status"; version: string; fileId: number }
  | { source: "commit"; version: string; fileId: number };
export interface BlameLine {
  id: string;
  line: number;
  author: string;
  timestamp: number;
  content: string;
}
export interface BlamePage {
  lines: BlameLine[];
  truncated: boolean;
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
export type LocalSide = "index" | "worktree" | "untracked" | "conflict";
export type Side = LocalSide | "commit" | "comparison";
export interface Diff {
  kind:
    "patch" | "untracked" | "binary" | "symlink" | "unsupported" | "conflict";
  text: string;
  truncated: boolean;
  canExpand: boolean;
  revision: string | null;
  exact: boolean;
  nextOffset: number | null;
  offset: number;
  hunks: { id: string; start: number; end: number }[];
}
export interface Identity {
  name: string | null;
  email: string | null;
}
export interface RecentRepository {
  id: number;
  name: string;
  root: string;
}
export interface AppSettings {
  rememberRepositories: boolean;
  repositories: RecentRepository[];
  identity: Identity;
  shortcuts: ShortcutBindings;
}
export type ShortcutAction =
  "openRepository" | "searchHistory" | "createCommit";
export interface ShortcutBindings {
  openRepository: string;
  searchHistory: string;
  createCommit: string;
}
export interface FileSelection {
  fileId: number;
  revision: string | null;
}
export interface DiffRequest {
  repoId: string;
  side: Side;
  version: string;
  fileId: number;
  blocks: number;
  offset?: number;
}
export type HunkAction = "stage" | "unstage" | "discard";
export type OperationAction =
  | { kind: "saveStash"; message: string; includeUntracked: boolean }
  | {
      kind: "applyStash";
      version: string;
      position: number;
      restoreIndex: boolean;
    }
  | { kind: "dropStash"; version: string; position: number }
  | { kind: "merge" | "rebase"; source: string; id: string }
  | { kind: "cherryPick" | "revert"; id: string; parent: string | null }
  | { kind: "amend"; message: string | null; includeIndex: boolean }
  | { kind: "recoverBranch"; name: string; id: string }
  | { kind: "reset"; mode: "soft" | "mixed" | "hard"; id: string }
  | { kind: "continue" | "abort" };
export interface OperationSection {
  title: string;
  content: string;
  truncated: boolean;
}
export interface OperationPreview {
  token: string;
  branch: string | null;
  head: string | null;
  operation: string | null;
  target: string | null;
  published: boolean;
  paths: string[];
  excluded: string[];
  sections: OperationSection[];
  incoming: { id: string; subject: string }[];
  outgoing: { id: string; subject: string }[];
  more: boolean;
}
export interface StashEntry {
  id: string;
  subject: string;
}
export interface StashList {
  version: string;
  entries: StashEntry[];
  truncated: boolean;
}
export interface ReflogEntry {
  id: string;
  reference: string;
  message: string;
}
export interface ReflogPage {
  version: string;
  cursor: string | null;
  entries: ReflogEntry[];
}
export interface Worktree {
  id: number;
  path: string;
  branch: string | null;
  head: string | null;
  current: boolean;
  clean: boolean;
  locked: boolean;
  available: boolean;
}
export interface WorktreeList {
  version: string;
  entries: Worktree[];
}
export interface ConflictSide {
  mode: string;
  objectId: string;
  content: string;
  binary: boolean;
}
export interface ConflictView {
  version: string;
  fileId: number;
  path: string;
  kind: "text" | "binary";
  base: ConflictSide | null;
  ours: ConflictSide | null;
  theirs: ConflictSide | null;
  result: string;
  resultRevision: string;
}

const errors = {
  GIT_UNAVAILABLE: "No se encontró Git. Comprueba la instalación.",
  GIT_FAILED:
    "Git no pudo completar la operación. Comprueba el estado del repositorio y vuelve a intentarlo.",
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
  ALREADY_REPOSITORY: "La carpeta ya pertenece a un repositorio Git.",
  INDEX_LOCKED:
    "El index está ocupado por otra operación. Actualiza antes de reintentar.",
  IDENTITY_REQUIRED:
    "Configura el nombre y el correo de GitKraft en Configuración antes de crear el commit.",
  INVALID_IDENTITY:
    "Revisa el nombre y el correo de la identidad global de GitKraft.",
  NOTHING_TO_COMMIT: "No hay archivos staged para crear el commit.",
  CONFLICT:
    "Resuelve los conflictos o termina la operación activa antes de continuar.",
  AUTH_REQUIRED:
    "Git no pudo autenticarse. Revisa el gestor de credenciales de Git para HTTPS o las claves cargadas en tu agente SSH.",
  REMOTE_FAILED:
    "No se pudo completar la operación remota. Revisa el destino, la conexión y, para SSH, la identidad conocida del servidor.",
  PUSH_REJECTED:
    "El remoto rechazó el envío. Obtén sus cambios y compara las revisiones antes de reintentar.",
  DIVERGED:
    "Las ramas tienen commits distintos. Compara ambas puntas para revisar por qué no es posible el avance directo.",
  BRANCH_BLOCKED:
    "Git protegió la rama o los archivos locales. Revisa los cambios, las operaciones en curso y si la rama está en uso en otra copia.",
  INVALID_REMOTE:
    "Elige un remoto con un único destino HTTPS, SSH o una ruta local absoluta. Configura las credenciales fuera de la URL.",
  CLONE_DESTINATION_NOT_EMPTY:
    "Elige una carpeta vacía fuera de otros repositorios.",
  INVALID_REQUEST:
    "La solicitud no es válida. Actualiza el repositorio e inténtalo otra vez.",
  LOCAL_CHANGES:
    "Guarda los cambios locales en un commit o stash antes de integrar ramas o aplicar commits.",
  PAUSED:
    "La operación quedó interrumpida. Revisa y resuelve los conflictos antes de continuar.",
  NO_CHANGES: "La operación no produciría cambios.",
  COLLISION:
    "La operación sobrescribiría un archivo local. Revisa el destino y guarda ese archivo antes de continuar.",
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
  indexVersion: string,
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
const commitIdentity = {
  id: string,
  author: string,
  date: string,
  parents: array(string),
  shallow: boolean,
};
const page = shape({
  version: string,
  cursor: nullable(string),
  rows: array(
    shape({ ...commitIdentity, subject: string, refs: array(string) }),
  ),
});
const blamePage = shape({
  lines: array(
    shape({
      id: string,
      line: integer,
      author: string,
      timestamp: (value) => typeof value === "number" && Number.isFinite(value),
      content: string,
    }),
  ),
  truncated: boolean,
});
const commit = shape({
  ...commitIdentity,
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
  revision: nullable(string),
  exact: boolean,
  nextOffset: nullable(integer),
  offset: integer,
  hunks: array(shape({ id: string, start: integer, end: integer })),
});
const identityShape = shape({
  name: nullable(string),
  email: nullable(string),
});
const recentRepository = shape({ id: integer, name: string, root: string });
const shortcutBindings = shape({
  openRepository: string,
  searchHistory: string,
  createCommit: string,
});
const appSettings = shape({
  rememberRepositories: boolean,
  repositories: array(recentRepository),
  identity: identityShape,
  shortcuts: shortcutBindings,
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
export async function initializeRepository(
  branchName: string,
): Promise<Repository | null> {
  return isTauri()
    ? read("initialize_repository", nullable(repository), { branchName })
    : null;
}
export async function getAppSettings(): Promise<AppSettings> {
  return isTauri()
    ? read("get_app_settings", appSettings)
    : {
        rememberRepositories: true,
        repositories: [],
        identity: { name: null, email: null },
        shortcuts: {
          openRepository: "Mod+O",
          searchHistory: "Mod+F",
          createCommit: "Mod+Enter",
        },
      };
}
export async function setShortcut(
  action: ShortcutAction,
  shortcut: string,
): Promise<AppSettings> {
  return isTauri()
    ? read("set_shortcut", appSettings, { action, shortcut })
    : getAppSettings();
}
export async function setRememberRepositories(
  remember: boolean,
  repoId?: string,
): Promise<AppSettings> {
  return isTauri()
    ? read("set_remember_repositories", appSettings, { remember, repoId })
    : getAppSettings();
}
export async function setGlobalIdentity(
  name: string,
  email: string,
): Promise<AppSettings> {
  return isTauri()
    ? read("set_global_identity", appSettings, { name, email })
    : {
        rememberRepositories: true,
        repositories: [],
        identity: { name, email },
        shortcuts: {
          openRepository: "Mod+O",
          searchHistory: "Mod+F",
          createCommit: "Mod+Enter",
        },
      };
}
export async function openRecentRepository(
  id: number,
): Promise<Repository | null> {
  return isTauri()
    ? read("open_recent_repository", nullable(repository), { id })
    : null;
}
export async function removeRecentRepository(id: number): Promise<AppSettings> {
  return isTauri()
    ? read("remove_recent_repository", appSettings, { id })
    : getAppSettings();
}
export async function clearRecentRepositories(): Promise<AppSettings> {
  return isTauri()
    ? read("clear_recent_repositories", appSettings)
    : getAppSettings();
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
  anchor?: string,
): Promise<Page> {
  return isTauri()
    ? read("list_commits", page, {
        repoId,
        cursor,
        knownVersion,
        ...(anchor ? { anchor } : {}),
      })
    : demoHistory;
}
export function listFileHistory(
  repoId: string,
  context: FileContext,
  cursor: string | null = null,
): Promise<Page> {
  return read("list_file_history", page, { repoId, context, cursor });
}
export function blameFile(
  repoId: string,
  context: FileContext,
): Promise<BlamePage> {
  return read("blame_file", blamePage, { repoId, context });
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
export async function stageFiles(
  repoId: string,
  expectedVersion: string,
  files: FileSelection[],
): Promise<Status> {
  return isTauri()
    ? read("stage_files", status, {
        request: { repoId, expectedVersion, files },
      })
    : demoStatus;
}
export async function unstageFiles(
  repoId: string,
  expectedVersion: string,
  files: FileSelection[],
): Promise<Status> {
  return isTauri()
    ? read("unstage_files", status, {
        request: { repoId, expectedVersion, files },
      })
    : demoStatus;
}
export async function discardWorktreeChange(
  repoId: string,
  expectedVersion: string,
  fileId: number,
  revision: string,
): Promise<Status> {
  return isTauri()
    ? read("discard_worktree_change", status, {
        request: { repoId, expectedVersion, fileId, revision },
      })
    : demoStatus;
}
export async function applyHunk(
  repoId: string,
  hunkId: string,
  action: HunkAction,
): Promise<Status> {
  return isTauri()
    ? read("apply_hunk", status, { repoId, hunkId, action })
    : demoStatus;
}
const sectionShape = shape({
  title: string,
  content: string,
  truncated: boolean,
});
const operationPreview = shape({
  token: string,
  branch: nullable(string),
  head: nullable(string),
  operation: nullable(string),
  target: nullable(string),
  published: boolean,
  paths: array(string),
  excluded: array(string),
  sections: array(sectionShape),
  incoming: array(shape({ id: string, subject: string })),
  outgoing: array(shape({ id: string, subject: string })),
  more: boolean,
});
export function reviewOperation(
  repoId: string,
  expectedVersion: string,
  action: OperationAction,
): Promise<OperationPreview> {
  return read("review_operation", operationPreview, {
    repoId,
    expectedVersion,
    action,
  });
}
export async function executeOperation(
  repoId: string,
  token: string,
): Promise<Status> {
  return isTauri()
    ? read("execute_operation", status, { repoId, token })
    : demoStatus;
}
const stashEntry = shape({ id: string, subject: string });
const stashList = shape({
  version: string,
  entries: array(stashEntry),
  truncated: boolean,
});
const reflogPage = shape({
  version: string,
  cursor: nullable(string),
  entries: array(shape({ id: string, reference: string, message: string })),
});
const worktreeList = shape({
  version: string,
  entries: array(
    shape({
      id: integer,
      path: string,
      branch: nullable(string),
      head: nullable(string),
      current: boolean,
      clean: boolean,
      locked: boolean,
      available: boolean,
    }),
  ),
});
export async function listStashes(repoId: string): Promise<StashList> {
  return isTauri()
    ? read("list_stashes", stashList, { repoId })
    : { version: "demo", entries: [], truncated: false };
}
export function listReflog(
  repoId: string,
  cursor: string | null = null,
): Promise<ReflogPage> {
  return read("list_reflog", reflogPage, { repoId, cursor });
}
export function listWorktrees(repoId: string): Promise<WorktreeList> {
  return read("list_worktrees", worktreeList, { repoId });
}
export function createWorktree(
  repoId: string,
  version: string,
  folderName: string,
  branchName: string,
): Promise<WorktreeList | null> {
  return read("create_worktree", nullable(worktreeList), {
    repoId,
    version,
    folderName,
    branchName,
  });
}
export function openWorktree(
  repoId: string,
  version: string,
  worktreeId: number,
): Promise<Repository> {
  return read("open_worktree", repository, { repoId, version, worktreeId });
}
export function removeWorktree(
  repoId: string,
  version: string,
  worktreeId: number,
): Promise<WorktreeList> {
  return read("remove_worktree", worktreeList, {
    repoId,
    version,
    worktreeId,
  });
}
export function getStash(
  repoId: string,
  version: string,
  position: number,
): Promise<OperationSection[]> {
  return isTauri()
    ? read("get_stash", array(sectionShape), { repoId, version, position })
    : Promise.resolve([]);
}
const conflictSide = shape({
  mode: string,
  objectId: string,
  content: string,
  binary: boolean,
});
const conflictView = shape({
  version: string,
  fileId: integer,
  path: string,
  kind: (value) => value === "text" || value === "binary",
  base: nullable(conflictSide),
  ours: nullable(conflictSide),
  theirs: nullable(conflictSide),
  result: string,
  resultRevision: string,
});
export function getConflict(
  repoId: string,
  version: string,
  fileId: number,
): Promise<ConflictView> {
  return read("get_conflict", conflictView, { repoId, version, fileId });
}
export function saveResolution(
  repoId: string,
  expectedVersion: string,
  fileId: number,
  expectedRevision: string,
  content: string,
): Promise<Status> {
  return read("save_resolution", status, {
    request: { repoId, expectedVersion, fileId, expectedRevision, content },
  });
}
export function chooseConflictSide(
  repoId: string,
  expectedVersion: string,
  fileId: number,
  expectedRevision: string,
  side: "ours" | "theirs",
): Promise<Status> {
  return read("choose_conflict_side", status, {
    request: { repoId, expectedVersion, fileId, expectedRevision, side },
  });
}
export function markResolved(
  repoId: string,
  expectedVersion: string,
  fileId: number,
  expectedRevision: string,
  deleted = false,
): Promise<Status> {
  return read("mark_resolved", status, {
    request: { repoId, expectedVersion, fileId, expectedRevision, deleted },
  });
}
export async function createCommit(
  repoId: string,
  expectedHead: string | null,
  expectedIndexVersion: string,
  message: string,
): Promise<{ commitId: string; status: Status }> {
  const result = shape({ commitId: string, status });
  return isTauri()
    ? read("create_commit", result, {
        request: { repoId, expectedHead, expectedIndexVersion, message },
      })
    : {
        commitId: "demo-commit",
        status: demoStatus,
      };
}

export interface Reference {
  name: string;
  id: string;
  target: string | null;
  upstream: string | null;
  symbolic: boolean;
}

export interface Remote {
  name: string;
  fetchUrl: string | null;
  pushUrl: string | null;
  lastFetch: number | null;
}

export interface BranchTip {
  name: string;
  id: string;
  author: string;
  timestamp: number | null;
  subject: string;
}

export interface Collaboration {
  version: string;
  branch: string | null;
  head: string | null;
  refs: Reference[];
  branchTips?: BranchTip[];
  remotes: Remote[];
  ahead: number | null;
  behind: number | null;
}

export type CollaborationAction =
  | { kind: "createBranch"; name: string; start: string }
  | {
      kind:
        | "switchBranch"
        | "deleteBranch"
        | "deleteTag"
        | "removeRemote"
        | "fetch";
      name: string;
    }
  | { kind: "renameBranch"; name: string; destination: string }
  | { kind: "setUpstream"; name: string; upstream: string | null }
  | { kind: "createTag"; name: string; start: string; message: string | null }
  | { kind: "addRemote" | "editRemote"; name: string; url: string }
  | { kind: "integrate" }
  | { kind: "push"; name: string; source: string; destination: string };

export interface Comparison {
  version: string;
  base: string;
  target: string;
  files: CommitFile[];
}

const collaboration = shape({
  version: string,
  branch: nullable(string),
  head: nullable(string),
  ahead: nullable(integer),
  behind: nullable(integer),
  branchTips: (value) =>
    value === undefined ||
    array(
      shape({
        name: string,
        id: string,
        author: string,
        timestamp: nullable(integer),
        subject: string,
      }),
    )(value),
  refs: array(
    shape({
      name: string,
      id: string,
      target: nullable(string),
      upstream: nullable(string),
      symbolic: boolean,
    }),
  ),
  remotes: array(
    shape({
      name: string,
      fetchUrl: nullable(string),
      pushUrl: nullable(string),
      lastFetch: nullable(integer),
    }),
  ),
});
const comparison = shape({
  version: string,
  base: string,
  target: string,
  files: array(shape({ ...file, status: string })),
});

type Progress = "transferring" | "refreshing";

function progressChannel(onProgress: (stage: Progress) => void) {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return channel;
}

export function cloneRepository(
  source: string | null,
  onProgress: (stage: Progress) => void,
) {
  return read<Repository | null>("clone_repository", nullable(repository), {
    source,
    progress: progressChannel(onProgress),
  });
}

export function getCollaboration(repoId: string, includeBranchTips = false) {
  return read<Collaboration>("collaboration_state", collaboration, {
    repoId,
    ...(includeBranchTips ? { includeBranchTips } : {}),
  });
}

export function updateCollaboration(
  repoId: string,
  expectedVersion: string,
  action: CollaborationAction,
  onProgress: (stage: Progress) => void,
) {
  return read<Collaboration>("update_collaboration", collaboration, {
    repoId,
    expectedVersion,
    action,
    progress: progressChannel(onProgress),
  });
}

export function searchHistory(
  repoId: string,
  term: string,
  cursor: string | null,
) {
  return read<Page>("search_history", page, { repoId, term, cursor });
}

export function compareRevisions(repoId: string, base: string, target: string) {
  return read<Comparison>("compare_revisions", comparison, {
    repoId,
    base,
    target,
  });
}

export interface ExchangePreview {
  remoteKnown: boolean;
  outgoing: { id: string; subject: string }[];
  incoming: { id: string; subject: string }[];
  truncated: boolean;
}

const previewCommit = shape({ id: string, subject: string });
const exchangePreview = shape({
  remoteKnown: boolean,
  outgoing: array(previewCommit),
  incoming: array(previewCommit),
  truncated: boolean,
});

export function previewExchange(
  repoId: string,
  expectedVersion: string,
  name: string,
  source: string,
  destination: string,
  forPush: boolean,
) {
  return read<ExchangePreview>("preview_exchange", exchangePreview, {
    request: { repoId, expectedVersion, name, source, destination, forPush },
  });
}
