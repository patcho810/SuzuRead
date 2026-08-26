<script setup lang="ts">
import { NCheckbox } from "naive-ui";

defineProps<{ checked: boolean }>();
defineEmits<{ (event: "update:checked", value: boolean): void }>();
</script>

<template>
  <div class="export-dialog">
    <p class="export-hint">重建并校验工程，导出为可发布的 .srpkg 包。</p>
    <NCheckbox :checked="checked" @update:checked="$emit('update:checked', $event)">
      同时导入书架
    </NCheckbox>
  </div>
</template>

<style scoped>
.export-hint {
  margin: 0 0 12px;
}
</style>
