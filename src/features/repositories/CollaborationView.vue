<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  ref,
  shallowRef,
  watch,
} from "vue";
import AppIcon from "../../shared/ui/AppIcon.vue";
import {
  getCollaboration,
  previewExchange,
  repositoryError,
  updateCollaboration,
  type Collaboration,
  type CollaborationAction,
  type ExchangePreview,
} from "../../shared/ipc/repository";

const props = defineProps<{
  active: boolean;
  repoId: string;
  repoName: string;
  reportProgress: (id: string, message: string) => void;
}>();
const emit = defineEmits<{
  refreshed: [];
  compare: [base: string, target: string];
}>();
const tabList = ref<HTMLElement>();
const review = ref<HTMLDialogElement>();
let reviewTrigger: HTMLElement | null = null;
const current = shallowRef<Collaboration>();
const tabs = [
  { id: "branches", label: "Ramas", icon: "branch" },
  { id: "tags", label: "Etiquetas", icon: "tag" },
  { id: "remotes", label: "Remotos", icon: "refresh" },
] as const;
const area = ref<(typeof tabs)[number]["id"]>("branches");
const loading = ref(false);
const working = ref(false);
const busy = computed(() => loading.value || working.value);
const error = ref("");
const notice = ref("");
const branchName = ref("");
const newBranch = ref("");
const start = ref("");
const upstream = ref("");
const tagName = ref("");
const newTag = ref("");
const tagMessage = ref("");
const remoteName = ref("");
const newRemote = ref("");
const url = ref("");
const pushBranch = ref("");
const pushDestination = ref("");
const exchange = shallowRef<ExchangePreview>();
const pending = shallowRef<{
  action?: CollaborationAction;
  description: string;
  version: string;
}>();
let loadSequence = 0;
let viewSequence = 0;

