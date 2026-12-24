import type {
  Commit,
  Diff,
  DiffRequest,
  Page,
  Repository,
  Status,
} from "./repository";

export const demoRepository: Repository = {
  id: "demo",
  name: "proyecto-demo",
  root: "proyecto-demo",
};
const merge = "c7be2a91402c491c3a95f4eb2c780d94f91155ee";
const feature = "b94da7dcaa8edc3aaabb41fe03af6b37c1a21934";
const main = "104fd8f4c0bd1dab471fb190667ca160621709f9";
const root = "7ab36414fad8a1acdc1fc87d18c6959aa4700553";
export const demoStatus: Status = {
  version: "local",
  indexVersion: "local-index",
  branch: "main",
  head: merge,
  operation: null,
  files: [
    {
      id: 0,
      path: "src/tareas.ts",
      originalPath: null,
      index: "M",
      worktree: "M",
      conflict: false,
      untracked: false,
      submodule: false,
    },
    {
      id: 1,
      path: "notas.md",
      originalPath: null,
      index: null,
      worktree: null,
      conflict: false,
      untracked: true,
      submodule: false,
    },
  ],
};
export const demoHistory: Page = {
  version: "history",
  cursor: null,
  rows: [
    {
      id: merge,
      parents: [main, feature],
      author: "Ana",
      date: "2026-12-21T10:30:00+01:00",
      subject: "Integra los filtros de tareas",
      refs: ["HEAD", "main"],
      shallow: false,
    },
    {
      id: feature,
      parents: [root],
      author: "Leo",
      date: "2026-12-20T16:30:00+01:00",
      subject: "Añade el filtro por prioridad",
      refs: ["filtros"],
      shallow: false,
    },
    {
      id: main,
      parents: [root],
      author: "Ana",
      date: "2026-12-19T10:15:00+01:00",
      subject: "Actualiza los ejemplos de uso",
      refs: [],
      shallow: false,
    },
    {
      id: root,
      parents: [],
      author: "Ana",
      date: "2026-12-18T11:00:00+01:00",
      subject: "Crea el listado de tareas",
      refs: [],
      shallow: false,
    },
  ],
};
export function demoCommit(id: string, parent: string | null): Commit {
  const row = demoHistory.rows.find((row) => row.id === id);
  if (!row) throw new Error("Unknown demo commit");
  return {
    ...row,
    version: id,
    message: row.subject,
    parent: parent ?? row.parents[0] ?? null,
    files: [
      {
        id: 0,
        path: "src/tareas.ts",
        originalPath: null,
        status: row.parents.length ? "M" : "A",
      },
    ],
  };
}
export function demoDiff(request: DiffRequest): Diff {
  const preview = request.side === "untracked";
  const before = request.side === "index" ? "tareas" : "tareas.filter(activas)";
  const after =
    request.side === "index"
      ? "tareas.filter(activas)"
      : "tareas.filter(activas).sort(porPrioridad)";
  return {
    kind: preview ? "untracked" : "patch",
    truncated: false,
    canExpand: false,
    exact: true,
    nextOffset: null,
    offset: 0,
    hunks: [],
    revision: preview
      ? "demo-revision"
      : request.side === "worktree"
        ? "demo-revision"
        : null,
    text: preview
      ? "# Tareas\nRevisar el orden de prioridad.\n"
      : `@@ -8,3 +8,3 @@\n export function listarTareas(tareas) {\n-  return ${before};\n+  return ${after};\n }\n`,
  };
}
