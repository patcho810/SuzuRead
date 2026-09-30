<script setup lang="ts">
defineProps<{ checked: boolean }>();
defineEmits<{ (event: "update:checked", value: boolean): void }>();
</script>

<template>
  <div class="export-dialog">
    <p class="export-hint">将本书当前内容导出为 .srpkg 快照。阅读与精译始终共用书架中的这本书。</p>
  </div>
</template>

<style scoped>
.export-hint {
  margin: 0 0 12px;
}
</style>