const headPrefix = "refs/heads/";
const tagPrefix = "refs/tags/";
const remotePrefix = "refs/remotes/";
const branches = computed(
  () => current.value?.refs.filter((r) => r.name.startsWith(headPrefix)) ?? [],
);
const remoteBranches = computed(
  () =>
    current.value?.refs.filter(
      (r) => r.name.startsWith(remotePrefix) && !r.symbolic,
    ) ?? [],
);
const tags = computed(
  () =>
    current.value?.refs.filter(
      (r) => r.name.startsWith(tagPrefix) && !r.symbolic,
    ) ?? [],
);
const remotes = computed(() => current.value?.remotes ?? []);
const selectedBranch = computed(() =>
  branches.value.find((r) => r.name === branchName.value),
);
const selectedRemote = computed(() =>
  remotes.value.find((r) => r.name === remoteName.value),
);
const activeBranch = computed(() =>
  branches.value.find((r) => r.name === current.value?.branch),
);
const activeUpstream = computed(() =>
  remoteBranches.value.find((r) => r.name === activeBranch.value?.upstream),
);
const short = (name: string) =>
  name.replace(/^refs\/(heads|tags|remotes)\//, "");
const timestamp = (value: number) =>
  new Date(value * 1000).toLocaleString("es");

function selectBranch() {
  upstream.value = selectedBranch.value?.upstream ?? "";
}
function selectRemote() {
  url.value = selectedRemote.value?.fetchUrl ?? "";
}
function selectPushBranch() {
  pushDestination.value = short(pushBranch.value);
}

function useInventory(value: Collaboration) {
  current.value = value;
  branchName.value =
    selectedBranch.value?.name ??
    (value.branch ? activeBranch.value : branches.value[0])?.name ??
    "";
  tagName.value =
    tags.value.find((r) => r.name === tagName.value)?.name ??
    tags.value[0]?.name ??
    "";
  remoteName.value = selectedRemote.value?.name ?? remotes.value[0]?.name ?? "";
  pushBranch.value =
    branches.value.find((r) => r.name === pushBranch.value)?.name ??
    branchName.value;
  start.value = value.head ?? branches.value[0]?.target ?? "";
  selectBranch();
  selectRemote();
  selectPushBranch();
}

function navigateTabs(event: KeyboardEvent, index: number) {
  if (event.altKey || event.ctrlKey || event.metaKey) return;
  let next: number;
  switch (event.key) {
    case "ArrowRight":
      next = (index + 1) % tabs.length;
      break;
    case "ArrowLeft":
      next = (index + tabs.length - 1) % tabs.length;
      break;
    case "Home":
      next = 0;
      break;
    case "End":
      next = tabs.length - 1;
      break;
    default:
      return;
  }
  event.preventDefault();
  area.value = tabs[next]!.id;
  focusTab();
}

function focusTab() {
  tabList.value?.querySelector<HTMLElement>(`#tab-${area.value}`)?.focus();
}

async function load(replace = false) {
  if (!props.active || working.value || (loading.value && !replace)) return;
  const request = ++loadSequence;
  error.value = "";
  notice.value = "";
  loading.value = true;
  try {
    const inventory = await getCollaboration(props.repoId);
    if (request === loadSequence) useInventory(inventory);
  } catch (reason) {
    if (request !== loadSequence) return;
    current.value = undefined;
    error.value = repositoryError(reason);
  } finally {
    if (request === loadSequence) loading.value = false;
  }
}

function retry() {
  focusTab();
  void load();
}

watch(
  () => props.active,
  (active) => {
    ++viewSequence;
    if (active) void load();
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  ++viewSequence;
  ++loadSequence;
});

function plan(action: CollaborationAction, description: string) {
  if (!current.value || busy.value) return;
  const focused = document.activeElement;
  reviewTrigger = focused instanceof HTMLElement ? focused : null;
  exchange.value = undefined;
  pending.value = { action, description, version: current.value.version };
  review.value?.showModal();
}

function restoreReviewFocus() {
  const trigger = reviewTrigger;
  reviewTrigger = null;
  void nextTick(() => {
    if (!props.active) return;
    if (trigger?.isConnected && !trigger.matches(":disabled")) trigger.focus();
    else focusTab();
  });
}

async function apply(
  action: CollaborationAction,
  version = current.value?.version,
) {
  if (!version || busy.value) return;
  working.value = true;
  error.value = "";
  notice.value = "";
  try {
    const updated = await updateCollaboration(
      props.repoId,
      version,
      action,
      (stage) => {
        const message =
          stage === "transferring"
            ? `Transfiriendo datos de ${props.repoName}…`
            : `Actualizando ${props.repoName}…`;
        notice.value = message;
        props.reportProgress(props.repoId, message);
      },
    );
    if (action.kind === "renameBranch") branchName.value = action.destination;
    if (action.kind === "createBranch") branchName.value = action.name;
    if (action.kind === "createTag") tagName.value = action.name;
    if (action.kind === "addRemote") remoteName.value = action.name;
    useInventory(updated);
    notice.value = "Operación completada.";
  } catch (reason) {
    notice.value = "";
    error.value = repositoryError(reason, "No se pudo completar la operación.");
    try {
      useInventory(await getCollaboration(props.repoId));
    } catch {
      current.value = undefined;
    }
  } finally {
    props.reportProgress(props.repoId, "");
    working.value = false;
    emit("refreshed");
  }
}

function confirm() {
  const item = pending.value;
  if (!item?.action) return;
  review.value?.close();
  void apply(item.action, item.version);
}

function compareUpstream() {
  if (!current.value?.head || !activeUpstream.value?.target) return;
  emit("compare", activeUpstream.value.target, current.value.head);
}

async function inspectExchange(
  name: string,
  source: string,
  destination: string,
  description: string,
  action?: CollaborationAction,
) {
  if (!current.value || busy.value) return;
  const version = current.value.version;
  const view = viewSequence;
  const focused = document.activeElement;
  working.value = true;
  error.value = "";
  notice.value = "";
  try {
    const preview = await previewExchange(
      props.repoId,
      version,
      name,
      source,
      destination,
      action?.kind === "push",
    );
    if (view !== viewSequence) return;
    reviewTrigger = focused instanceof HTMLElement ? focused : null;
    exchange.value = preview;
    pending.value = { action, description, version };
    review.value?.showModal();
  } catch (reason) {
    if (view === viewSequence) error.value = repositoryError(reason);
  } finally {
    working.value = false;
    if (view !== viewSequence && review.value) void load();
  }
}

async function publish(source: string, destination: string) {
  const remote = selectedRemote.value;
  if (!remote?.pushUrl || !source || !destination) return;
  const ref = current.value?.refs.find((item) => item.name === source);
  if (!ref) return;
  const action = {
    kind: "push",
    name: remote.name,
    source,
    destination,
  } as const;
  const description = `Publicar ${short(source)} (${(ref.target ?? ref.id).slice(0, 12)}) en ${remote.name} · ${remote.pushUrl} → ${short(destination)}.`;
  if (source.startsWith(headPrefix)) {
    await inspectExchange(
      remote.name,
      source,
      destination,
      description,
      action,
    );
  } else {
    plan(action, description);
  }
}

function inspectDivergence() {
  const tracking = activeUpstream.value?.name;
  const branch = current.value?.branch;
  if (!tracking || !branch) return;
  const remainder = tracking.slice(remotePrefix.length);
  const name = remotes.value.find((item) =>
    remainder.startsWith(item.name + "/"),
  )?.name;
  if (!name) return;
  const destination = headPrefix + remainder.slice(name.length + 1);
  void inspectExchange(
    name,
    branch,
    destination,
    `Comparar los commits de ${short(branch)} y ${short(tracking)}.`,
  );
}

function saveRemote(editing: boolean) {
  const name = editing ? remoteName.value : newRemote.value.trim();
  if (!name || !url.value.trim()) return;
  const destination = url.value.trim();
  plan(
    { kind: editing ? "editRemote" : "addRemote", name, url: destination },
    `${editing ? "Actualizar" : "Añadir"} ${name} con la URL indicada.`,
  );
}

defineExpose({ load });
</script>

<template>
  <section
    class="collaboration-view"
    :class="{ empty: !current }"
    aria-labelledby="collaboration-title"
  >
    <div class="collaboration-header">
      <h2 id="collaboration-title">Colaboración</h2>
      <div ref="tabList" role="tablist" aria-label="Opciones de colaboración">
        <button
          v-for="(tab, index) in tabs"
          :key="tab.id"
          :id="`tab-${tab.id}`"
          role="tab"
          :aria-selected="area === tab.id"
          aria-controls="collaboration-panel"
          :tabindex="area === tab.id ? 0 : -1"
          @click="area = tab.id"
          @keydown="navigateTabs($event, index)"
        >
          <AppIcon :name="tab.icon" />
          <span>
            {{ tab.label }}
            <span v-if="tab.id === 'remotes'" class="sync-label"
              >y sincronización</span
            >
          </span>
        </button>
      </div>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="notice || busy" role="status">
      {{ notice || "Consultando Git…" }}
    </p>
    <div
      role="tabpanel"
      id="collaboration-panel"
      :key="area"
      :data-area="area"
      :aria-labelledby="`tab-${area}`"
    >
      <button v-if="!current && !busy" class="control" @click="retry">
        Reintentar
      </button>
      <template v-if="current && area === 'branches'">
        <fieldset :disabled="busy">
          <legend id="local-branch">Rama local</legend>
          <div class="field-row">
            <select
              aria-labelledby="local-branch"
              v-model="branchName"
              :disabled="!branches.length"
              @change="selectBranch"
            >
              <option value="" disabled>
                {{
                  branches.length ? "Selecciona una rama" : "Sin ramas locales"
                }}
              </option>
              <option
                v-for="item in branches"
                :key="item.name"
                :value="item.name"
              >
                {{ short(item.name)
                }}{{ item.name === current.branch ? " (actual)" : "" }}
              </option>
            </select>
            <div class="collaboration-actions">
              <button
                class="control"
                :disabled="!selectedBranch || branchName === current.branch"
                @click="
                  plan(
                    { kind: 'switchBranch', name: branchName },
                    `Cambiar de ${current.branch ? short(current.branch) : 'HEAD separado'} a ${short(branchName)}. Git rechazará el cambio si hay archivos locales que se sobrescribirían.`,
                  )
                "
              >
                Cambiar a esta rama
              </button>
              <button
                class="control destructive"
                :disabled="!selectedBranch || branchName === current.branch"
                @click="
                  plan(
                    { kind: 'deleteBranch', name: branchName },
                    `Eliminar la rama local ${short(branchName)}. Git comprobará que esté integrada y que no se use en otra copia.`,
                  )
                "
              >
                <AppIcon name="trash" /> Eliminar rama
              </button>
            </div>
          </div>
        </fieldset>
        <fieldset :disabled="busy">
          <legend>Crear o renombrar rama</legend>
          <div class="field-pair">
            <label class="collaboration-field"
              >Nombre de rama
              <input
                v-model="newBranch"
                spellcheck="false"
                placeholder="mi-rama"
              />
            </label>
            <label v-if="current.refs.length" class="collaboration-field"
              >Crear desde
              <select v-model="start">
                <option v-if="current.head" :value="current.head">
                  HEAD · {{ current.head.slice(0, 7) }}
                </option>
                <template v-for="item in current.refs" :key="item.name">
                  <option
                    v-if="item.target && !item.symbolic"
                    :value="item.target"
                  >
                    {{ short(item.name) }} · {{ item.target.slice(0, 7) }}
                  </option>
                </template>
              </select>
            </label>
          </div>
          <div class="collaboration-actions">
            <button
              class="primary"
              :disabled="!newBranch.trim() || !start"
              @click="
                apply({
                  kind: 'createBranch',
                  name: headPrefix + newBranch.trim(),
                  start,
                })
              "
            >
              <AppIcon name="stage" /> Crear rama
            </button>
            <button
              class="control"
              :disabled="!selectedBranch || !newBranch.trim()"
              @click="
                plan(
                  {
                    kind: 'renameBranch',
                    name: branchName,
                    destination: headPrefix + newBranch.trim(),
                  },
                  `Renombrar ${short(branchName)} a ${newBranch.trim()}.`,
                )
              "
            >
              Renombrar rama seleccionada
            </button>
          </div>
        </fieldset>
        <fieldset :disabled="busy">
          <legend id="tracking-branch">Rama remota de seguimiento</legend>
          <div class="field-row">
            <select
              aria-labelledby="tracking-branch"
              v-model="upstream"
              :disabled="!selectedBranch"
            >
              <option value="">Sin seguimiento</option>
              <option
                v-if="
                  upstream &&
                  !remoteBranches.some((item) => item.name === upstream)
                "
                :value="upstream"
              >
                {{ short(upstream) }} (no disponible)
              </option>
              <option
                v-for="item in remoteBranches"
                :key="item.name"
                :value="item.name"
              >
                {{ short(item.name) }}
              </option>
            </select>
            <button
              class="control"
              :disabled="
                !selectedBranch || (selectedBranch.upstream ?? '') === upstream
              "
              @click="
                apply({
                  kind: 'setUpstream',
                  name: branchName,
                  upstream: upstream || null,
                })
              "
            >
              Guardar seguimiento
            </button>
          </div>
        </fieldset>
      </template>
      <template v-else-if="current && area === 'tags'">
        <fieldset :disabled="busy">
          <legend class="sr-only">Gestionar etiqueta</legend>
          <div class="field-pair">
            <label class="collaboration-field"
              >Etiqueta local
              <select v-model="tagName" :disabled="!tags.length">
                <option value="" disabled>
                  {{
                    tags.length
                      ? "Selecciona una etiqueta"
                      : "Sin etiquetas locales"
                  }}
                </option>
                <option
                  v-for="item in tags"
                  :key="item.name"
                  :value="item.name"
                >
                  {{ short(item.name) }}
                </option>
              </select>
            </label>
            <label class="collaboration-field"
              >Remoto de publicación
              <select
                v-model="remoteName"
                :disabled="!remotes.length"
                @change="selectRemote"
              >
                <option value="" disabled>
                  {{ remotes.length ? "Selecciona un remoto" : "Sin remotos" }}
                </option>
                <option
                  v-for="item in remotes"
                  :key="item.name"
                  :value="item.name"
                >
                  {{ item.name }}
                </option>
              </select>
            </label>
          </div>
          <div class="collaboration-actions">
            <button
              class="control"
              :disabled="!tagName || !selectedRemote?.pushUrl"
              @click="publish(tagName, tagName)"
            >
              Publicar etiqueta
            </button>
            <button
              class="control destructive"
              :disabled="!tagName"
              @click="
                plan(
                  { kind: 'deleteTag', name: tagName },
                  `Eliminar la etiqueta local ${short(tagName)}.`,
                )
              "
            >
              <AppIcon name="trash" /> Eliminar etiqueta local
            </button>
          </div>
        </fieldset>
        <fieldset :disabled="busy">
          <legend>Nueva etiqueta</legend>
          <div class="field-pair">
            <label class="collaboration-field"
              >Nombre de etiqueta
              <input v-model="newTag" spellcheck="false" placeholder="v1.0.0" />
            </label>
            <label v-if="current.refs.length" class="collaboration-field"
              >Commit
              <select v-model="start">
                <option v-if="current.head" :value="current.head">
                  HEAD · {{ current.head.slice(0, 7) }}
                </option>
                <template v-for="item in current.refs" :key="item.name">
                  <option
                    v-if="item.target && !item.symbolic"
                    :value="item.target"
                  >
                    {{ short(item.name) }} · {{ item.target.slice(0, 7) }}
                  </option>
                </template>
              </select>
            </label>
          </div>
          <label class="collaboration-field"
            >Mensaje para etiqueta anotada
            <textarea v-model="tagMessage" rows="2" />
          </label>
          <button
            class="primary"
            :disabled="!newTag.trim() || !start"
            @click="
              apply({
                kind: 'createTag',
                name: tagPrefix + newTag.trim(),
                start,
                message: tagMessage.trim() || null,
              })
            "
          >
            <AppIcon name="stage" /> Crear etiqueta
          </button>
        </fieldset>
      </template>
      <template v-else-if="current">
        <fieldset :disabled="busy">
          <legend>Configuración de remotos</legend>
          <div class="field-pair remote-url">
            <label class="collaboration-field"
              >Remoto
              <select
                v-model="remoteName"
                :disabled="!remotes.length"
                @change="selectRemote"
              >
                <option value="" disabled>
                  {{ remotes.length ? "Selecciona un remoto" : "Sin remotos" }}
                </option>
                <option
                  v-for="item in remotes"
                  :key="item.name"
                  :value="item.name"
                >
                  {{ item.name }}
                </option>
              </select>
            </label>
            <label class="collaboration-field"
              >URL o ruta local absoluta
              <input v-model="url" spellcheck="false" autocomplete="off" />
            </label>
          </div>
          <p v-if="selectedRemote">
            Publicación
            <bdi>{{ selectedRemote.pushUrl ?? "Sin un destino admitido" }}</bdi>
          </p>
          <div class="collaboration-actions">
            <button
              class="control"
              :disabled="!remoteName || !url.trim()"
              @click="saveRemote(true)"
            >
              Actualizar URL
            </button>
            <button
              class="control destructive"
              :disabled="!remoteName"
              @click="
                plan(
                  { kind: 'removeRemote', name: remoteName },
                  `Quitar ${remoteName} y sus referencias locales de seguimiento.`,
                )
              "
            >
              <AppIcon name="trash" /> Quitar remoto
            </button>
          </div>
          <div class="field-row">
            <label class="collaboration-field"
              >Nombre del nuevo remoto
              <input
                v-model="newRemote"
                placeholder="origin"
                spellcheck="false"
            /></label>
            <button
              class="control"
              :disabled="!newRemote.trim() || !url.trim()"
              @click="saveRemote(false)"
            >
              Añadir con esta URL
            </button>
          </div>
        </fieldset>
        <fieldset :disabled="busy">
          <legend>Sincronización</legend>
          <p v-if="selectedRemote?.lastFetch">
            Última obtención · {{ timestamp(selectedRemote.lastFetch) }}
          </p>
          <p v-if="current.ahead !== null && current.behind !== null">
            Según la última información local · {{ current.ahead }} por publicar
            · {{ current.behind }} por integrar.
          </p>
          <div class="collaboration-actions sync-actions">
            <button
              class="control"
              :disabled="!selectedRemote?.fetchUrl"
              @click="apply({ kind: 'fetch', name: remoteName })"
            >
              Obtener de {{ remoteName || "un remoto" }}
            </button>
            <button
              class="control"
              :disabled="!activeUpstream || !current.behind || !!current.ahead"
              @click="
                plan(
                  { kind: 'integrate' },
                  `Avanzar ${short(current.branch ?? '')} hasta ${short(activeUpstream?.name ?? '')} por avance directo.`,
                )
              "
            >
              Integrar por avance directo
            </button>
            <button
              class="control"
              :disabled="!activeUpstream || !current.head"
              @click="compareUpstream"
            >
              Comparar con seguimiento
            </button>
            <button
              class="control"
              :disabled="!activeUpstream || !current.head"
              @click="inspectDivergence"
            >
              Ver commits de ambos lados
            </button>
          </div>
          <p v-if="current.ahead && current.behind">
            Las ramas divergieron. Revisa las diferencias entre sus puntas.
          </p>
        </fieldset>
        <fieldset :disabled="busy">
          <legend>Publicación</legend>
          <div class="field-pair">
            <label class="collaboration-field"
              >Rama a publicar
              <select
                v-model="pushBranch"
                :disabled="!branches.length"
                @change="selectPushBranch"
              >
                <option v-if="!branches.length" value="">
                  Sin ramas locales
                </option>
                <option
                  v-for="item in branches"
                  :key="item.name"
                  :value="item.name"
                >
                  {{ short(item.name) }}
                </option>
              </select>
            </label>
            <label class="collaboration-field"
              >Nombre de la rama de destino
              <input v-model="pushDestination" spellcheck="false" />
            </label>
          </div>
          <button
            class="primary"
            :disabled="
              !selectedRemote?.pushUrl || !pushBranch || !pushDestination.trim()
            "
            @click="publish(pushBranch, headPrefix + pushDestination.trim())"
          >
            Publicar rama
          </button>
        </fieldset>
      </template>
    </div>
    <dialog
      ref="review"
      class="collaboration-review"
      aria-labelledby="collaboration-review-title"
      @close="restoreReviewFocus"
    >
      <h2 id="collaboration-review-title">Revisar operación</h2>
      <p>{{ pending?.description }}</p>
      <div v-if="exchange">
        <p v-if="!exchange.remoteKnown">
          Sin una referencia local del destino. Obtén los cambios del remoto
          para confirmar qué commits faltan.
        </p>
        <h3>
          {{
            exchange.remoteKnown
              ? "Commits salientes conocidos"
              : "Commits locales recientes"
          }}
        </h3>
        <ul v-if="exchange.outgoing.length">
          <li v-for="item in exchange.outgoing" :key="item.id">
            <code>{{ item.id.slice(0, 7) }}</code> <bdi>{{ item.subject }}</bdi>
          </li>
        </ul>
        <p v-else>Sin commits salientes.</p>
        <template v-if="exchange.remoteKnown">
          <h3>Commits entrantes conocidos</h3>
          <ul v-if="exchange.incoming.length">
            <li v-for="item in exchange.incoming" :key="item.id">
              <code>{{ item.id.slice(0, 7) }}</code>
              <bdi>{{ item.subject }}</bdi>
            </li>
          </ul>
          <p v-else>Sin commits entrantes.</p>
        </template>
        <p v-if="exchange.truncated">Se muestran hasta 20 commits por lado.</p>
      </div>
      <div class="collaboration-actions">
        <button class="control" autofocus @click="review?.close()">
          {{ pending?.action ? "Cancelar" : "Cerrar" }}
        </button>
        <button v-if="pending?.action" class="primary" @click="confirm">
          Confirmar
        </button>
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.collaboration-view {
  --gutter: 28px;
  --content-width: 64rem;
  --control-border: color-mix(in srgb, var(--ink) 20%, var(--panel));
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  overflow-wrap: anywhere;
  container: collaboration / inline-size;
}
.collaboration-header {
  flex: none;
  border-bottom: 1px solid var(--line);
}
.collaboration-header h2,
[role="tablist"] {
  max-width: var(--content-width);
  margin-inline: auto;
  padding-inline: var(--gutter);
}
.collaboration-header h2 {
  padding-block: 24px 8px;
  letter-spacing: -0.025em;
  font-size: 24px;
}
[role="tablist"] {
  display: flex;
  gap: 12px;
}
[role="tab"] {
  gap: 8px;
  padding: 12px;
  position: relative;
  border-radius: 0;
  font-weight: 600;
}
[role="tab"][aria-selected="true"] {
  color: var(--accent);
}
[role="tab"][aria-selected="true"]::after {
  content: "";
  position: absolute;
  inset: auto 0 0;
  border-bottom: 3px solid;
}
[role="tab"]:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -6px;
}
[role="tabpanel"] {
  overflow: auto;
  padding-inline: max(
    var(--gutter),
    calc((100% - var(--content-width)) / 2 + var(--gutter))
  );
  flex: 1;
}
.collaboration-view > p,
[role="tabpanel"] p {
  margin: 0;
  max-width: none;
  font-size: 13px;
}
.collaboration-view > p {
  padding: 12px
    max(var(--gutter), calc((100% - var(--content-width)) / 2 + var(--gutter)));
  background: var(--canvas);
}
.empty > p {
  margin-top: auto;
  text-align: center;
  background: none;
}
.empty [role="tabpanel"] {
  flex: 0 1 auto;
  margin-bottom: auto;
  padding-block: 8px;
  text-align: center;
}
.empty [role="tabpanel"] > button {
  margin-inline: auto;
}
fieldset {
  display: grid;
  gap: 16px;
  min-width: 0;
  margin: 24px 0 0;
  padding: 0 0 24px;
  border: none;
}
fieldset:not(:last-child) {
  border-bottom: 1px solid var(--line);
}
legend:not(.sr-only) {
  padding: 0 0 16px;
  font-size: 16px;
  font-weight: 600;
}
.field-row,
.field-pair {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: 12px;
}
.field-pair {
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}
.remote-url {
  grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
}
.sync-actions {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr));
  align-items: stretch;
}
.collaboration-field {
  gap: 8px;
  color: var(--muted);
  font-size: 13px;
  font-weight: 500;
}
[role="tabpanel"] :is(input, select, textarea) {
  min-width: 0;
  width: 100%;
  min-height: 40px;
  padding: 8px 12px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  color: var(--ink);
  background: var(--canvas);
  font: inherit;
  font-size: 14px;
  font-weight: 400;
}
select {
  height: 40px;
  text-overflow: ellipsis;
}
textarea {
  resize: vertical;
}
input::placeholder {
  color: var(--muted);
}
[role="tabpanel"] :is(input, select, textarea):focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
[role="tabpanel"] :is(.control, .primary) {
  gap: 8px;
  margin: 0;
  padding: 8px 14px;
  height: auto;
  min-height: 40px;
  border-radius: 8px;
  font-size: 14px;
  font-weight: 500;
}
fieldset > button {
  justify-self: start;
}
.control {
  border-color: var(--control-border);
}
.control:enabled:hover {
  border-color: currentColor;
}
.destructive:enabled {
  color: var(--danger);
}
[role="tabpanel"] button:disabled {
  cursor: not-allowed;
  opacity: 0.8;
  color: var(--muted);
  background: var(--canvas);
  border-color: var(--line);
  box-shadow: none;
  filter: none;
}
[role="tabpanel"] .primary:disabled {
  background: var(--selection);
  color: var(--accent);
}
@media (forced-colors: active) {
  [role="tabpanel"] button:disabled {
    color: GrayText;
  }
}
.collaboration-review {
  overflow-wrap: anywhere;
}
@container collaboration (min-width: 790px) {
  .collaboration-view:not(.empty) [role="tabpanel"] {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-content: start;
    align-items: start;
    column-gap: 32px;
  }
  .collaboration-view:not(.empty) [data-area="branches"] {
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
  }
  .collaboration-view:not(.empty) [data-area="tags"] {
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
  }
  [data-area="branches"] fieldset:first-child,
  [data-area="remotes"] fieldset:last-child {
    grid-column: 1 / -1;
  }
  [data-area="branches"] fieldset:nth-child(2),
  [data-area="tags"] fieldset:first-child,
  [data-area="remotes"] fieldset:nth-child(-n + 2) {
    border-bottom: 0;
  }
  [data-area="branches"] fieldset:last-child .field-row {
    grid-template-columns: minmax(0, 1fr);
    justify-items: start;
  }
  .sync-actions {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 11rem), 1fr));
  }
}
@media (max-width: 660px) {
  .collaboration-view {
    --gutter: 16px;
  }
  .collaboration-header h2 {
    padding-block-start: 16px;
    font-size: 21px;
  }
  [role="tablist"] {
    gap: 12px;
    justify-content: space-around;
  }
  [role="tab"] {
    font-size: 13px;
    padding-inline: 8px;
  }
  .field-row,
  .field-pair {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (max-width: 520px) {
  [role="tab"] {
    flex: 1;
    flex-direction: column;
    gap: 4px;
    padding-block: 8px;
  }
  .sync-label {
    display: none;
  }
}
</style>
