<script setup lang="ts">
import {
  computed,
  nextTick,
  onMounted,
  onUnmounted,
  ref,
  shallowRef,
} from "vue";
import { version } from "../package.json";
import { checkGit, type GitStatus } from "./shared/ipc/desktop";
import AppIcon from "./shared/ui/AppIcon.vue";
import {
  closeRepository,
  openRepository,
  repositoryError,
  type Repository,
} from "./shared/ipc/repository";
import RepositoryView from "./features/repositories/RepositoryView.vue";
import WelcomeView from "./features/repositories/WelcomeView.vue";

const themes = { system: "Sistema", light: "Claro", dark: "Oscuro" } as const;
const theme = ref<keyof typeof themes>("system");
const help = ref<HTMLDialogElement>();
const helpButton = ref<HTMLButtonElement>();
const git = ref<GitStatus>({ state: "checking" });
const repository = shallowRef<Repository>();
const opening = ref(false);
const error = ref("");
const mac = navigator.platform.startsWith("Mac");
const app = ref<HTMLElement>();

async function open() {
  if (opening.value) return;
  opening.value = true;
  error.value = "";
  try {
    const selected = await openRepository();
    if (selected) {
      repository.value = selected;
      await nextTick();
      app.value?.querySelector<HTMLElement>(".repo-nav button")?.focus();
    }
  } catch (reason) {
    error.value = repositoryError(
      reason,
      "No se pudo abrir el repositorio. Inténtalo de nuevo.",
    );
  } finally {
    opening.value = false;
  }
}
async function close() {
  if (!repository.value || opening.value) return;
  const id = repository.value.id;
  repository.value = undefined;
  error.value = "";
  await nextTick();
  app.value?.querySelector<HTMLElement>(".primary")?.focus();
  try {
    await closeRepository(id);
  } catch (reason) {
    error.value = repositoryError(reason);
  }
}
function shortcut(event: KeyboardEvent) {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    event.shiftKey ||
    event.altKey ||
    event.key.toLowerCase() !== "o" ||
    !(mac ? event.metaKey : event.ctrlKey) ||
    help.value?.open
  )
    return;
  event.preventDefault();
  if (!event.repeat) void open();
}
onMounted(() => window.addEventListener("keydown", shortcut));
onUnmounted(() => window.removeEventListener("keydown", shortcut));
const messages = {
  GIT_UNAVAILABLE:
    "No se encontró Git. Comprueba la instalación y vuelve a intentarlo.",
  GIT_TIMEOUT: "Git tardó demasiado en responder. Vuelve a intentarlo.",
  GIT_FAILED: "No se pudo comprobar la versión de Git. Revisa la instalación.",
};
const status = computed(() => {
  const result = git.value;
  switch (result.state) {
    case "checking":
      return "Comprobando Git…";
    case "ready":
      return "Git " + result.version;
    case "preview":
      return "Vista web · Selección simulada";
    case "error":
      return messages[result.code];
  }
});

async function refresh() {
  git.value = { state: "checking" };
  git.value = await checkGit();
}
onMounted(refresh);
</script>

<template>
  <div ref="app" class="app" :data-theme="theme" :data-workspace="!!repository">
    <header>
      <div class="brand">
        <img src="./mark.svg" alt="" width="30" height="30" />GitKraft
      </div>
      <div class="themes" role="group" aria-label="Apariencia">
        <button
          v-for="(label, key) in themes"
          :key="key"
          :aria-pressed="theme === key"
          :title="label"
          :aria-label="label"
          @click="theme = key"
        >
          <AppIcon :name="key" />
        </button>
      </div>
      <button
        ref="helpButton"
        class="icon-button"
        aria-label="Ayuda"
        title="Ayuda"
        @click="help?.showModal()"
      >
        <AppIcon name="help" />
      </button>
    </header>
    <RepositoryView
      v-if="repository"
      :key="repository.id"
      :repository="repository"
      :opening="opening"
      :error="error"
      @open="open"
      @close="close"
    />
    <WelcomeView
      v-else
      :opening="opening"
      :error="error"
      :mac="mac"
      @open="open"
    />
    <footer>
      <span class="status" role="status" :data-state="git.state">{{
        status
      }}</span>
      <button
        v-if="git.state !== 'preview'"
        class="icon-button"
        :disabled="git.state === 'checking'"
        aria-label="Volver a comprobar Git"
        title="Volver a comprobar Git"
        @click="refresh"
      >
        <AppIcon name="refresh" />
      </button>
      <span class="version">v{{ version }}</span>
    </footer>
    <dialog
      ref="help"
      aria-labelledby="help-title"
      @close="helpButton?.focus()"
    >
      <form method="dialog">
        <button class="icon-button" aria-label="Cerrar ayuda" autofocus>
          <AppIcon name="close" />
        </button>
        <h2 id="help-title">Primeros pasos</h2>
        <p>
          GitKraft comprueba si Git está instalado al iniciar. Usa la flecha
          circular de la barra inferior para repetir la comprobación.
        </p>
        <p>
          Abre un repositorio de confianza para consultar cambios locales e
          historial. Usa Actualizar para volver a leer los datos.
        </p>
        <p v-if="git.state === 'preview'">
          La vista web usa una carpeta de ejemplo. Ejecuta GitKraft en el
          escritorio para usar el selector del sistema.
        </p>
      </form>
    </dialog>
  </div>
</template>
