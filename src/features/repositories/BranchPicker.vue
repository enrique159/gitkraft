<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  ref,
  shallowRef,
  useId,
  watch,
} from "vue";
import {
  getCollaboration,
  repositoryError,
  updateCollaboration,
  type BranchTip,
  type Collaboration,
} from "../../shared/ipc/repository";
import AppIcon from "../../shared/ui/AppIcon.vue";
import VirtualRows from "../../shared/ui/VirtualRows.vue";

const props = defineProps<{
  repoId: string;
  branch: string;
  changedFiles: number;
  disabled: boolean;
}>();
const emit = defineEmits<{ refreshed: [] }>();
const root = ref<HTMLElement>();
const trigger = ref<HTMLButtonElement>();
const search = ref<HTMLInputElement>();
const review = ref<HTMLDialogElement>();
const viewport = ref<InstanceType<typeof VirtualRows>>();
const expanded = ref(false);
const switching = ref(false);
const loading = ref(false);
const error = ref("");
const notice = ref("");
const filter = ref("");
const active = ref(0);
const state = shallowRef<Collaboration>();
const pending = shallowRef<{ name: string; version: string }>();
const listId = useId();
const prefix = "refs/heads/";
let request = 0;

const short = (name: string) => name.slice(prefix.length);
const date = new Intl.DateTimeFormat("es", { dateStyle: "medium" });
const metadata = (tip: BranchTip) =>
  [
    tip.author,
    tip.timestamp === null || tip.timestamp > 8_640_000_000_000
      ? ""
      : date.format(tip.timestamp * 1000),
    tip.subject,
  ]
    .filter(Boolean)
    .join(" · ");

const branches = computed(() => {
  const inventory = state.value;
  if (!inventory) return [];
  const locals = inventory.refs.filter(
    (ref) => ref.name.startsWith(prefix) && !ref.symbolic,
  );
  const tips = new Map(
    inventory.branchTips?.map((tip, index) => [tip.name, { tip, index }]),
  );
  return locals
    .map((ref) => {
      const found = tips.get(ref.name);
      return {
        ...ref,
        current: ref.name === inventory.branch,
        detail: found?.tip.id === ref.id ? metadata(found.tip) : "",
        order: found?.index ?? Number.MAX_SAFE_INTEGER,
      };
    })
    .sort(
      (a, b) =>
        Number(b.current) - Number(a.current) ||
        a.order - b.order ||
        a.name.localeCompare(b.name),
    );
});
const filtered = computed(() => {
  const query = filter.value.trim().toLocaleLowerCase();
  return branches.value.filter(({ name }) =>
    short(name).toLocaleLowerCase().includes(query),
  );
});
const activeOption = computed(() =>
  filtered.value[active.value] && viewport.value?.contains(active.value)
    ? `${listId}-${active.value}`
    : undefined,
);
const currentBranch = computed(() =>
  expanded.value && state.value?.branch?.startsWith(prefix)
    ? short(state.value.branch)
    : props.branch,
);

async function load(clearError = true) {
  const generation = ++request;
  if (clearError) error.value = "";
  loading.value = true;
  try {
    const result = await getCollaboration(props.repoId, true);
    if (generation === request) state.value = result;
  } catch (reason) {
    if (generation === request) {
      state.value = undefined;
      if (!error.value)
        error.value = repositoryError(
          reason,
          "No se pudieron cargar las ramas.",
        );
    }
  } finally {
    if (generation === request) loading.value = false;
  }
}

function dismiss(restoreFocus = false) {
  ++request;
  expanded.value = false;
  loading.value = false;
  if (restoreFocus) void nextTick(() => trigger.value?.focus());
}

function toggle() {
  if (expanded.value) {
    dismiss(true);
    return;
  }
  expanded.value = true;
  notice.value = "";
  filter.value = "";
  state.value = undefined;
  active.value = 0;
  void nextTick(() => search.value?.focus());
  void load();
}

function outside(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node) && !review.value?.open)
    dismiss();
}

watch(expanded, (open, _, cleanup) => {
  if (!open) return;
  document.addEventListener("pointerdown", outside);
  cleanup(() => document.removeEventListener("pointerdown", outside));
});
onBeforeUnmount(() => {
  ++request;
});

function focusLeft(event: FocusEvent) {
  if (
    event.relatedTarget &&
    !root.value?.contains(event.relatedTarget as Node) &&
    !review.value?.open
  ) {
    dismiss();
  }
}

function highlight(index: number) {
  active.value = Math.min(
    Math.max(0, index),
    Math.max(0, filtered.value.length - 1),
  );
  viewport.value?.reveal(active.value);
}

