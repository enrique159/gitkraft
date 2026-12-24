<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import {
  executeOperation,
  getCollaboration,
  getStatus,
  getStash,
  listStashes,
  repositoryError,
  reviewOperation,
  type Collaboration,
  type Commit,
  type OperationAction,
  type OperationPreview,
  type OperationSection,
  type Status,
  type StashList,
} from "../../shared/ipc/repository";

const props = defineProps<{
  active: boolean;
  repoId: string;
  status?: Status;
  selectedCommit?: Commit;
}>();
const emit = defineEmits<{ updated: [status: Status]; refreshed: [] }>();

const busy = ref(false);
const loading = ref(false);
const error = ref("");
const notice = ref("");
const stashes = shallowRef<StashList>();
const collaboration = shallowRef<Collaboration>();
const stashDetail = shallowRef<OperationSection[]>();
const selectedStash = ref<number | null>(null);
const selectedSource = ref("");
const stashMessage = ref("");
const includeUntracked = ref(false);
const restoreIndex = ref(true);
const amendMessageEnabled = ref(false);
const amendMessage = ref("");
const amendIndex = ref(false);
const preview = shallowRef<OperationPreview>();
const dialog = ref<HTMLDialogElement>();
const pendingAction = shallowRef<OperationAction>();
let generation = 0;

const sources = computed(
  () =>
    collaboration.value?.refs.filter(
      (item) =>
        !item.symbolic &&
        (item.name.startsWith("refs/heads/") ||
          item.name.startsWith("refs/remotes/")),
    ) ?? [],
);
const selectedSourceRef = computed(() =>
  sources.value.find((item) => item.name === selectedSource.value),
);
const canAmend = computed(
  () =>
    !!props.status?.head &&
    (amendIndex.value ||
      (amendMessageEnabled.value && !!amendMessage.value.trim())),
);
const supportedOperation = computed(() =>
  ["merge", "rebase", "cherry-pick", "revert"].includes(
    props.status?.operation ?? "",
  ),
);

async function load() {
  if (!props.active) return;
  const request = ++generation;
  loading.value = true;
  error.value = "";
  try {
    const [nextStashes, nextCollaboration] = await Promise.all([
      listStashes(props.repoId),
      getCollaboration(props.repoId),
    ]);
    if (request !== generation) return;
    stashes.value = nextStashes;
    collaboration.value = nextCollaboration;
    if (!sources.value.some((item) => item.name === selectedSource.value)) {
      selectedSource.value =
        sources.value.find((item) => item.name !== props.status?.branch)
          ?.name ??
        sources.value[0]?.name ??
        "";
    }
  } catch (reason) {
    if (request === generation) error.value = repositoryError(reason);
  } finally {
    if (request === generation) loading.value = false;
  }
}

watch(
  () => [props.active, props.repoId] as const,
  ([active]) => {
    if (active) void load();
    else ++generation;
  },
  { immediate: true },
);
onBeforeUnmount(() => ++generation);

async function inspectStash(position: number) {
  const list = stashes.value;
  if (!list || busy.value) return;
  selectedStash.value = position;
  stashDetail.value = undefined;
  error.value = "";
  try {
    stashDetail.value = await getStash(props.repoId, list.version, position);
  } catch (reason) {
    error.value = repositoryError(reason);
  }
}

async function run(action: OperationAction) {
  if (!props.status || busy.value || !props.active) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    const reviewed = await reviewOperation(
      props.repoId,
      props.status.version,
      action,
    );
    pendingAction.value = action;
    preview.value = reviewed;
    dialog.value?.showModal();
  } catch (reason) {
    error.value = repositoryError(reason);
  } finally {
    busy.value = false;
  }
}

