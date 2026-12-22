<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { version } from "../package.json";
import { checkGit, type GitStatus } from "./shared/ipc/desktop";
import AppIcon from "./shared/ui/AppIcon.vue";
import WelcomeView from "./features/repositories/WelcomeView.vue";

const themes = { system: "Sistema", light: "Claro", dark: "Oscuro" } as const;
const theme = ref<keyof typeof themes>("system");
const help = ref<HTMLDialogElement>();
const helpButton = ref<HTMLButtonElement>();
const git = ref<GitStatus>({ state: "checking" });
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
  <div class="app" :data-theme="theme">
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
    <WelcomeView />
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
          Esta versión permite elegir una carpeta y ver su nombre. Todavía no
          examina ni modifica el repositorio.
        </p>
        <p v-if="git.state === 'preview'">
          La vista web usa una carpeta de ejemplo. Ejecuta GitKraft en el
          escritorio para usar el selector del sistema.
        </p>
      </form>
    </dialog>
  </div>
</template>
