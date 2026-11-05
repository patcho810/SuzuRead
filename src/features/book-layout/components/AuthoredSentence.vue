<script setup lang="ts">
import { ref, watchEffect } from "vue";
import type { Sentence } from "../../../types/srpkg";
import { sourceNode, wholeSentence } from "../dom/sourceText";
import "../book-layout.css";

const props = defineProps<{ sentence: Sentence }>();
const host = ref<HTMLElement | null>(null);
watchEffect(() => {
  if (host.value)
    host.value.replaceChildren(sourceNode(wholeSentence({ ...props.sentence, tokens: [] }), []));
});
</script>

<template>
  <p ref="host" class="book-layout book-source authored-sentence" />
</template>

<style scoped>
.authored-sentence {
  white-space: break-spaces;
  overflow-wrap: anywhere;
  font: inherit;
}
</style>
