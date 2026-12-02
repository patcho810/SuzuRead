<script setup lang="ts">
// 行内节点：文本走插值，粗体 / 斜体可嵌套，故按文件名递归引用自身。
// 段落引用渲染成按钮，点击由 RichText 统一接住。
import type { InlineNode } from "../model/richText";

defineProps<{ nodes: InlineNode[] }>();
</script>

<template>
  <template v-for="(node, index) in nodes" :key="index">
    <template v-if="node.type === 'text'">{{ node.text }}</template>
    <strong v-else-if="node.type === 'strong'"><RichInline :nodes="node.children" /></strong>
    <em v-else-if="node.type === 'em'"><RichInline :nodes="node.children" /></em>
    <code v-else-if="node.type === 'code'">{{ node.text }}</code>
    <button
      v-else-if="node.type === 'cite'"
      type="button"
      class="rich-cite"
      :data-block="node.blockId"
      title="跳到这一段"
    >
      {{ node.label }}
    </button>
    <br v-else />
  </template>
</template>
