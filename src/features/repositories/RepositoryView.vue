<script setup lang="ts">
import {
  computed,
  nextTick,
  ref,
  shallowRef,
  watch,
  onMounted,
  onBeforeUnmount,
} from "vue";
import {
  blameFile,
  listFileHistory,
  repositoryError,
  searchHistory,
  type Page,
  type HunkAction,
  type Status,
  type Repository,
  type FileContext,
  type BlamePage,
  type ShortcutAction,
  type ShortcutBindings,
} from "../../shared/ipc/repository";
import BranchPicker from "./BranchPicker.vue";
import CollaborationView from "./CollaborationView.vue";
import RevisionComparison from "./RevisionComparison.vue";
import AppIcon from "../../shared/ui/AppIcon.vue";
import HistoryList from "../history/HistoryList.vue";
import HistorySearchResults from "../history/HistorySearchResults.vue";
import BlameList from "../history/BlameList.vue";
import FileList from "../changes/FileList.vue";
import DiffViewer from "../changes/DiffViewer.vue";
import ConflictEditor from "../changes/ConflictEditor.vue";
import RecoveryView from "./RecoveryView.vue";
import type { OperationAction } from "../../shared/ipc/repository";
import { endpoints, useInspection } from "./useInspection";

const props = defineProps<{
  repository: Repository;
  opening: boolean;
  desktop: boolean;
  reportProgress: (id: string, message: string) => void;
  error: string;
  identityConfigured: boolean;
  shortcuts: ShortcutBindings;
}>();
const emit = defineEmits<{
  open: [];
  close: [];
  worktreeOpened: [repository: Repository];
}>();
const {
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
  historyAnchor,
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
  readCommit,
  selectLocal,
  expandDiff,
  retryDiff,
  stageFile,
  unstageFile,
  discardWorktreeChange,
  applyHunk,
  changeGroup,
  createCommit,
  preview,
} = useInspection(props.repository.id, () => props.opening);
const inspector = ref<HTMLElement>();
const collectionBody = ref<HTMLElement>();
const workbench = ref<HTMLElement>();
const navigationCollapsed = ref(false);
const changesWidth = ref(39);
const resizingChanges = ref(false);
const collaborationView = ref<InstanceType<typeof CollaborationView>>();
const recoveryView = ref<InstanceType<typeof RecoveryView>>();
const collaborationVisited = ref(false);
const recoveryVisited = ref(false);
const revisionComparison = ref<InstanceType<typeof RevisionComparison>>();
const historyList = ref<InstanceType<typeof HistoryList>>();
const historySearchInput = ref<HTMLInputElement>();
const resultList = ref<InstanceType<typeof HistorySearchResults>>();
const historySearch = ref("");
function focusSearch() {
  mobileDetail.value = false;
  void nextTick(() => {
    historySearchInput.value?.focus();
    historySearchInput.value?.select();
  });
}
function clearSearch() {
  historySearch.value = "";
  focusSearch();
}
function appShortcut(event: Event) {
  const action = (event as CustomEvent<ShortcutAction>).detail;
  if (action === "searchHistory" && view.value === "history") focusSearch();
  if (action === "createCommit" && view.value === "changes")
    void submitCommit();
}
onMounted(() => window.addEventListener("gitkraft:shortcut", appShortcut));
onBeforeUnmount(() =>
  window.removeEventListener("gitkraft:shortcut", appShortcut),
);
async function revealCommit(id: string) {
  if (!history.value?.rows.some((row) => row.id === id)) {
    if (!props.desktop || !(await readHistory(false, id))) return;
  }
  historySearch.value = "";
  mobileDetail.value = false;
  void readCommit(id);
  void nextTick(() => historyList.value?.reveal(id));
}
const searchTerm = computed(() =>
  historySearch.value.trim().toLocaleLowerCase(),
);
const searched = shallowRef<Page>();
const searchBusy = ref(false);
const searchError = ref("");
let searchGeneration = 0;
let searchQueue = Promise.resolve();

function requestSearch(more = false) {
  const term = searchTerm.value;
  const generation = searchGeneration;
  const previous = more ? searched.value : undefined;
  if (
    !term ||
    !props.desktop ||
    (more && (!previous?.cursor || searchBusy.value))
  )
    return;
  searchBusy.value = true;
  searchError.value = "";
  searchQueue = searchQueue.then(async () => {
    if (generation !== searchGeneration) return;
    try {
      let cursor = previous?.cursor ?? null;
      let next: Page;
      // Empty internal pages are traversed without requiring a click.
      do {
        next = await searchHistory(props.repository.id, term, cursor);
        if (generation !== searchGeneration) return;
        cursor = next.cursor;
      } while (!next.rows.length && cursor);
      searched.value = previous
        ? { ...next, rows: [...previous.rows, ...next.rows] }
        : next;
    } catch (reason) {
      if (generation === searchGeneration)
        searchError.value = repositoryError(reason);
    } finally {
      if (generation === searchGeneration) searchBusy.value = false;
    }
  });
}

watch(
  [searchTerm, () => history.value?.version],
  ([term], previous, cleanup) => {
    if (!props.desktop) return;
    // Anchoring the graph while returning from search does not restart a cleared query.
    ++searchGeneration;
    searched.value = undefined;
    searchError.value = "";
    searchBusy.value = !!term;
    if (!term) return;
    const timer = setTimeout(
      () => requestSearch(),
      previous?.[0] === term ? 0 : 180,
    );
    cleanup(() => clearTimeout(timer));
  },
);
onBeforeUnmount(() => {
  ++searchGeneration;
});

