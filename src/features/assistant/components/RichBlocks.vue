<script setup lang="ts">
// 块级节点：段落、小标题、列表（子列表递归引用自身）、引用、代码块、分隔线。
import type { BlockNode } from "../model/richText";
import RichInline from "./RichInline.vue";

defineProps<{ blocks: BlockNode[] }>();
</script>

<template>
  <template v-for="(block, index) in blocks" :key="index">
    <p v-if="block.type === 'paragraph'"><RichInline :nodes="block.children" /></p>
    <h4
      v-else-if="block.type === 'heading'"
      class="rich-heading"
      :class="`rich-heading--${block.level}`"
    >
      <RichInline :nodes="block.children" />
    </h4>
    <component
      :is="block.ordered ? 'ol' : 'ul'"
      v-else-if="block.type === 'list'"
      :start="block.ordered && block.start !== 1 ? block.start : undefined"
    >
      <li v-for="(item, itemIndex) in block.items" :key="itemIndex">
        <RichInline :nodes="item.children" />
        <RichBlocks v-if="item.lists.length" :blocks="item.lists" />
      </li>
    </component>
    <blockquote v-else-if="block.type === 'quote'">
      <RichInline :nodes="block.children" />
    </blockquote>
    <pre v-else-if="block.type === 'code'"><code>{{ block.text }}</code></pre>
    <hr v-else />
  </template>
</template>
