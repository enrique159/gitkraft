import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  watch,
} from "vue";
import {
  getCommit,
  getDiff,
  getStatus,
  listCommits,
  repositoryError,
  stageFiles,
  unstageFiles,
  discardWorktreeChange as discardWorktreeChangeRequest,
  applyHunk as applyHunkRequest,
  createCommit as createLocalCommit,
  type Commit,
  type Diff,
  type DiffRequest,
  type Page,
  type LocalSide,
  type Status,
} from "../../shared/ipc/repository";
import type { FileEntry } from "../changes/FileList.vue";

interface LocalGroup {
  side: LocalSide;
  label: string;
  files: FileEntry[];
}
const groupInfo: {
  side: LocalSide;
  label: string;
  status: keyof Status["files"][number];
}[] = [
  { side: "conflict", label: "Conflicts", status: "conflict" },
  { side: "index", label: "Staged", status: "index" },
  { side: "worktree", label: "Unstaged", status: "worktree" },
  { side: "untracked", label: "Untracked", status: "untracked" },
];
export const endpoints: Record<LocalSide, [string, string]> = {
  index: ["HEAD", "Index"],
  worktree: ["Index", "Working tree"],
  untracked: ["Archivo vacío", "Working tree"],
  conflict: ["Versiones del index", "Working tree"],
};

