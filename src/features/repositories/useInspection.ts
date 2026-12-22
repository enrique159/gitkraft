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
  type Commit,
  type Diff,
  type DiffRequest,
  type Page,
  type Side,
  type Status,
} from "../../shared/ipc/repository";
import type { FileEntry } from "../changes/FileList.vue";

type LocalSide = Exclude<Side, "commit">;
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
  { side: "conflict", label: "Conflictos", status: "conflict" },
  { side: "index", label: "Preparados", status: "index" },
  { side: "worktree", label: "Pendientes", status: "worktree" },
  { side: "untracked", label: "Sin seguimiento", status: "untracked" },
];
export const endpoints: Record<LocalSide, [string, string]> = {
  index: ["HEAD", "Índice"],
  worktree: ["Índice", "Directorio de trabajo"],
  untracked: ["Archivo vacío", "Directorio de trabajo"],
  conflict: ["Versiones del índice", "Directorio de trabajo"],
};

export function useInspection(repoId: string, isOpening: () => boolean) {
  const view = ref<"changes" | "history">("changes");
  const status = shallowRef<Status>();
  const statusBusy = ref(false);
  const statusError = ref("");
  const statusAt = ref<Date>();
  const history = shallowRef<Page>();
  const historyBusy = ref(false);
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

  async function readStatus() {
    if (statusBusy.value) return;
    statusBusy.value = true;
    statusError.value = "";
    try {
      const value = await getStatus(repoId);
      if (!active) return;
      status.value = value;
      statusAt.value = new Date();
      if (localSelection.value && !localFile.value) {
        const old = localSelection.value;
        const replacement = groups.value
          .flatMap((group) =>
            group.files.map((file) => ({ side: group.side, path: file.path })),
          )
          .find(({ path }) => path === old.path);
        localSelection.value = replacement;
      }
    } catch (error) {
      if (active) statusError.value = repositoryError(error);
    } finally {
      statusBusy.value = false;
    }
  }

  async function readHistory(more = false) {
    const previous = history.value;
    if (historyBusy.value || (more && !previous?.cursor)) return;
    historyBusy.value = true;
    historyError.value = "";
    try {
      const next = await listCommits(
        repoId,
        more ? (previous?.cursor ?? null) : null,
        previous?.version ?? null,
      );
      if (!active) return;
      if (more && previous?.version === next.version)
        history.value = { ...next, rows: [...previous.rows, ...next.rows] };
      else if (previous?.version !== next.version) history.value = next;
    } catch (error) {
      if (active) historyError.value = repositoryError(error);
    } finally {
      historyBusy.value = false;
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
    const requested = append ? blocks + 1 : 1;
    try {
      const value = await getDiff({ ...request, blocks: requested });
      if (active && sequence === diffSequence) {
        diff.value = value;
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
    readHistory,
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
  };
}