function changeFilter(event: Event) {
  filter.value = (event.target as HTMLInputElement).value;
  void nextTick(() => highlight(0));
}

function keydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    dismiss(true);
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
      return;
    event.preventDefault();
    highlight(active.value + (event.key === "ArrowDown" ? 1 : -1));
  } else if (event.key === "Enter" && filtered.value[active.value]) {
    event.preventDefault();
    choose(active.value);
  }
}

function choose(index: number) {
  const branch = filtered.value[index];
  const version = state.value?.version;
  if (!branch || !version || loading.value || switching.value || props.disabled)
    return;
  if (branch.current) {
    dismiss(true);
    return;
  }
  const selection = { name: branch.name, version };
  if (props.changedFiles > 0) {
    pending.value = selection;
    review.value?.showModal();
  } else {
    void apply(selection);
  }
}

function closeReview() {
  pending.value = undefined;
  void nextTick(() => {
    if (expanded.value && !switching.value) search.value?.focus();
  });
}

async function apply(selection: { name: string; version: string }) {
  if (switching.value || props.disabled) return;
  switching.value = true;
  error.value = "";
  try {
    state.value = await updateCollaboration(
      props.repoId,
      selection.version,
      { kind: "switchBranch", name: selection.name },
      () => {},
    );
    notice.value = `Rama actual: ${short(selection.name)}.`;
    dismiss(true);
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo cambiar de rama.");
    if (expanded.value) {
      await load(false);
      void nextTick(() => search.value?.focus());
    } else {
      notice.value = error.value;
    }
  } finally {
    switching.value = false;
    emit("refreshed");
  }
}

function confirm() {
  const selection = pending.value;
  review.value?.close();
  if (selection) void apply(selection);
}
</script>

<template>
  <div ref="root" class="branch-picker" @focusout="focusLeft">
    <button
      ref="trigger"
      type="button"
      class="control branch-trigger"
      :aria-label="
        currentBranch
          ? `Cambiar rama. Actual: ${currentBranch}`
          : 'Cambiar rama'
      "
      :aria-expanded="expanded"
      :aria-controls="expanded ? listId + '-panel' : undefined"
      :disabled="disabled"
      :aria-disabled="switching || undefined"
      @click="!switching && toggle()"
    >
      <AppIcon name="branch" />
      <bdi>{{ currentBranch || "Cambiar rama" }}</bdi>
      <AppIcon :name="expanded ? 'chevronUp' : 'chevronDown'" />
    </button>
    <span class="branch-notice" role="status">{{ notice }}</span>

    <div v-if="expanded" :id="listId + '-panel'" class="branch-dropdown">
      <label class="branch-search">
        <AppIcon name="search" />
        <input
          ref="search"
          role="combobox"
          type="text"
          aria-label="Buscar rama local"
          aria-autocomplete="list"
          :aria-expanded="true"
          :aria-controls="listId"
          :aria-activedescendant="activeOption"
          autocomplete="off"
          spellcheck="false"
          placeholder="Buscar rama local…"
          :value="filter"
          @input="changeFilter"
          @keydown="keydown"
        />
      </label>
      <div class="branch-section">
        <span>Ramas locales</span>
        <span v-if="!loading && state">{{ filtered.length }}</span>
      </div>
      <p v-if="switching || loading" class="branch-state" role="status">
        {{ switching ? "Cambiando de rama…" : "Cargando ramas…" }}
      </p>
      <p v-if="error" class="branch-state branch-error" role="alert">
        {{ error }}
      </p>
      <button
        v-if="error && !state && !loading"
        type="button"
        class="control branch-retry"
        @click="load()"
      >
        Reintentar
      </button>
      <p
        v-if="state && !filtered.length && !loading"
        class="branch-state"
        role="status"
      >
        {{
          branches.length
            ? "Sin ramas que coincidan con la búsqueda."
            : "Todavía no hay ramas locales con commits."
        }}
      </p>
      <VirtualRows
        :id="listId"
        ref="viewport"
        class="branch-list"
        :count="filtered.length"
        :row-height="48"
        :style="{ height: `${Math.min(7, filtered.length) * 48}px` }"
        role="listbox"
        aria-label="Ramas locales"
        :aria-busy="loading || switching"
      >
        <template #default="{ index }">
          <div
            v-if="filtered[index]"
            :id="`${listId}-${index}`"
            class="branch-option"
            role="option"
            :aria-selected="active === index"
            :aria-posinset="index + 1"
            :aria-setsize="filtered.length"
            :data-current="filtered[index].current"
            @mouseenter="active = index"
            @mousedown.prevent
            @click="choose(index)"
          >
            <span class="branch-mark" aria-hidden="true">
              <template v-if="filtered[index].current">✓</template>
              <AppIcon v-else name="branch" />
            </span>
            <span class="branch-copy">
              <span class="branch-title">
                <bdi :title="short(filtered[index].name)">{{
                  short(filtered[index].name)
                }}</bdi>
                <span v-if="filtered[index].current" class="branch-current"
                  >Actual</span
                >
              </span>
              <span class="branch-tip" :title="filtered[index].detail">
                {{ filtered[index].detail || filtered[index].id.slice(0, 7) }}
              </span>
            </span>
          </div>
        </template>
      </VirtualRows>
    </div>
    <dialog
      ref="review"
      class="branch-review"
      aria-labelledby="branch-review-title"
      @close="closeReview"
    >
      <h2 id="branch-review-title">Cambiar de rama</h2>
      <p>
        De <strong>{{ currentBranch || "HEAD separado" }}</strong> a
        <strong>{{ pending && short(pending.name) }}</strong>.
      </p>
      <p>
        Hay cambios locales. Git mantendrá la rama actual si el cambio
        sobrescribiría archivos.
      </p>
      <div class="collaboration-actions">
        <button
          type="button"
          class="control"
          autofocus
          @click="review?.close()"
        >
          Cancelar
        </button>
        <button type="button" class="control" @click="confirm">
          Cambiar de rama
        </button>
      </div>
    </dialog>
  </div>