export function useInspection(repoId: string, isOpening: () => boolean) {
  const view = ref<"changes" | "history" | "collaboration" | "recovery">(
    "changes",
  );
  const status = shallowRef<Status>();
  const statusBusy = ref(false);
  const statusError = ref("");
  const statusAt = ref<Date>();
  const mutationBusy = ref(false);
  const mutationError = ref("");
  const createBusy = ref(false);
  const createError = ref("");
  const history = shallowRef<Page>();
  const historyBusy = ref(false);
  const historyAnchor = ref<string>();
  const historyError = ref("");
  const localSelection = ref<{ side: LocalSide; path: string }>();
  const commitSelection = ref<string | null>(null);
  const commit = shallowRef<Commit>();
  const commitBusy = ref(false);
  const commitError = ref("");
  const commitFileId = ref<number | null>(null);
  const diff = shallowRef<Diff>();
  const diffBusy = ref(false);
  const diffError = ref("");
  let commitSequence = 0;
  let diffSequence = 0;
  let blocks = 1;
  let active = true;

  const groups = computed<LocalGroup[]>(() =>
    groupInfo.map(
      ({ side, label, status: key }) =>
        ({
          side,
          label,
          files: (status.value?.files ?? [])
            .filter(
              (file) => file[key] && (!file.conflict || side === "conflict"),
            )
            .map((file) => ({
              ...file,
              status:
                side === "conflict"
                  ? "U"
                  : side === "untracked"
                    ? "?"
                    : String(file[key]),
            })),
        }) as LocalGroup,
    ),
  );
  const localFile = computed(() =>
    groups.value
      .find(({ side }) => side === localSelection.value?.side)
      ?.files.find(({ path }) => path === localSelection.value?.path),
  );
  const alternate = computed<{ side: LocalSide; file: FileEntry } | undefined>(
    () => {
      const selection = localSelection.value;
      if (
        !selection ||
        (selection.side !== "index" && selection.side !== "worktree")
      )
        return;
      const side = selection.side === "index" ? "worktree" : "index";
      const file = groups.value
        .find((group) => group.side === side)
        ?.files.find(({ path }) => path === selection.path);
      if (file) return { side, file };
    },
  );
  const commitFile = computed(() =>
    commit.value?.files.find(({ id }) => id === commitFileId.value),
  );
  const diffTarget = computed<Omit<DiffRequest, "blocks"> | undefined>(() => {
    if (
      view.value === "changes" &&
      localSelection.value &&
      localFile.value &&
      status.value
    ) {
      return {
        repoId,
        side: localSelection.value.side,
        version: status.value.version,
        fileId: localFile.value.id,
      };
    }
    if (view.value === "history" && commit.value && commitFile.value) {
      return {
        repoId,
        side: "commit",
        version: commit.value.version,
        fileId: commitFile.value.id,
      };
    }
  });

  function reselectLocal() {
    if (!localSelection.value || localFile.value) return;
    const previous = localSelection.value;
    const replacement = groups.value
      .flatMap((group) =>
        group.files.map((file) => ({ side: group.side, path: file.path })),
      )
      .find(({ path }) => path === previous.path);
    localSelection.value = replacement;
  }

  async function readStatus() {
    if (statusBusy.value) return;
    statusBusy.value = true;
    statusError.value = "";
    try {
      const value = await getStatus(repoId);
      if (!active) return;
      status.value = value;
      statusAt.value = new Date();
      reselectLocal();
    } catch (error) {
      if (active) statusError.value = repositoryError(error);
    } finally {
      statusBusy.value = false;
    }
  }

  async function readHistory(
    more = false,
    anchor: string | null | undefined = historyAnchor.value,
  ) {
    const previous = history.value;
    if (historyBusy.value || (more && !previous?.cursor)) return;
    historyBusy.value = true;
    historyError.value = "";
    try {
      const next = await listCommits(
        repoId,
        more ? (previous?.cursor ?? null) : null,
        previous?.version ?? null,
        anchor ?? undefined,
      );
      if (!active) return;
      historyAnchor.value = anchor ?? undefined;
      if (more && previous?.version === next.version)
        history.value = { ...next, rows: [...previous.rows, ...next.rows] };
      else if (previous?.version !== next.version) history.value = next;
      return true;
    } catch (error) {
      if (active) historyError.value = repositoryError(error);
    } finally {
      historyBusy.value = false;
    }
  }

  async function changeFiles(
    fileId: number,
    revision: string | null,
    stage: boolean,
  ) {
    if (!status.value || mutationBusy.value) return false;
    mutationBusy.value = true;
    mutationError.value = "";
    try {
      const next = stage
        ? await stageFiles(repoId, status.value.version, [{ fileId, revision }])
        : await unstageFiles(repoId, status.value.version, [
            { fileId, revision },
          ]);
      status.value = next;
      statusAt.value = new Date();
      reselectLocal();
      return true;
    } catch (error) {
      mutationError.value = repositoryError(
        error,
        "No se pudo actualizar el index. El mensaje y los archivos se conservan.",
      );
      await readStatus();
      return false;
    } finally {
      mutationBusy.value = false;
    }
  }

  async function discardWorktreeChange(
    fileId: number,
    revision: string,
    expectedVersion: string,
  ) {
    if (!status.value || mutationBusy.value || createBusy.value) return false;
    mutationBusy.value = true;
    mutationError.value = "";
    try {
      const next = await discardWorktreeChangeRequest(
        repoId,
        expectedVersion,
        fileId,
        revision,
      );
      if (!active) return false;
      status.value = next;
      statusAt.value = new Date();
      reselectLocal();
      return true;
    } catch (error) {
      mutationError.value = repositoryError(
        error,
        "No se pudo descartar el cambio. El estado se ha vuelto a consultar.",
      );
      await readStatus();
      return false;
    } finally {
      mutationBusy.value = false;
    }
  }

  async function applyHunk(
    hunkId: string,
    action: "stage" | "unstage" | "discard",
  ) {
    if (!status.value || mutationBusy.value || createBusy.value) return false;
    mutationBusy.value = true;
    mutationError.value = "";
    try {
      const next = await applyHunkRequest(repoId, hunkId, action);
      if (!active) return false;
      status.value = next;
      statusAt.value = new Date();
      reselectLocal();
      return true;
    } catch (error) {
      mutationError.value = repositoryError(
        error,
        "No se pudo actualizar el fragmento. El estado se ha vuelto a consultar.",
      );
      await readStatus();
      return false;
    } finally {
      mutationBusy.value = false;
    }
  }

  async function changeGroup(side: "index" | "worktree" | "untracked") {
    if (
      !status.value ||
      statusBusy.value ||
      mutationBusy.value ||
      createBusy.value
    )
      return;
    const files =
      groups.value
        .find((group) => group.side === side)
        ?.files.filter(
          (file) => !file.submodule && !(file.index && file.worktree),
        ) ?? [];
    if (!files.length) return;
    mutationBusy.value = true;
    mutationError.value = "";
    try {
      for (let offset = 0; offset < files.length; offset += 100) {
        const snapshot: Status | undefined = status.value;
        if (!snapshot) throw new Error("Estado no disponible");
        const selections = [];
        for (const original of files.slice(offset, offset + 100)) {
          const file = snapshot.files.find(
            (entry) => entry.path === original.path,
          );
          if (
            !file ||
            file.index !== original.index ||
            file.worktree !== original.worktree ||
            file.originalPath !== original.originalPath ||
            file.untracked !== original.untracked ||
            file.conflict ||
            file.submodule
          ) {
            throw new Error(
              "El estado cambió. Actualiza y vuelve a intentarlo.",
            );
          }
          const revision =
            side === "index"
              ? null
              : (
                  await getDiff({
                    repoId,
                    side,
                    version: snapshot.version,
                    fileId: file.id,
                    blocks: 1,
                  })
                ).revision;
          if (side !== "index" && !revision)
            throw new Error("No se pudo comprobar el contenido de un archivo.");
          selections.push({ fileId: file.id, revision });
        }
        if (status.value?.version !== snapshot.version)
          throw new Error("El estado cambió. Actualiza y vuelve a intentarlo.");
        const next: Status =
          side === "index"
            ? await unstageFiles(repoId, snapshot.version, selections)
            : await stageFiles(repoId, snapshot.version, selections);
        if (!active) return;
        status.value = next;
        statusAt.value = new Date();
        reselectLocal();
      }
    } catch (error) {
      if (active) {
        mutationError.value = repositoryError(
          error,
          "No se pudo completar la acción. Algunos archivos pueden haberse actualizado; revisa el estado.",
        );
        await readStatus();
      }
    } finally {
      mutationBusy.value = false;
    }
  }

  async function createCommit(message: string) {
    if (!status.value || createBusy.value) return null;
    createBusy.value = true;
    createError.value = "";
    try {
      const result = await createLocalCommit(
        repoId,
        status.value.head,
        status.value.indexVersion,
        message,
      );
      status.value = result.status;
      statusAt.value = new Date();
      reselectLocal();
      await readHistory();
      return result.commitId;
    } catch (error) {
      createError.value = repositoryError(
        error,
        "Git rechazó el commit. El borrador se conserva y se actualizó el estado.",
      );
      await readStatus();
      return null;
    } finally {
      createBusy.value = false;
    }
  }

  async function preview(side: LocalSide, fileId: number) {
    if (!status.value) return undefined;
    try {
      return await getDiff({
        repoId,
        side,
        version: status.value.version,
        fileId,
        blocks: 1,
      });
    } catch (error) {
      mutationError.value = repositoryError(error);
      return undefined;
    }
  }

  async function readCommit(id: string, parent: string | null = null) {
    commitSelection.value = id;
    const sequence = ++commitSequence;
    if (commit.value?.id !== id) commit.value = undefined;
    commitFileId.value = null;
    commitBusy.value = true;
    commitError.value = "";
    try {
      const value = await getCommit(repoId, id, parent);
      if (active && sequence === commitSequence) commit.value = value;
    } catch (error) {
      if (active && sequence === commitSequence)
        commitError.value = repositoryError(error);
    } finally {
      if (sequence === commitSequence) commitBusy.value = false;
    }
  }

  async function readDiff(
    request: Omit<DiffRequest, "blocks">,
    append: boolean,
  ) {
    const sequence = ++diffSequence;
    diffError.value = "";
    diffBusy.value = true;
    const previous = diff.value;
    const pageOffset = append && blocks >= 4 ? (previous?.nextOffset ?? 0) : 0;
    const requested = append && pageOffset === 0 ? blocks + 1 : 4;
    if (append && previous && previous.text.length >= 16 * 1024 * 1024) {
      diff.value = { ...previous, canExpand: false, truncated: true };
      diffBusy.value = false;
      return;
    }
    try {
      const value = await getDiff({
        ...request,
        blocks: requested,
        ...(pageOffset ? { offset: pageOffset } : {}),
      });
      if (active && sequence === diffSequence) {
        if (pageOffset > 0 && previous) {
          const combined = previous.text + value.text;
          const limit = 16 * 1024 * 1024;
          const reachedLimit = combined.length >= limit;
          const text = reachedLimit
            ? combined.slice(0, combined.lastIndexOf("\n", limit) + 1)
            : combined;
          const canExpand = value.canExpand && !reachedLimit;
          diff.value = {
            ...value,
            text,
            offset: 0,
            exact: false,
            truncated: canExpand || value.canExpand,
            canExpand,
            hunks: [],
          };
        } else {
          diff.value = value;
        }
        blocks = requested;
      }
    } catch (error) {
      if (active && sequence === diffSequence)
        diffError.value = repositoryError(error);
    } finally {
      if (sequence === diffSequence) diffBusy.value = false;
    }
  }
  watch(diffTarget, (request) => {
    ++diffSequence;
    diff.value = undefined;
    diffError.value = "";
    diffBusy.value = false;
    if (request) void readDiff(request, false);
  });

  function refresh() {
    void readStatus();
    void readHistory();
  }
  function acceptStatus(value: Status) {
    status.value = value;
    statusAt.value = new Date();
    reselectLocal();
  }
  function focus() {
    if (!isOpening()) refresh();
  }
  onMounted(() => {
    refresh();
    window.addEventListener("focus", focus);
  });
  onBeforeUnmount(() => {
    active = false;
    window.removeEventListener("focus", focus);
  });

  return {
    view,
    status,
    statusBusy,
    statusError,
    statusAt,
    mutationBusy,
    mutationError,
    createBusy,
    createError,
    history,
    historyBusy,
    historyError,
    localSelection,
    localFile,
    groups,
    alternate,
    commitSelection,
    commit,
    commitBusy,
    commitError,
    commitFile,
    commitFileId,
    diff,
    diffBusy,
    diffError,
    refresh,
    acceptStatus,
    readHistory,
    historyAnchor,
    readCommit,
    selectLocal: (side: LocalSide, id: number) => {
      const file = groups.value
        .find((group) => group.side === side)
        ?.files.find((file) => file.id === id);
      if (file) localSelection.value = { side, path: file.path };
    },
    expandDiff: () => {
      if (diffTarget.value && !diffBusy.value)
        void readDiff(diffTarget.value, true);
    },
    retryDiff: () => {
      if (diffTarget.value) void readDiff(diffTarget.value, false);
    },
    stageFile: (fileId: number, revision: string | null) =>
      changeFiles(fileId, revision, true),
    unstageFile: (fileId: number, revision: string | null) =>
      changeFiles(fileId, revision, false),
    discardWorktreeChange,
    applyHunk,
    changeGroup,
    createCommit,
    preview,
  };
}
