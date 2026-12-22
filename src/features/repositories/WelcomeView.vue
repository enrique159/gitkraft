<script setup lang="ts">
import AppIcon from "../../shared/ui/AppIcon.vue";
import FolderArtwork from "./FolderArtwork.vue";

defineProps<{ opening: boolean; error: string; mac: boolean }>();
defineEmits<{ open: [] }>();
</script>

<template>
  <main class="welcome-main">
    <section class="welcome" aria-labelledby="heading">
      <FolderArtwork />
      <div>
        <h1 id="heading">Bienvenido a GitKraft</h1>
        <p>
          Abre un repositorio local para revisar su historial y sus cambios.
        </p>
      </div>
      <button
        class="primary"
        :aria-disabled="opening"
        :aria-keyshortcuts="mac ? 'Meta+O' : 'Control+O'"
        @click="$emit('open')"
      >
        <AppIcon name="folder" />
        {{ opening ? "Abriendo…" : "Abrir repositorio" }}
        <kbd aria-hidden="true">{{ mac ? "⌘ O" : "Ctrl O" }}</kbd>
      </button>
      <p v-if="error" role="alert">
        {{ error }}
      </p>
    </section>
  </main>
</template>
