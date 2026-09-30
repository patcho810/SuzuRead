<script setup lang="ts">
// 行内节点：文本走插值，粗体 / 斜体可嵌套，故按文件名递归引用自身。
import type { InlineNode } from "../model/richText";

defineProps<{ nodes: InlineNode[] }>();
</script>

<template>
  <template v-for="(node, index) in nodes" :key="index">
    <template v-if="node.type === 'text'">{{ node.text }}</template>
    <strong v-else-if="node.type === 'strong'"><RichInline :nodes="node.children" /></strong>
    <em v-else-if="node.type === 'em'"><RichInline :nodes="node.children" /></em>
    <code v-else-if="node.type === 'code'">{{ node.text }}</code>
    <br v-else />
  </template>
</template>
