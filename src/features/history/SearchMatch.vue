<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{ text: string; term: string }>();
const start = computed(() =>
  props.text.toLocaleLowerCase().indexOf(props.term),
);
</script>

<template>
  <bdi v-if="start < 0">{{ text }}</bdi>
  <bdi v-else
    >{{ text.slice(0, start)
    }}<mark>{{ text.slice(start, start + term.length) }}</mark
    >{{ text.slice(start + term.length) }}</bdi
  >
</template>

<style scoped>
mark {
  color: var(--ink);
  background: light-dark(#ffedab, #705426);
  border-radius: 3px;
  font-weight: 650;
}
</style>