async function confirm() {
  const current = preview.value;
  if (!current || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "Aplicando operación…";
  try {
    const updated = await executeOperation(props.repoId, current.token);
    emit("updated", updated);
    dialog.value?.close();
    preview.value = undefined;
    pendingAction.value = undefined;
    notice.value = "Operación completada.";
    await load();
  } catch (reason) {
    error.value = repositoryError(reason, "No se pudo completar la operación.");
    try {
      emit("updated", await getStatus(props.repoId));
    } catch {
      // Keep the operation error visible if a status refresh also fails.
    }
    dialog.value?.close();
    preview.value = undefined;
    pendingAction.value = undefined;
    await load();
  } finally {
    busy.value = false;
    notice.value = "";
    emit("refreshed");
  }
}

function stashLabel(section: OperationSection) {
  return section.title;
}

defineExpose({ run, load });
</script>

<template>
  <section class="recovery-view" aria-labelledby="recovery-title">
    <header class="recovery-heading">
      <div>
        <h2 id="recovery-title">Stash e integración</h2>
        <p>
          Guarda trabajo temporal, revisa operaciones y recupera el estado de
          Git.
        </p>
      </div>
      <button class="control" :disabled="loading || busy" @click="load">
        {{ loading ? "Actualizando…" : "Actualizar" }}
      </button>
    </header>
    <p v-if="error" class="panel-message" role="alert">{{ error }}</p>
    <p v-if="notice" class="panel-message" role="status">{{ notice }}</p>

    <section v-if="status?.operation" class="recovery-card operation-card">
      <h3>Operación {{ status.operation }} en curso</h3>
      <p v-if="status.files.some((file) => file.conflict)">
        Hay {{ status.files.filter((file) => file.conflict).length }} archivos
        con conflictos. Resuélvelos antes de continuar.
      </p>
      <p v-else>
        Revisa el efecto y el estado actual antes de continuar o abortar.
      </p>
      <div class="recovery-actions">
        <button
          class="control"
          :disabled="
            busy ||
            !supportedOperation ||
            status.files.some((file) => file.conflict)
          "
          @click="run({ kind: 'continue' })"
        >
          Continuar
        </button>
        <button
          class="control danger-control"
          :disabled="busy || !supportedOperation"
          @click="run({ kind: 'abort' })"
        >
          Revisar y abortar…
        </button>
      </div>
      <p v-if="!supportedOperation" class="recovery-note">
        Esta operación no tiene continuación directa en GitKraft. Puedes
        resolverla con Git y después actualizar el estado.
      </p>
    </section>

    <div class="recovery-grid">
      <section class="recovery-card">
        <h3>Guardar un stash</h3>
        <p>
          Se guardarán los cambios staged y unstaged que indique la vista
          previa.
        </p>
        <label class="recovery-label">
          Mensaje <span class="optional-label">(opcional)</span>
          <input v-model="stashMessage" maxlength="65536" />
        </label>
        <label class="recovery-check">
          <input v-model="includeUntracked" type="checkbox" />
          Incluir archivos sin seguimiento
        </label>
        <button
          class="primary"
          :disabled="busy || !status?.files.length || !!status?.operation"
          @click="
            run({ kind: 'saveStash', message: stashMessage, includeUntracked })
          "
        >
          Guardar y revisar stash
        </button>
      </section>

      <section class="recovery-card">
        <h3>Stashes guardados</h3>
        <p v-if="!stashes?.entries.length" class="recovery-note">
          No hay stashes locales.
        </p>
        <ul v-else class="stash-list">
          <li v-for="(entry, index) in stashes.entries" :key="entry.id">
            <div>
              <strong>{{ entry.subject }}</strong>
              <code>{{ entry.id.slice(0, 12) }}</code>
            </div>
            <div class="recovery-actions">
              <button
                class="control"
                :disabled="busy"
                @click="inspectStash(index)"
              >
                Inspeccionar
              </button>
              <button
                class="control"
                :disabled="busy || !!status?.operation"
                @click="
                  run({
                    kind: 'applyStash',
                    version: stashes!.version,
                    position: index,
                    restoreIndex,
                  })
                "
              >
                Aplicar…
              </button>
              <button
                class="control danger-control"
                :disabled="busy"
                @click="
                  run({
                    kind: 'dropStash',
                    version: stashes!.version,
                    position: index,
                  })
                "
              >
                Eliminar…
              </button>
            </div>
          </li>
        </ul>
        <label class="recovery-check">
          <input v-model="restoreIndex" type="checkbox" />
          Restaurar staged y unstaged por separado al aplicar
        </label>
        <p v-if="stashes?.truncated" class="recovery-note">
          Se muestran los 100 stashes más recientes.
        </p>
      </section>

      <section class="recovery-card">
        <h3>Integrar rama</h3>
        <p>
          Guarda primero los cambios locales staged y unstaged en un commit o
          stash. Los archivos sin seguimiento que colisionen con el destino
          bloquean la operación.
        </p>
        <label class="recovery-label">
          Rama de origen
          <select v-model="selectedSource">
            <option v-for="item in sources" :key="item.name" :value="item.name">
              {{ item.name.replace(/^refs\/(heads|remotes)\//, "") }} ·
              {{ (item.target ?? item.id).slice(0, 10) }}
            </option>
          </select>
        </label>
        <div class="recovery-actions">
          <button
            class="primary"
            :disabled="
              busy || !selectedSourceRef || !status?.head || !!status?.operation
            "
            @click="
              run({
                kind: 'merge',
                source: selectedSourceRef!.name,
                id: selectedSourceRef!.target ?? selectedSourceRef!.id,
              })
            "
          >
            Revisar merge…
          </button>
          <button
            class="control"
            :disabled="
              busy || !selectedSourceRef || !status?.head || !!status?.operation
            "
            @click="
              run({
                kind: 'rebase',
                source: selectedSourceRef!.name,
                id: selectedSourceRef!.target ?? selectedSourceRef!.id,
              })
            "
          >
            Revisar rebase…
          </button>
        </div>
      </section>

      <section class="recovery-card">
        <h3>Enmendar HEAD</h3>
        <label class="recovery-check">
          <input v-model="amendMessageEnabled" type="checkbox" /> Cambiar el
          mensaje
        </label>
        <textarea
          v-model="amendMessage"
          :disabled="!amendMessageEnabled"
          rows="3"
          maxlength="65536"
          aria-label="Nuevo mensaje de amend"
          placeholder="Nuevo mensaje"
        />
        <label class="recovery-check">
          <input v-model="amendIndex" type="checkbox" /> Incluir los cambios
          staged en HEAD
        </label>
        <button
          class="primary"
          :disabled="busy || !canAmend || !!status?.operation"
          @click="
            run({
              kind: 'amend',
              message: amendMessageEnabled ? amendMessage : null,
              includeIndex: amendIndex,
            })
          "
        >
          Revisar amend…
        </button>
        <p v-if="collaboration?.branch" class="recovery-note">
          El amend modifica el último commit de {{ collaboration.branch }}.
        </p>
      </section>

      <section v-if="selectedCommit" class="recovery-card">
        <h3>Aplicar commit seleccionado</h3>
        <p>
          <code>{{ selectedCommit.id.slice(0, 12) }}</code> ·
          {{ selectedCommit.message.split("\n")[0] }}
        </p>
        <div class="recovery-actions">
          <button
            class="control"
            :disabled="busy || !!status?.operation"
            @click="
              run({
                kind: 'cherryPick',
                id: selectedCommit.id,
                parent: selectedCommit.parent,
              })
            "
          >
            Revisar cherry-pick…
          </button>
          <button
            class="control"
            :disabled="busy || !!status?.operation"
            @click="
              run({
                kind: 'revert',
                id: selectedCommit.id,
                parent: selectedCommit.parent,
              })
            "
          >
            Revisar revert…
          </button>
        </div>
      </section>
    </div>

    <section v-if="stashDetail" class="recovery-card stash-detail">
      <header>
        <h3>Contenido del stash {{ (selectedStash ?? 0) + 1 }}</h3>
        <button class="control" @click="stashDetail = undefined">
          Cerrar detalle
        </button>
      </header>
      <section v-for="section in stashDetail" :key="section.title">
        <h4>{{ stashLabel(section) }}</h4>
        <pre>{{ section.content || "Sin cambios en esta parte." }}</pre>
        <p v-if="section.truncated" class="recovery-note">
          Vista previa acotada.
        </p>
      </section>
    </section>

    <dialog
      ref="dialog"
      class="operation-dialog"
      aria-labelledby="operation-title"
    >
      <h2 id="operation-title">Revisar operación</h2>
      <p v-if="pendingAction" class="operation-kind">
        {{ pendingAction.kind
        }}<span v-if="preview?.target"> · {{ preview.target }}</span>
      </p>
      <p v-if="preview?.branch">
        Rama: <code>{{ preview.branch }}</code>
      </p>
      <p v-if="preview?.head">
        HEAD revisado: <code>{{ preview.head.slice(0, 12) }}</code>
      </p>
      <p v-if="preview?.published" class="operation-warning">
        Esta rama ya aparece en un remoto. Rebase o amend reescribirá commits
        publicados.
      </p>
      <template v-if="preview?.incoming.length || preview?.outgoing.length">
        <div class="operation-commits">
          <section v-if="preview.incoming.length">
            <h3>Commits entrantes</h3>
            <ul>
              <li v-for="item in preview.incoming" :key="item.id">
                <code>{{ item.id.slice(0, 8) }}</code> {{ item.subject }}
              </li>
            </ul>
          </section>
          <section v-if="preview.outgoing.length">
            <h3>Commits de la rama actual</h3>
            <ul>
              <li v-for="item in preview.outgoing" :key="item.id">
                <code>{{ item.id.slice(0, 8) }}</code> {{ item.subject }}
              </li>
            </ul>
          </section>
        </div>
        <p v-if="preview.more">
          La lista de commits está limitada a 20 por lado.
        </p>
      </template>
      <section v-if="preview?.paths.length">
        <h3>Rutas afectadas</h3>
        <ul class="operation-paths">
          <li v-for="path in preview.paths" :key="path">
            <code>{{ path }}</code>
          </li>
        </ul>
      </section>
      <section v-if="preview?.excluded.length">
        <h3>Archivos sin seguimiento fuera del stash</h3>
        <ul class="operation-paths">
          <li v-for="path in preview.excluded" :key="path">
            <code>{{ path }}</code>
          </li>
        </ul>
      </section>
      <section
        v-for="part in preview?.sections ?? []"
        :key="part.title"
        class="operation-section"
      >
        <h3>{{ part.title }}</h3>
        <pre>{{ part.content || "Sin cambios." }}</pre>
        <small v-if="part.truncated"
          >Vista previa limitada; el efecto completo se vuelve a validar al
          confirmar.</small
        >
      </section>
      <p v-if="error" class="panel-message" role="alert">{{ error }}</p>
      <div class="recovery-actions operation-actions">
        <button
          class="control"
          :disabled="busy"
          autofocus
          @click="dialog?.close()"
        >
          Cancelar
        </button>
        <button class="primary" :disabled="busy" @click="confirm">
          {{ busy ? "Aplicando…" : "Confirmar operación" }}
        </button>
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.recovery-view {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 24px clamp(16px, 4vw, 48px);
  color: var(--ink);
}
.recovery-heading,
.recovery-card > header,
.recovery-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.recovery-heading {
  margin-bottom: 16px;
}
.recovery-heading h2,
.recovery-card h3 {
  margin: 0 0 8px;
}
.recovery-heading p,
.recovery-card > p {
  color: var(--muted);
  margin: 4px 0 12px;
}
.recovery-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
  gap: 12px;
  align-items: start;
}
.recovery-card {
  min-width: 0;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--panel);
}
.recovery-label {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin: 10px 0;
  font-size: 13px;
}
.recovery-label :is(input, select),
.recovery-card textarea {
  width: 100%;
  min-width: 0;
  border: 1px solid var(--line);
  border-radius: 6px;
  padding: 7px 9px;
  color: var(--ink);
  background: var(--canvas);
  font: inherit;
}
.recovery-card textarea {
  margin: 8px 0;
  resize: vertical;
}
.recovery-check {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 10px 0;
  color: var(--muted);
  font-size: 13px;
}
.recovery-check input {
  margin-block-start: 2px;
}
.optional-label,
.recovery-note {
  color: var(--muted);
  font-size: 12px;
}
.recovery-actions {
  justify-content: flex-start;
  flex-wrap: wrap;
}
.danger-control {
  color: var(--danger);
}
.stash-list,
.operation-paths,
.operation-commits ul {
  list-style: none;
  padding: 0;
  margin: 8px 0;
}
.stash-list > li {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 0;
  border-block-start: 1px solid var(--line);
}
.stash-list > li > div:first-child {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.stash-list code,
.operation-dialog code {
  overflow-wrap: anywhere;
}
.stash-detail {
  margin-top: 12px;
}
.stash-detail pre,
.operation-section pre {
  max-height: 260px;
  overflow: auto;
  padding: 10px;
  background: var(--canvas);
  border: 1px solid var(--line);
  border-radius: 6px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font:
    12px/1.5 ui-monospace,
    monospace;
}
.operation-dialog {
  width: min(760px, calc(100vw - 32px));
  max-height: min(85vh, 900px);
  overflow: auto;
  color: var(--ink);
  background: var(--panel);
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 20px;
}
.operation-dialog::backdrop {
  background: #0008;
}
.operation-dialog h2 {
  margin-top: 0;
}
.operation-dialog h3 {
  font-size: 14px;
  margin: 12px 0 6px;
}
.operation-dialog p {
  overflow-wrap: anywhere;
}
.operation-kind {
  text-transform: capitalize;
}
.operation-warning {
  padding: 9px;
  border-left: 3px solid var(--danger);
  background: var(--subtle);
}
.operation-commits {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 12px;
}
.operation-commits li {
  padding: 4px 0;
  overflow-wrap: anywhere;
}
.operation-actions {
  justify-content: flex-end;
  margin-top: 16px;
}
@media (max-width: 600px) {
  .recovery-heading {
    align-items: flex-start;
    flex-direction: column;
  }
}
</style>