const searchResults = computed(() => {
  const term = searchTerm.value;
  if (!term) return [];
  if (props.desktop) return searched.value?.rows ?? [];
  return (history.value?.rows ?? []).filter((row) =>
    [row.subject, row.author, row.id, ...row.refs].some((value) =>
      value.toLocaleLowerCase().includes(term),
    ),
  );
});
const mobileDetail = ref(false);
const changesButton = ref<HTMLButtonElement>();
const historyButton = ref<HTMLButtonElement>();
const collaborationButton = ref<HTMLButtonElement>();
const recoveryButton = ref<HTMLButtonElement>();
const navigationButtons = {
  changes: changesButton,
  history: historyButton,
  collaboration: collaborationButton,
  recovery: recoveryButton,
};
function toggleNavigation() {
  navigationCollapsed.value = !navigationCollapsed.value;
}
function navigationWidth(width: number) {
  return navigationCollapsed.value
    ? 64
    : Math.min(360, Math.max(142, width * 0.15));
}
function changesBounds() {
  const width = workbench.value?.getBoundingClientRect().width ?? 0;
  const navWidth = navigationWidth(width);
  return {
    width,
    minimum: 245,
    maximum: Math.max(245, width - navWidth - 280),
  };
}
function currentChangesWidth() {
  const { width, minimum, maximum } = changesBounds();
  return Math.min(
    maximum,
    Math.max(minimum, (width * changesWidth.value) / 100),
  );
}
function setChangesWidth(width: number) {
  const bounds = changesBounds();
  if (!bounds.width) return;
  const next = Math.min(bounds.maximum, Math.max(bounds.minimum, width));
  changesWidth.value = (next / bounds.width) * 100;
}
function startChangesResize(event: PointerEvent) {
  if (event.button !== 0) return;
  event.preventDefault();
  resizingChanges.value = true;
  (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
  moveChangesResize(event);
}
function moveChangesResize(event: PointerEvent) {
  if (!resizingChanges.value || !workbench.value) return;
  const bounds = workbench.value.getBoundingClientRect();
  setChangesWidth(event.clientX - bounds.left - navigationWidth(bounds.width));
}
function endChangesResize() {
  resizingChanges.value = false;
}
function adjustChangesWidth(event: KeyboardEvent) {
  const width = currentChangesWidth();
  const step = 24;
  if (event.key === "ArrowLeft") setChangesWidth(width - step);
  else if (event.key === "ArrowRight") setChangesWidth(width + step);
  else if (event.key === "Home") setChangesWidth(245);
  else if (event.key === "End") setChangesWidth(changesBounds().maximum);
  else return;
  event.preventDefault();
}
const branch = computed(
  () =>
    status.value?.branch ??
    (status.value?.head
      ? `HEAD separado · ${status.value.head.slice(0, 7)}`
      : ""),
);
const time = new Intl.DateTimeFormat("es", { timeStyle: "medium" });
const comparison = computed<[string, string]>(() => {
  if (view.value === "history" && commit.value)
    return [
      commit.value.parent?.slice(0, 7) ?? "Árbol vacío",
      commit.value.id.slice(0, 7),
    ];
  if (localSelection.value?.side === "index" && !status.value?.head)
    return ["Árbol vacío", "Index"];
  return localSelection.value ? endpoints[localSelection.value.side] : ["", ""];
});
const headline = computed(() =>
  view.value === "history" ? "Detalle del commit" : "Diferencias",
);
const selectedFile = computed(() =>
  view.value === "changes"
    ? localFile.value
    : view.value === "history"
      ? commitFile.value
      : undefined,
);
const selectedFileContext = computed<FileContext | undefined>(() => {
  if (
    view.value === "changes" &&
    status.value &&
    localSelection.value &&
    localFile.value
  ) {
    return {
      source: "status",
      version: status.value.version,
      fileId: localFile.value.id,
    };
  }
  if (view.value === "history" && commit.value && commitFile.value) {
    return {
      source: "commit",
      version: commit.value.version,
      fileId: commitFile.value.id,
    };
  }
  return undefined;
});
const selectedFileKey = computed(() => {
  const context = selectedFileContext.value;
  return context
    ? `${context.source}:${context.version}:${context.fileId}`
    : "";
});
const fileHistoryOpen = ref(false);
const fileHistoryBusy = ref(false);
const fileHistoryError = ref("");
const fileHistoryPage = shallowRef<Page>();
const blameOpen = ref(false);
const blameBusy = ref(false);
const blameError = ref("");
const blamePage = shallowRef<BlamePage>();
let fileRequest = 0;
watch(selectedFileKey, () => {
  ++fileRequest;
  fileHistoryOpen.value = false;
  fileHistoryPage.value = undefined;
  fileHistoryError.value = "";
  blameOpen.value = false;
  blamePage.value = undefined;
  blameError.value = "";
});

async function showFileHistory(more = false) {
  const context = selectedFileContext.value;
  if (!context || fileHistoryBusy.value) return;
  const previous = more ? fileHistoryPage.value : undefined;
  if (more && !previous?.cursor) return;
  fileHistoryOpen.value = true;
  fileHistoryBusy.value = true;
  fileHistoryError.value = "";
  const request = ++fileRequest;
  const key = selectedFileKey.value;
  try {
    const next = await listFileHistory(
      props.repository.id,
      context,
      previous?.cursor ?? null,
    );
    if (request !== fileRequest || key !== selectedFileKey.value) return;
    fileHistoryPage.value = previous
      ? { ...next, rows: [...previous.rows, ...next.rows] }
      : next;
  } catch (reason) {
    if (request === fileRequest)
      fileHistoryError.value = repositoryError(reason);
  } finally {
    if (request === fileRequest) fileHistoryBusy.value = false;
  }
}

async function showBlame() {
  const context = selectedFileContext.value;
  if (!context || blameBusy.value) return;
  blameOpen.value = true;
  blameBusy.value = true;
  blameError.value = "";
  const request = ++fileRequest;
  const key = selectedFileKey.value;
  try {
    const next = await blameFile(props.repository.id, context);
    if (request === fileRequest && key === selectedFileKey.value)
      blamePage.value = next;
  } catch (reason) {
    if (request === fileRequest) blameError.value = repositoryError(reason);
  } finally {
    if (request === fileRequest) blameBusy.value = false;
  }
}

function openAttributedCommit(id: string) {
  switchView("history");
  chooseCommit(id);
}
const canInspect = computed(() =>
  view.value === "changes"
    ? !!localFile.value
    : view.value === "history" && !!commitSelection.value,
);
const pathCopied = ref(false);
const copyError = ref(false);
const commitMessage = ref("");
const commitNotice = ref("");
const commitCollapsed = ref(false);
function toggleCommitPanel() {
  commitCollapsed.value = !commitCollapsed.value;
}
const mac = navigator.platform.startsWith("Mac");
const replaceDialog = ref<HTMLDialogElement>();
const discardDialog = ref<HTMLDialogElement>();
const hunkDiscardDialog = ref<HTMLDialogElement>();
const hunkDiscardReview = ref<{ id: string; path: string; patch: string }>();
const discardReview = ref<{
  fileId: number;
  path: string;
  expectedVersion: string;
  revision: string;
  kind: "patch" | "binary";
  preview: string;
  previewShortened: boolean;
}>();
const replacement = ref<{
  action: "stage" | "unstage";
  fileId: number;
  revision: string | null;
  staged: string;
  working: string;
}>();
const stagedCount = computed(
  () =>
    status.value?.files.filter((file) => file.index && !file.conflict).length ??
    0,
);
const selectedAction = computed(() => {
  if (view.value !== "changes" || !localSelection.value || !localFile.value)
    return null;
  if (localSelection.value.side === "index" && localFile.value.index)
    return "unstage" as const;
  if (
    (localSelection.value.side === "worktree" ||
      localSelection.value.side === "untracked") &&
    (localFile.value.worktree || localFile.value.untracked)
  )
    return "stage" as const;
  return null;
});
const canDiscardSelected = computed(() => {
  const file = localFile.value;
  const currentDiff = diff.value;
  return (
    view.value === "changes" &&
    localSelection.value?.side === "worktree" &&
    !!file?.worktree &&
    !file.conflict &&
    !file.untracked &&
    !file.submodule &&
    !file.originalPath &&
    !status.value?.operation &&
    !!currentDiff?.revision &&
    !currentDiff.truncated &&
    (currentDiff.kind === "patch" || currentDiff.kind === "binary")
  );
});
const hunkActions = computed<HunkAction[]>(() => {
  const file = localFile.value;
  if (
    view.value !== "changes" ||
    !file ||
    file.conflict ||
    file.submodule ||
    !!file.originalPath ||
    !!status.value?.operation ||
    mutationBusy.value
  )
    return [];
  if (localSelection.value?.side === "index" && file.index) return ["unstage"];
  if (localSelection.value?.side === "worktree" && file.worktree)
    return ["stage", "discard"];
  return [];
});

function showDetail() {
  pathCopied.value = false;
  copyError.value = false;
  mobileDetail.value = true;
  if (window.matchMedia?.("(max-width: 780px)").matches)
    void nextTick(() => inspector.value?.focus());
}
function back() {
  mobileDetail.value = false;
  void nextTick(() => {
    if (view.value === "history") {
      if (searchTerm.value) {
        const index = searchResults.value.findIndex(
          (row) => row.id === commitSelection.value,
        );
        if (index >= 0) void resultList.value?.focusRow(index);
        else focusSearch();
      } else historyList.value?.focus();
    } else {
      const group =
        localSelection.value &&
        document.getElementById(`files-${localSelection.value.side}`);
      (group || changesButton.value)?.focus();
    }
  });
}
function chooseCommit(id: string) {
  showDetail();
  void readCommit(id);
}
function switchView(next: typeof view.value) {
  mobileDetail.value = false;
  if (next === "collaboration") collaborationVisited.value = true;
  if (next === "recovery") recoveryVisited.value = true;
  view.value = next;
  void nextTick(() => navigationButtons[next].value?.focus());
}
function applyReviewedHunk(id: string, action: HunkAction) {
  if (action !== "discard") {
    void applyHunk(id, action);
    return;
  }
  const file = localFile.value;
  const current = diff.value;
  const hunk = current?.hunks.find((item) => item.id === id);
  if (!file || !hunk || !current) return;
  hunkDiscardReview.value = {
    id,
    path: file.path,
    patch: current.text.split("\n").slice(hunk.start, hunk.end).join("\n"),
  };
  hunkDiscardDialog.value?.showModal();
}
async function confirmHunkDiscard() {
  const review = hunkDiscardReview.value;
  if (!review || mutationBusy.value) return;
  hunkDiscardDialog.value?.close();
  await applyHunk(review.id, "discard");
}
function receiveStatus(next: Status) {
  acceptStatus(next);
}
function runOperation(action: OperationAction) {
  if (!status.value?.version) return;
  switchView("recovery");
  void nextTick(() => recoveryView.value?.run(action));
}
function refreshRepository(branchChanged = false) {
  refresh();
  void collaborationView.value?.load(branchChanged);
}
async function copy(value: string) {
  try {
    await navigator.clipboard.writeText(value);
    pathCopied.value = true;
    copyError.value = false;
  } catch {
    copyError.value = true;
  }
}
async function showReplacement(action: "stage" | "unstage", fileId: number) {
  const [staged, working] = await Promise.all([
    preview("index", fileId),
    preview("worktree", fileId),
  ]);
  if (!staged || !working) return;
  replacement.value = {
    action,
    fileId,
    revision: working.revision,
    staged: staged.text,
    working: working.text,
  };
  replaceDialog.value?.showModal();
}

async function performSelectedAction() {
  const action = selectedAction.value;
  const file = localFile.value;
  if (!action || !file || mutationBusy.value) return;
  commitNotice.value = "";
  if (action === "stage" && file.index && file.worktree) {
    await showReplacement(action, file.id);
    return;
  }
  if (action === "unstage" && file.worktree) {
    await showReplacement(action, file.id);
    return;
  }
  const revision = action === "stage" ? (diff.value?.revision ?? null) : null;
  if (action === "stage") await stageFile(file.id, revision);
  else await unstageFile(file.id, null);
}

function reviewDiscard() {
  const file = localFile.value;
  const currentStatus = status.value;
  const currentDiff = diff.value;
  if (
    !canDiscardSelected.value ||
    !file ||
    !currentStatus ||
    !currentDiff?.revision
  )
    return;
  const previewLimit = 16_384;
  discardReview.value = {
    fileId: file.id,
    path: file.path,
    expectedVersion: currentStatus.version,
    revision: currentDiff.revision,
    kind: currentDiff.kind as "patch" | "binary",
    preview: currentDiff.text.slice(0, previewLimit),
    previewShortened: currentDiff.text.length > previewLimit,
  };
  discardDialog.value?.showModal();
}

async function confirmDiscard() {
  const review = discardReview.value;
  if (!review || mutationBusy.value) return;
  discardDialog.value?.close();
  await discardWorktreeChange(
    review.fileId,
    review.revision,
    review.expectedVersion,
  );
}

async function confirmReplacement() {
  const current = replacement.value;
  if (!current || mutationBusy.value) return;
  replaceDialog.value?.close();
  if (current.action === "stage")
    await stageFile(current.fileId, current.revision);
  else await unstageFile(current.fileId, current.revision);
}

async function submitCommit() {
  if (!commitMessage.value.trim() || createBusy.value || mutationBusy.value)
    return;
  commitNotice.value = "";
  const id = await createCommit(commitMessage.value);
  if (id) {
    commitMessage.value = "";
    commitNotice.value = `Commit creado · ${id.slice(0, 7)}`;
  }
}

function shortcutLabel(binding: string) {
  return binding
    .split("+")
    .map((part) => {
      if (part === "Mod") return mac ? "⌘" : "Ctrl";
      if (part === "Shift") return mac ? "⇧" : "Shift";
      if (part === "Alt") return mac ? "⌥" : "Alt";
      if (part === "Enter") return mac ? "↵" : "Enter";
      if (part === "Space") return "Espacio";
      return part;
    })
    .join(" + ");
}
function ariaShortcut(binding: string) {
  return binding
    .split("+")
    .map((part) => (part === "Mod" ? (mac ? "Meta" : "Control") : part))
    .join("+");
}
</script>

<template>
  <main
    class="inspection"
    aria-labelledby="repo-name"
    :data-detail="mobileDetail && canInspect"
  >
    <div class="repo-bar">
      <div class="repo-leading">
        <div class="repo-identity">
          <div class="repository-icon"><AppIcon name="folder" /></div>
          <div class="repo-heading">
            <h1 id="repo-name" :title="repository.root">
              <bdi>{{ repository.name }}</bdi>
            </h1>
            <div
              v-if="!desktop || (status && !status.head) || status?.operation"
              class="repo-context"
            >
              <template v-if="!desktop">
                <AppIcon name="branch" /><bdi>{{
                  branch || "Branch pendiente"
                }}</bdi>
              </template>
              <span v-if="status && !status.head">Sin commits</span>
              <span v-if="status?.operation" class="operation"
                >{{ status.operation }} en curso</span
              >
            </div>
          </div>
        </div>
        <BranchPicker
          v-if="desktop"
          :repo-id="repository.id"
          :branch="branch"
          :changed-files="status?.files.length ?? 0"
          :disabled="opening || mutationBusy || createBusy"
          @refreshed="refreshRepository(true)"
        />
      </div>
      <div class="repo-actions">
        <button
          class="control icon-control"
          aria-label="Abrir repositorio"
          data-tooltip="Abrir repositorio"
          title="Abrir repositorio"
          :aria-disabled="opening"
          @click="$emit('open')"
        >
          <AppIcon name="folder" />
        </button>
        <button
          class="control icon-control"
          aria-label="Actualizar repositorio"
          data-tooltip="Actualizar repositorio"
          title="Actualizar repositorio"
          :aria-disabled="statusBusy && historyBusy"
          @click="refreshRepository()"
        >
          <AppIcon name="refresh" />
        </button>
        <button
          class="icon-button"
          aria-label="Cerrar repositorio"
          title="Cerrar repositorio"
          :disabled="opening"
          @click="$emit('close')"
        >
          <AppIcon name="close" />
        </button>
      </div>
    </div>
    <p v-if="error" class="panel-message open-error" role="alert">
      {{ error }}
    </p>
    <div
      ref="workbench"
      class="workbench"
      :class="{ 'navigation-collapsed': navigationCollapsed }"
      :style="{
        '--nav-width': navigationCollapsed
          ? '64px'
          : 'clamp(142px, 15%, 320px)',
        '--changes-width': `${changesWidth}%`,
      }"
    >
      <div
        class="navigation"
        :class="{ 'navigation-collapsed': navigationCollapsed }"
      >
        <nav
          id="repo-navigation"
          aria-label="Vistas del repositorio"
          class="repo-nav"
        >
          <button
            ref="changesButton"
            aria-controls="changes-view"
            :aria-label="
              navigationCollapsed
                ? status
                  ? `Cambios, ${status.files.length} archivos`
                  : 'Cambios'
                : undefined
            "
            title="Cambios"
            :aria-current="view === 'changes' ? 'page' : undefined"
            @click="switchView('changes')"
          >
            <AppIcon name="changes" /><span
              v-show="!navigationCollapsed"
              class="nav-label"
              >Cambios</span
            >
            <span
              v-if="status"
              class="count"
              :aria-label="`${status.files.length} archivos`"
              >{{ status.files.length }}</span
            >
          </button>
          <button
            ref="historyButton"
            aria-controls="history-view"
            :aria-label="navigationCollapsed ? 'Historial' : undefined"
            title="Historial"
            :aria-current="view === 'history' ? 'page' : undefined"
            @click="switchView('history')"
          >
            <AppIcon name="branch" /><span
              v-show="!navigationCollapsed"
              class="nav-label"
              >Historial</span
            >
          </button>
          <button
            v-if="desktop"
            ref="collaborationButton"
            :aria-label="navigationCollapsed ? 'Colaboración' : undefined"
            title="Colaboración"
            :aria-controls="
              collaborationVisited ? 'collaboration-view' : undefined
            "
            :aria-current="view === 'collaboration' ? 'page' : undefined"
            @click="switchView('collaboration')"
          >
            <AppIcon name="collaboration" /><span
              v-show="!navigationCollapsed"
              class="nav-label"
              >Colaboración</span
            >
          </button>
          <button
            v-if="desktop"
            ref="recoveryButton"
            aria-controls="recovery-view"
            :aria-label="navigationCollapsed ? 'Recuperación' : undefined"
            title="Recuperación"
            :aria-current="view === 'recovery' ? 'page' : undefined"
            @click="switchView('recovery')"
          >
            <AppIcon name="changes" /><span
              v-show="!navigationCollapsed"
              class="nav-label"
              >Recuperación</span
            >
          </button>
        </nav>
        <button
          v-if="desktop"
          type="button"
          class="icon-button repo-nav-toggle"
          :aria-label="
            navigationCollapsed ? 'Expandir navegación' : 'Contraer navegación'
          "
          :aria-expanded="!navigationCollapsed"
          aria-controls="repo-navigation"
          :title="
            navigationCollapsed ? 'Expandir navegación' : 'Contraer navegación'
          "
          @click="toggleNavigation"
        >
          <AppIcon
            :name="navigationCollapsed ? 'chevronRight' : 'chevronLeft'"
          />
        </button>
      </div>
      <section
        v-show="view === 'changes'"
        id="changes-view"
        class="collection"
        aria-labelledby="changes-title"
      >
        <div class="panel-bar">
          <h2 id="changes-title">Cambios locales</h2>
          <span v-if="statusBusy" role="status">{{
            status ? "Actualizando…" : "Cargando…"
          }}</span>
        </div>
        <div ref="collectionBody" class="collection-body">
          <p v-if="mutationBusy" class="panel-message" role="status">
            Actualizando el index…
          </p>
          <p v-if="statusError" class="panel-message" role="alert">
            {{ statusError }}
            {{ status ? "Se muestra la última lectura." : "" }}
          </p>
          <p v-if="mutationError" class="panel-message" role="alert">
            {{ mutationError }}
          </p>
          <div
            v-if="status && !status.files.length"
            class="panel-message empty-panel"
          >
            <AppIcon name="changes" /><strong>Sin cambios locales</strong>
            <button class="control" @click="switchView('history')">
              Ver historial
            </button>
          </div>
          <div
            v-for="group in groups.filter(({ files }) => files.length)"
            :key="group.side"
            class="file-group"
          >
            <h3>
              {{ group.label }}
              <span class="count">{{ group.files.length }}</span>
              <button
                v-if="group.side !== 'conflict'"
                class="control icon-control group-action"
                :disabled="
                  mutationBusy ||
                  statusBusy ||
                  !!statusError ||
                  createBusy ||
                  mutationBusy ||
                  !group.files.some(
                    (file) => !file.submodule && !(file.index && file.worktree),
                  )
                "
                :aria-label="`${group.side === 'index' ? 'Unstage' : 'Stage'} archivos disponibles de ${group.label}`"
                :data-tooltip="`${group.side === 'index' ? 'Unstage' : 'Stage'} archivos disponibles de ${group.label}`"
                :title="`${group.side === 'index' ? 'Unstage' : 'Stage'} archivos disponibles de ${group.label}`"
                @click="changeGroup(group.side)"
              >
                <AppIcon :name="group.side === 'index' ? 'unstage' : 'stage'" />
              </button>
            </h3>
            <p
              v-if="
                group.side !== 'conflict' &&
                group.files.some(
                  (file) => file.submodule || (file.index && file.worktree),
                )
              "
              class="group-note"
            >
              Los submódulos y archivos con cambios staged y unstaged quedan
              fuera de esta acción. Revisa los archivos con ambos cambios por
              separado.
            </p>
            <FileList
              :id="`files-${group.side}`"
              :label="group.label"
              :list-id="group.side"
              :files="group.files"
              :scroll-root="collectionBody"
              :selected="
                localSelection?.side === group.side
                  ? (localFile?.id ?? null)
                  : null
              "
              @select="
                selectLocal(group.side, $event);
                showDetail();
              "
            />
          </div>
        </div>
        <section
          class="commit-panel"
          :class="{ 'commit-panel-collapsed': commitCollapsed }"
          aria-label="Crear commit"
        >
          <div class="commit-header">
            <h3>Crear commit</h3>
            <div class="commit-header-actions">
              <span
                v-show="!commitCollapsed"
                v-if="statusAt"
                class="commit-updated"
                >Actualizado a las {{ time.format(statusAt) }}</span
              >
              <button
                type="button"
                class="control icon-control commit-toggle"
                :aria-label="
                  commitCollapsed
                    ? 'Expandir panel de commit'
                    : 'Colapsar panel de commit'
                "
                :aria-expanded="!commitCollapsed"
                aria-controls="commit-content"
                :data-tooltip="
                  commitCollapsed
                    ? 'Expandir panel de commit'
                    : 'Colapsar panel de commit'
                "
                :title="
                  commitCollapsed
                    ? 'Expandir panel de commit'
                    : 'Colapsar panel de commit'
                "
                @click="toggleCommitPanel"
              >
                <AppIcon
                  :name="commitCollapsed ? 'chevronUp' : 'chevronDown'"
                />
              </button>
            </div>
          </div>
          <form
            v-show="!commitCollapsed"
            id="commit-content"
            class="commit-form"
            @submit.prevent="submitCommit"
          >
            <label class="sr-only" for="commit-message"
              >Mensaje del commit</label
            >
            <textarea
              id="commit-message"
              v-model="commitMessage"
              rows="2"
              placeholder="Mensaje del commit"
              maxlength="65536"
              :aria-keyshortcuts="ariaShortcut(shortcuts.createCommit)"
            />
            <div class="commit-submit-row">
              <span>{{ stagedCount }} staged</span>
              <button
                class="primary commit-submit"
                type="submit"
                :title="
                  !identityConfigured
                    ? 'Configura la identidad para commits en Configuración'
                    : undefined
                "
                :disabled="
                  createBusy ||
                  statusBusy ||
                  !stagedCount ||
                  !commitMessage.trim() ||
                  !identityConfigured
                "
              >
                {{ createBusy ? "Creando…" : "Crear commit" }}
                <kbd aria-hidden="true">{{
                  shortcutLabel(shortcuts.createCommit)
                }}</kbd>
              </button>
            </div>
            <p v-if="createError" class="panel-message" role="alert">
              {{ createError }}
            </p>
            <p v-if="commitNotice" class="panel-message" role="status">
              {{ commitNotice }}
            </p>
          </form>
        </section>
      </section>
      <div
        v-if="desktop && view === 'changes'"
        class="panel-resizer"
        :class="{ 'is-resizing': resizingChanges }"
        role="separator"
        aria-orientation="vertical"
        aria-label="Cambiar ancho del panel de cambios"
        aria-controls="changes-view inspector-panel"
        tabindex="0"
        :aria-valuemin="245"
        :aria-valuemax="changesBounds().maximum"
        :aria-valuenow="Math.round(currentChangesWidth())"
        @pointerdown="startChangesResize"
        @pointermove="moveChangesResize"
        @pointerup="endChangesResize"
        @pointercancel="endChangesResize"
        @keydown="adjustChangesWidth"
      />
      <section
        v-show="view === 'history'"
        id="history-view"
        class="collection"
        aria-labelledby="history-title"
      >
        <div class="panel-bar">
          <h2 id="history-title">Historial</h2>
          <button
            v-if="desktop"
            class="control"
            @click="
              revisionComparison?.show(
                commit?.parent ?? '',
                commit?.id ?? status?.head ?? '',
              )
            "
          >
            Comparar revisiones
          </button>
          <span role="status">
            <template v-if="historyBusy">Cargando…</template>
            <template v-else-if="desktop && searchTerm">
              {{ searchResults.length }}
              {{
                searchResults.length === 1 ? "coincidencia" : "coincidencias"
              }}
            </template>
            <template v-else-if="history?.rows.length">
              <template v-if="searchTerm"
                >{{ searchResults.length }} de
              </template>
              {{ history.rows.length }}
              {{
                history.rows.length === 1
                  ? "commit cargado"
                  : "commits cargados"
              }}
            </template>
          </span>
        </div>
        <p v-if="historyError" class="panel-message" role="alert">
          {{ historyError }}
        </p>
        <div v-if="history?.rows.length" class="history-search">
          <div class="search-box">
            <AppIcon name="search" />
            <input
              id="history-search"
              ref="historySearchInput"
              :aria-keyshortcuts="ariaShortcut(shortcuts.searchHistory)"
              v-model="historySearch"
              type="search"
              :aria-label="
                desktop
                  ? 'Buscar en el historial'
                  : 'Buscar en commits cargados'
              "
              placeholder="Asunto, autor, referencia o ID"
              @input="mobileDetail = false"
              @keydown.esc.prevent="clearSearch"
              @keydown.down.prevent="resultList?.focusRow(0)"
            />
            <button
              v-if="historySearch"
              title="Limpiar búsqueda"
              aria-label="Limpiar búsqueda"
              @click="clearSearch"
            >
              <AppIcon name="close" />
            </button>
            <kbd v-else aria-hidden="true">{{
              shortcutLabel(shortcuts.searchHistory)
            }}</kbd>
          </div>
          <p v-if="desktop && searchBusy" role="status">
            Buscando en el historial…
          </p>
          <p v-if="desktop && searchError" role="alert">{{ searchError }}</p>
          <button
            v-if="desktop && searchError"
            class="control"
            @click="requestSearch()"
          >
            Reiniciar búsqueda
          </button>
          <p v-if="!desktop && searchTerm && history.cursor" role="status">
            Puede haber más coincidencias al cargar otros commits.
          </p>
        </div>
        <template v-if="searchTerm && history?.rows.length">
          <HistorySearchResults
            v-if="searchResults.length"
            ref="resultList"
            :key="searchTerm + ':' + history.version"
            :rows="searchResults"
            :term="searchTerm"
            :selected="commitSelection"
            @select="chooseCommit"
            @reveal="revealCommit"
          />
          <div v-else-if="!searchBusy && !searchError" class="no-results">
            <AppIcon name="search" />
            <strong>Sin coincidencias</strong>
            <p class="panel-message">
              Prueba con otro asunto, autor, referencia o ID.
            </p>
            <button class="control" @click="clearSearch">
              Volver al grafo
            </button>
          </div>
        </template>
        <HistoryList
          v-else-if="history?.rows.length"
          ref="historyList"
          :key="history.version"
          :rows="history.rows"
          :selected="commitSelection"
          @select="chooseCommit"
        />
        <p v-else-if="history" class="panel-message empty-panel">
          Aún no hay commits en las referencias de este repositorio.
        </p>
        <div v-if="desktop && historyAnchor && !searchTerm" class="panel-foot">
          <button
            class="control"
            :disabled="historyBusy"
            @click="readHistory(false, null)"
          >
            Volver al historial de todas las referencias
          </button>
        </div>
        <div
          v-if="desktop && searchTerm && searched?.cursor"
          class="panel-foot"
        >
          <button
            class="control"
            :disabled="searchBusy"
            @click="requestSearch(true)"
          >
            Cargar más coincidencias
          </button>
        </div>
        <div
          v-if="history?.cursor && (!desktop || !searchTerm)"
          class="panel-foot"
        >
          <button
            class="control"
            :aria-disabled="historyBusy"
            @click="readHistory(true)"
          >
            Cargar más commits
          </button>
        </div>
      </section>
      <section
        v-show="view !== 'collaboration' && view !== 'recovery'"
        ref="inspector"
        id="inspector-panel"
        class="inspector"
        tabindex="-1"
        aria-labelledby="inspector-title"
      >
        <div class="panel-bar">
          <button class="control back-button" @click="back">‹ Volver</button>
          <h2 id="inspector-title">{{ headline }}</h2>
        </div>
        <p v-if="!canInspect" class="panel-message empty-panel">
          {{
            view === "changes"
              ? "Selecciona un archivo para revisar sus cambios."
              : "Selecciona un commit para ver su detalle."
          }}
        </p>
        <div v-if="view === 'history' && canInspect" class="commit-details">
          <p v-if="commitBusy" class="panel-message" role="status">
            Cargando commit…
          </p>
          <p v-if="commitError" class="panel-message" role="alert">
            {{ commitError }}
          </p>
          <button
            v-if="commitError && commitSelection"
            class="control retry"
            @click="readCommit(commitSelection)"
          >
            Reintentar
          </button>
          <template v-if="commit">
            <div class="commit-meta">
              <pre>{{ commit.message }}</pre>
              <div>
                <bdi>{{ commit.author }}</bdi> ·
                <time :datetime="commit.date">{{ commit.date }}</time>
              </div>
              <div class="commit-id">
                <code :title="commit.id">{{ commit.id }}</code><button
                  class="control"
                  @click="copy(commit.id)"
                >
                  Copiar ID
                </button>
              </div>
              <div class="commit-actions">
                <button
                  class="control"
                  :disabled="!!status?.operation"
                  @click="
                    runOperation({
                      kind: 'cherryPick',
                      id: commit.id,
                      parent: commit.parent,
                    })
                  "
                >
                  Cherry-pick…
                </button>
                <button
                  class="control"
                  :disabled="!!status?.operation"
                  @click="
                    runOperation({
                      kind: 'revert',
                      id: commit.id,
                      parent: commit.parent,
                    })
                  "
                >
                  Revertir…
                </button>
                <button
                  v-if="commit.id === status?.head"
                  class="control"
                  @click="switchView('recovery')"
                >
                  Enmendar HEAD…
                </button>
              </div>
              <div v-if="commit.parents.length" class="parents">
                <span>{{
                  commit.parents.length === 1
                    ? "Padre"
                    : "Comparar con el padre"
                }}</span>
                <div
                  v-for="parent in commit.parents"
                  :key="parent"
                  class="parent"
                >
                  <button
                    class="control"
                    :aria-pressed="commit.parent === parent"
                    :title="parent"
                    @click="readCommit(commit.id, parent)"
                  >
                    <code>{{ parent.slice(0, 7) }}</code>
                  </button>
                  <button
                    v-if="history?.rows.some(({ id }) => id === parent)"
                    class="control"
                    @click="revealCommit(parent)"
                  >
                    Ver en el grafo
                  </button>
                </div>
              </div>
            </div>
            <h3 v-if="!commit.shallow" class="commit-files-title">
              Archivos del commit
              <span class="count">{{ commit.files.length }}</span>
            </h3>
            <FileList
              label="Archivos del commit"
              list-id="commit-files"
              :files="commit.files"
              :selected="commitFileId"
              @select="
                commitFileId = $event;
                pathCopied = false;
                copyError = false;
              "
            />
            <p v-if="commit.shallow" class="panel-message">
              El clon es superficial y el padre de este commit no está
              disponible localmente.
            </p>
            <p v-else-if="!commit.files.length" class="panel-message">
              Sin cambios respecto de la base elegida.
            </p>
          </template>
        </div>
        <template v-if="selectedFile">
          <div class="selected-file">
            <div>
              <h3>
                <bdi>{{ selectedFile.path }}</bdi>
              </h3>
              <small v-if="selectedFile.originalPath"
                >Antes <bdi>{{ selectedFile.originalPath }}</bdi></small
              >
            </div>
            <button
              class="control icon-control"
              aria-label="Copiar ruta"
              data-tooltip="Copiar ruta"
              title="Copiar ruta"
              @click="copy(selectedFile.path)"
            >
              <AppIcon name="copy" />
            </button>
            <button
              v-if="
                desktop &&
                selectedFileContext &&
                !(view === 'changes' && localFile?.index === 'A') &&
                !(
                  view === 'changes' &&
                  (localFile?.untracked ||
                    localFile?.submodule ||
                    localFile?.conflict)
                )
              "
              class="control"
              :disabled="fileHistoryBusy"
              @click="showFileHistory()"
            >
              Historial del archivo
            </button>
            <button
              v-if="
                desktop &&
                selectedFileContext &&
                !(
                  view === 'changes' &&
                  (localFile?.untracked ||
                    localFile?.submodule ||
                    localFile?.conflict)
                )
              "
              class="control"
              :disabled="blameBusy"
              @click="showBlame"
            >
              Blame
            </button>
            <button
              v-if="selectedAction"
              class="control icon-control file-action"
              :aria-label="
                selectedAction === 'stage' ? 'Stage archivo' : 'Unstage archivo'
              "
              :data-tooltip="
                selectedAction === 'stage' ? 'Stage archivo' : 'Unstage archivo'
              "
              :title="
                selectedAction === 'stage' ? 'Stage archivo' : 'Unstage archivo'
              "
              :disabled="
                mutationBusy ||
                statusBusy ||
                (selectedAction === 'stage' &&
                  (!diff || diffBusy || !diff.revision))
              "
              @click="performSelectedAction"
            >
              <AppIcon
                :name="selectedAction === 'stage' ? 'stage' : 'unstage'"
              />
            </button>
            <button
              v-if="canDiscardSelected"
              class="control discard-action"
              :disabled="mutationBusy || statusBusy || createBusy"
              @click="reviewDiscard"
            >
              Descartar…
            </button>
          </div>
          <section v-if="fileHistoryOpen" class="file-analysis">
            <header>
              <h3>Historial del archivo</h3>
              <button class="control" @click="fileHistoryOpen = false">
                Cerrar
              </button>
            </header>
            <p v-if="fileHistoryBusy && !fileHistoryPage" role="status">
              Cargando historial…
            </p>
            <p v-if="fileHistoryError" class="panel-message" role="alert">
              {{ fileHistoryError }}
            </p>
            <HistoryList
              v-if="fileHistoryPage?.rows.length"
              :rows="fileHistoryPage.rows"
              :selected="commitSelection"
              @select="openAttributedCommit"
            />
            <p v-else-if="fileHistoryPage && !fileHistoryPage.rows.length">
              No hay commits disponibles para esta ruta.
            </p>
            <button
              v-if="fileHistoryPage?.cursor"
              class="control"
              :disabled="fileHistoryBusy"
              @click="showFileHistory(true)"
            >
              Cargar más commits
            </button>
          </section>
          <section v-if="blameOpen" class="file-analysis">
            <header>
              <h3>Autoría por línea</h3>
              <button class="control" @click="blameOpen = false">Cerrar</button>
            </header>
            <p v-if="blameBusy && !blamePage" role="status">Cargando blame…</p>
            <p v-if="blameError" class="panel-message" role="alert">
              {{ blameError }}
            </p>
            <BlameList
              v-if="blamePage?.lines.length"
              :lines="blamePage.lines"
              @select="openAttributedCommit"
            />
            <p v-if="blamePage?.truncated" class="panel-message">
              Se muestran las primeras líneas que caben en esta vista.
            </p>
          </section>
          <p v-if="mutationError" class="panel-message" role="alert">
            {{ mutationError }}
          </p>
          <div v-if="view === 'changes' && alternate" class="linked-diff">
            <button
              class="control"
              @click="selectLocal(alternate.side, alternate.file.id)"
            >
              {{
                alternate.side === "index"
                  ? "Ver cambios staged"
                  : "Ver cambios unstaged"
              }}
            </button>
          </div>
          <p v-if="diffBusy && !diff" class="panel-message" role="status">
            Cargando diferencias…
          </p>
          <p v-if="diffError" class="panel-message" role="alert">
            {{ diffError }}
          </p>
          <button v-if="diffError" class="control retry" @click="retryDiff">
            Reintentar
          </button>
          <ConflictEditor
            v-if="
              view === 'changes' &&
              localSelection?.side === 'conflict' &&
              localFile &&
              status
            "
            :active="view === 'changes'"
            :repo-id="repository.id"
            :version="status.version"
            :file-id="localFile.id"
            :operation="status.operation"
            @updated="receiveStatus"
          />
          <DiffViewer
            v-else-if="diff"
            :diff="diff"
            :base="comparison[0]"
            :target="comparison[1]"
            :loading="diffBusy"
            :hunk-actions="hunkActions"
            @expand="expandDiff"
            @hunk="applyReviewedHunk"
          />
        </template>
        <p v-if="pathCopied" class="panel-message" role="status">
          Copiado al portapapeles.
        </p>
        <p v-if="copyError" class="panel-message" role="alert">
          No se pudo copiar al portapapeles.
        </p>
      </section>
      <CollaborationView
        v-if="desktop && collaborationVisited"
        v-show="view === 'collaboration'"
        id="collaboration-view"
        ref="collaborationView"
        class="collaboration-content"
        :active="view === 'collaboration'"
        :repo-id="repository.id"
        :repo-name="repository.name"
        :report-progress="reportProgress"
        @refreshed="refresh"
        @compare="(base, target) => revisionComparison?.show(base, target)"
      />
      <RecoveryView
        v-if="desktop && recoveryVisited"
        v-show="view === 'recovery'"
        id="recovery-view"
        ref="recoveryView"
        class="recovery-content"
        :active="view === 'recovery'"
        :repo-id="repository.id"
        :status="status"
        :selected-commit="commit"
        @updated="receiveStatus"
        @refreshed="refreshRepository(true)"
        @opened="emit('worktreeOpened', $event)"
      />
    </div>
    <dialog
      ref="replaceDialog"
      aria-labelledby="replace-title"
      class="replace-dialog"
    >
      <h2 id="replace-title">¿Sustituir la versión staged?</h2>
      <p>
        La versión del index puede dejar de estar disponible después de esta
        acción. Revisa el contenido staged y el cambio unstaged antes de
        continuar.
      </p>
      <div class="replace-diffs">
        <section>
          <h3>Versión staged</h3>
          <pre>{{ replacement?.staged }}</pre>
        </section>
        <section>
          <h3>Cambio unstaged en disco</h3>
          <pre>{{ replacement?.working }}</pre>
        </section>
      </div>
      <div class="replace-actions">
        <button class="control" @click="replaceDialog?.close()">
          Cancelar
        </button>
        <button class="control" @click="confirmReplacement">
          {{
            replacement?.action === "stage"
              ? "Stage cambio unstaged"
              : "Unstage archivo"
          }}
        </button>
      </div>
    </dialog>
    <dialog
      ref="discardDialog"
      aria-labelledby="discard-title"
      class="discard-dialog"
    >
      <h2 id="discard-title">¿Descartar el cambio de disco?</h2>
      <p>
        GitKraft sustituirá el contenido actual de
        <code>{{ discardReview?.path }}</code> por la versión del índice. La
        versión staged se conserva. El contenido unstaged de este archivo se
        perderá.
      </p>
      <div v-if="discardReview?.kind === 'binary'" class="discard-preview">
        El diff revisado indica cambios en un archivo binario.
      </div>
      <div v-else-if="discardReview" class="discard-preview">
        <strong>Fragmento del diff revisado</strong>
        <pre>{{ discardReview.preview }}</pre>
        <small v-if="discardReview.previewShortened">
          El diff completo sigue disponible en la vista de cambios; cierra esta
          ventana para volver a revisarlo.
        </small>
      </div>
      <div class="discard-actions">
        <button class="control" autofocus @click="discardDialog?.close()">
          Cancelar
        </button>
        <button
          class="control discard-confirm"
          :disabled="mutationBusy"
          @click="confirmDiscard"
        >
          {{ mutationBusy ? "Descartando…" : "Descartar cambio unstaged" }}
        </button>
      </div>
    </dialog>
    <dialog
      ref="hunkDiscardDialog"
      aria-labelledby="hunk-discard-title"
      class="discard-dialog"
    >
      <h2 id="hunk-discard-title">¿Descartar este fragmento?</h2>
      <p>
        Se quitará del directorio de trabajo el fragmento revisado de
        <code>{{ hunkDiscardReview?.path }}</code>. Los cambios staged
        permanecen.
      </p>
      <pre class="discard-preview">{{ hunkDiscardReview?.patch }}</pre>
      <div class="discard-actions">
        <button class="control" autofocus @click="hunkDiscardDialog?.close()">
          Cancelar
        </button>
        <button
          class="control discard-confirm"
          :disabled="mutationBusy"
          @click="confirmHunkDiscard"
        >
          {{ mutationBusy ? "Descartando…" : "Descartar fragmento" }}
        </button>
      </div>
    </dialog>
    <RevisionComparison
      v-if="desktop"
      ref="revisionComparison"
      :repo-id="repository.id"
    />
  </main>
