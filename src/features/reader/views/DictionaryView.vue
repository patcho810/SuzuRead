<script setup lang="ts">
import DictionaryPanel from "../components/DictionaryPanel.vue";
</script>
<template>
  <div class="route-view dictionary-view">
    <h1 class="view-title">词典</h1>
    <p class="view-description">按语言查询单词和短语，安装资源后可离线使用。</p>
    <DictionaryPanel class="dictionary-content" />
  </div>
</template>
<style scoped>
.dictionary-view {
  max-width: 820px;
}
.dictionary-content {
  margin-top: 32px;
}
</style>