</template>

<style scoped>
.branch-picker {
  position: relative;
  min-width: 0;
  flex: 0 1 14rem;
}
.branch-trigger {
  gap: 8px;
  width: 100%;
  justify-content: flex-start;
  min-height: 34px;
  font-size: 13px;
}
.branch-trigger bdi,
.branch-title bdi,
.branch-tip {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.branch-trigger svg,
.branch-mark svg {
  width: 14px;
  height: 14px;
  flex: none;
}
.branch-trigger svg:first-child,
.branch-mark {
  color: var(--accent);
}
.branch-trigger svg:last-child {
  margin-inline-start: auto;
}
.branch-notice {
  position: absolute;
  width: 1px;
  height: 1px;
  clip-path: inset(50%);
  overflow: hidden;
}
.branch-dropdown {
  position: absolute;
  left: 0;
  top: calc(100% + 6px);
  z-index: 10;
  width: min(440px, calc(100vw - 24px));
  box-sizing: border-box;
  padding: 6px;
  background: var(--panel);
  border: 1px solid var(--line);
  border-radius: 10px;
  box-shadow: 0 14px 38px #10102140;
}
.branch-search {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 9px;
  color: var(--muted);
  background: var(--canvas);
  border: 1px solid var(--line);
  border-radius: 6px;
}
.branch-search:focus-within {
  border-color: var(--accent);
}
.branch-search svg {
  flex: none;
  width: 15px;
  height: 15px;
}
.branch-search input {
  width: 100%;
  min-width: 0;
  padding: 8px 0;
  border: 0;
  outline: 0;
  color: var(--ink);
  background: transparent;
  font: inherit;
  font-size: 13px;
}
.branch-section {
  display: flex;
  justify-content: space-between;
  color: var(--muted);
  margin: 10px 8px 4px;
  font-size: 11px;
  font-weight: 650;
}
.branch-list {
  max-height: min(336px, max(180px, calc(100vh - 220px)));
}
.branch-option {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 48px;
  padding: 0 8px;
  border-radius: 6px;
  cursor: pointer;
}
.branch-option[aria-selected="true"] {
  background: var(--selection);
}
.branch-mark {
  width: 16px;
  flex: none;
  text-align: center;
}
.branch-copy {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.branch-title {
  display: flex;
  align-items: center;
  min-width: 0;
  gap: 7px;
  font-size: 13px;
  font-weight: 640;
}
.branch-current {
  flex: none;
  color: var(--accent);
  font-size: 11px;
}
.branch-tip,
.branch-state {
  color: var(--muted);
  font-size: 12px;
}
.branch-state,
.branch-retry {
  margin: 8px;
}
.branch-error {
  color: var(--danger);
}
.branch-review {
  overflow-wrap: anywhere;
}

.colaboration-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}
@media (max-width: 760px) {
  .branch-picker {
    position: static;
    flex-basis: 9rem;
  }
  .branch-dropdown {
    left: 12px;
    top: calc(100% + 4px);
  }
}
</style>