</template>

<style scoped>
.inspection {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-height: 0;
}
.repo-bar {
  position: relative;
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  padding: 12px 20px;
  background: var(--panel);
  border-bottom: 1px solid var(--line);
}
.repo-leading,
.repo-identity,
.repo-actions,
.repo-context {
  display: flex;
  align-items: center;
  gap: 8px;
}
.repo-leading {
  flex: 1;
  min-width: 0;
  gap: 14px;
}
.repo-heading {
  min-width: 0;
}
.repo-identity {
  gap: 10px;
  min-width: 0;
  max-width: min(55%, 280px);
}
.repository-icon {
  display: grid;
  place-items: center;
  flex: none;
  width: 38px;
  height: 38px;
  color: var(--accent);
  background: var(--selection);
  border: 1px solid var(--line);
  border-radius: 9px;
}
.repo-identity h1 {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 17px;
  font-weight: 660;
  letter-spacing: -0.02em;
}
.repo-context {
  color: var(--muted);
  gap: 5px;
  flex-wrap: wrap;
  font-size: 12px;
}
.repo-context svg {
  width: 13px;
  height: 13px;
}
.operation {
  color: var(--danger);
  background: var(--diff-removed);
  border-radius: 4px;
  padding-inline: 5px;
}
.repo-actions {
  flex: none;
  flex-wrap: wrap;
}
.repo-actions svg {
  width: 15px;
  height: 15px;
}
.workbench {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns:
    var(--nav-width, clamp(142px, 15%, 360px))
    minmax(245px, var(--changes-width, 39%))
    minmax(0, 1fr);
}
.navigation {
  min-width: 0;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--line);
}
.repo-nav-toggle {
  flex: none;
  align-self: flex-end;
  margin: 0 8px 10px;
}
.navigation-collapsed .repo-nav-toggle {
  align-self: center;
  margin-inline: 0;
}
.collaboration-content {
  grid-column: 2 / -1;
}
.recovery-content {
  grid-column: 2 / -1;
}
.repo-nav {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 5px;
  padding: 8px;
}
.repo-nav button {
  justify-content: flex-start;
  gap: 7px;
  padding: 7px;
  text-align: left;
}
.repo-nav button svg {
  width: 15px;
  flex: none;
}
.repo-nav button[aria-current] {
  background: var(--selection);
  color: var(--accent);
  font-weight: 620;
}
.repo-nav .nav-label {
  min-width: 0;
}
.repo-nav .count {
  margin-left: auto;
}
.navigation-collapsed .repo-nav button {
  position: relative;
  justify-content: center;
  gap: 0;
  padding-inline: 0;
}
.navigation-collapsed .repo-nav .count {
  position: absolute;
  top: 1px;
  right: 1px;
  min-width: 14px;
  height: 14px;
  margin: 0;
  padding: 0 3px;
  font-size: 9px;
  line-height: 14px;
}
.panel-resizer {
  position: absolute;
  z-index: 2;
  top: 0;
  bottom: 0;
  left: calc(var(--nav-width) + var(--changes-width) - 7px);
  width: 14px;
  padding: 0;
  cursor: col-resize;
  touch-action: none;
  user-select: none;
}
.panel-resizer::after {
  position: absolute;
  inset: 0 auto 0 6px;
  width: 1px;
  content: "";
  background: var(--line);
}
.panel-resizer:hover::after,
.panel-resizer:focus-visible::after,
.panel-resizer.is-resizing::after {
  width: 2px;
  background: var(--accent);
}
.panel-resizer:focus-visible {
  outline: 3px solid var(--accent);
  outline-offset: -3px;
}
.collection,
.inspector {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}
.collection {
  border-right: 1px solid var(--line);
}
.collection-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: auto;
}
.inspector {
  overflow: auto;
}
.panel-bar {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  min-height: 44px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--line);
}
.panel-bar h2 {
  font-size: 13px;
  font-weight: 670;
}
.panel-bar > span,
.panel-foot {
  color: var(--muted);
  font-size: 11px;
}
.history-search {
  padding: 8px 12px 10px;
  border-bottom: 1px solid var(--line);
}
.search-box {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 34px;
  padding: 0 6px 0 9px;
  border-radius: 8px;
  border: 1px solid var(--line);
  background: var(--canvas);
  color: var(--muted);
}
.search-box:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--selection);
  background: var(--panel);
  color: var(--accent);
}
.search-box svg {
  width: 16px;
  height: 16px;
  flex: none;
}
.search-box input {
  appearance: none;
  flex: 1;
  min-width: 0;
  padding: 0;
  border: 0;
  outline: none;
  background: none;
  color: var(--ink);
  font: inherit;
  font-size: 13px;
}
.search-box input::placeholder {
  color: var(--muted);
}
.search-box input::-webkit-search-cancel-button {
  appearance: none;
}
.search-box button {
  width: 24px;
  height: 24px;
}
.search-box button:hover {
  background: var(--selection);
  color: var(--accent);
}
kbd {
  font: inherit;
  font-size: 11px;
  border: 1px solid var(--line);
  border-radius: 4px;
  padding: 0 4px;
  color: var(--muted);
}
.history-search p {
  font-size: 12px;
  margin-top: 6px;
  color: var(--muted);
}
.no-results {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 32px 12px;
  text-align: center;
  overflow: auto;
}
.no-results svg {
  width: 26px;
  height: 26px;
  color: var(--muted);
  margin-bottom: 8px;
}
.no-results p {
  padding: 4px 0 12px;
}
.panel-foot {
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--line);
  padding: 8px 12px;
}
.file-group {
  flex: none;
  margin-bottom: 12px;
}
.group-action {
  margin-left: auto;
  font-size: 11px;
}
.group-note {
  margin: 0;
  padding: 6px 12px;
  color: var(--muted);
  font-size: 11px;
}
.file-group h3,
.commit-files-title {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 8px 12px;
  font-size: 12px;
  background: var(--canvas);
  border-bottom: 1px solid var(--line);
}
.count {
  color: var(--muted);
  min-width: 18px;
  padding-inline: 4px;
  text-align: center;
  border-radius: 5px;
  border: 1px solid var(--line);
  font-size: 11px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}
.empty-panel {
  display: grid;
  place-items: center;
  justify-content: center;
  gap: 10px;
  padding-block: 34px;
  text-align: center;
}
.empty-panel svg {
  width: 24px;
  height: 24px;
  color: var(--accent);
}
.open-error {
  background: var(--diff-removed);
}
.commit-panel {
  flex: none;
  width: 100%;
  margin: 0;
  padding: 16px;
  border-top: 1px solid var(--line);
  background: var(--canvas);
}
.commit-panel-collapsed {
  padding-block: 8px;
}
.commit-header {
  display: flex;
  align-items: center;
  gap: 8px;
}
.commit-header-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.commit-header h3 {
  margin: 0;
  font-size: 13px;
}
.commit-updated {
  color: var(--muted);
  font-size: 10px;
  opacity: 0.68;
  text-align: right;
  white-space: nowrap;
}
.commit-toggle:hover::after,
.commit-toggle:focus-visible::after {
  top: auto;
  bottom: calc(100% + 6px);
}
.commit-form textarea {
  width: 100%;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 6px;
  color: var(--ink);
  background: var(--panel);
  font: inherit;
  font-size: 13px;
}
.commit-form textarea:focus-visible {
  outline: 3px solid var(--accent);
  outline-offset: 1px;
}
.commit-form {
  display: grid;
  gap: 12px;
  margin-top: 12px;
}
.commit-form textarea {
  resize: vertical;
  min-height: 72px;
  max-height: 160px;
  line-height: 1.45;
}
.commit-panel .panel-message {
  padding: 2px 0 0;
  font-size: 11px;
  line-height: 1.35;
}
.commit-submit-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  color: var(--muted);
  font-size: 11px;
}
.commit-submit {
  margin: 0;
  height: 34px;
  padding-inline: 10px;
  gap: 4px;
  border-radius: 7px;
  font-size: 12px;
}
.commit-submit kbd {
  margin-left: 5px;
  border-color: light-dark(#e4dcff, #ffffff42);
  color: light-dark(#4c367e, #fff);
  background: light-dark(#f8f6ff, #ffffff14);
}
.file-action {
  color: var(--accent);
}
.discard-action,
.discard-confirm {
  color: var(--danger);
}
.replace-dialog {
  width: min(760px, 92vw);
  max-width: 760px;
}
.replace-dialog h2 {
  margin: 0;
  font-size: 18px;
}
.replace-dialog > p {
  margin: 8px 0 14px;
  font-size: 13px;
}
.replace-diffs {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 12px;
}
.replace-diffs h3 {
  margin: 0 0 5px;
  font-size: 12px;
}
.replace-diffs pre {
  max-height: 34vh;
  overflow: auto;
  margin: 0;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--canvas);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font:
    11px/1.45 ui-monospace,
    monospace;
}
.replace-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
}
.discard-dialog {
  width: min(680px, 92vw);
  max-width: 680px;
}
.discard-dialog h2 {
  margin: 0;
  font-size: 18px;
}
.discard-dialog > p {
  margin: 8px 0 14px;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.discard-preview {
  display: grid;
  gap: 6px;
  max-height: 36vh;
  overflow: auto;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--canvas);
  color: var(--muted);
  font-size: 12px;
}
.discard-preview pre {
  margin: 0;
  color: var(--ink);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font:
    11px/1.45 ui-monospace,
    monospace;
}
.discard-actions {
  display: flex;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 14px;
}
.selected-file {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  padding: 10px 12px;
  gap: 8px;
  min-width: 0;
}
.selected-file > div:first-child {
  flex: 1 1 auto;
  min-width: 0;
}
.selected-file h3 {
  font:
    600 12px/1.45 ui-monospace,
    monospace;
  overflow-wrap: anywhere;
  margin: 0;
}
.selected-file small,
time {
  color: var(--muted);
  overflow-wrap: anywhere;
}
.selected-file button {
  flex: none;
}
.linked-diff {
  padding: 0 12px 8px;
}
.commit-meta {
  display: grid;
  gap: 7px;
  padding: 12px;
  font-size: 12px;
}
.commit-meta pre {
  margin: 0;
  max-height: 9em;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  font-size: 14px;
  font-weight: 580;
}
.commit-id {
  display: flex;
  align-items: center;
  gap: 8px;
}
.commit-id code {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.commit-id button {
  flex: none;
}
.parents,
.parent {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}
.parents button[aria-pressed="true"] {
  color: var(--accent);
  background: var(--selection);
}
.back-button {
  display: none;
}
.retry {
  align-self: flex-start;
  margin: 0 12px 8px;
}
@media (max-width: 780px) {
  .repo-bar {
    gap: 8px;
    padding-inline: 12px;
  }
  .repo-leading {
    gap: 8px;
  }
  .workbench {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
  }
  .navigation {
    grid-column: 1;
    flex-direction: row;
    border-right: 0;
    border-bottom: 1px solid var(--line);
  }
  .repo-nav-toggle {
    display: none;
  }
  .repo-nav {
    flex: initial;
    flex-direction: row;
    flex-wrap: wrap;
    border: 0;
    padding: 6px 8px;
  }
  .navigation-collapsed .repo-nav button {
    justify-content: flex-start;
    gap: 7px;
    padding: 7px;
  }
  .navigation-collapsed .repo-nav .nav-label {
    display: inline !important;
  }
  .navigation-collapsed .repo-nav .count {
    position: static;
    min-width: 0;
    height: auto;
    margin-left: auto;
    padding: 0 5px;
    font-size: inherit;
    line-height: inherit;
  }
  .panel-resizer {
    display: none;
  }
  .collaboration-content {
    grid-column: 1;
  }
  .recovery-content {
    grid-column: 1;
  }
  .collection {
    border-right: 0;
  }
  .inspector {
    display: none;
  }
  .inspection[data-detail="true"] .collection {
    display: none;
  }
  .inspection[data-detail="true"] .inspector {
    display: flex;
  }
  .back-button {
    display: flex;
  }
  .replace-diffs {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
