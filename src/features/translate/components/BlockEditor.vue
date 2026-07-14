<script setup lang="ts">
// 块编辑器：遍历一章的 blocks 渲染。文本块逐句交给 SentenceEditor；
// 图片块 MVP 只读展示（加图能力延后，见计划 §7）。块级操作行（改类型/块增删/拆合）
// 在 Phase C 接入，这里先渲染 + 句级改原文/注译文（Phase B）。
import { computed } from "vue";
import { NButton, NButtonGroup, NSelect, NTag } from "naive-ui";
import type { Block, BlockType, Chapter } from "../../../types/srpkg";
import type { EditorState } from "../../../types/editor";
import { srpkgAssetUrl } from "../../../api/asset";
import SentenceEditor from "./SentenceEditor.vue";

const props = defineProps<{
  chapter: Chapter;
  editor: EditorState;
  /** 图片块预览用（工程未入库，MVP 草稿无图，实际拿不到；留接口一致）。 */
  projectId?: string;
}>();

const emit = defineEmits<{
  (e: "edit-text", blockId: string, sentenceId: string, text: string): void;
  (e: "inject-translation", blockId: string, sentenceId: string, text: string): void;
  (e: "split-sentence", blockId: string, sentenceId: string, offsetUtf16: number): void;
  (e: "merge-sentences", blockId: string, firstId: string, secondId: string): void;
  (e: "insert-sentence", blockId: string, afterSentenceId: string | null): void;
  (e: "delete-sentence", blockId: string, sentenceId: string): void;
  (e: "set-block-type", blockId: string, blockType: BlockType): void;
  (e: "insert-block", afterBlockId: string | null): void;
  (e: "delete-block", blockId: string): void;
  (e: "split-block", blockId: string, atSentenceId: string): void;
  (e: "merge-blocks", firstBlockId: string, secondBlockId: string): void;
}>();

const blocks = computed(() => props.chapter.blocks);

const blockTypeOptions: { label: string; value: BlockType }[] = [
  { label: "段落", value: "paragraph" },
  { label: "标题", value: "heading" },
  { label: "注释", value: "note" },
];

function isImage(block: Block): boolean {
  return block.type === "image";
}

// 与上一块合并可用性：需与前一块都是文本块。
function canMergePrev(index: number): boolean {
  if (index === 0) return false;
  return !isImage(blocks.value[index - 1]) && !isImage(blocks.value[index]);
}

function onSentenceMergePrev(block: Block, sentenceIndex: number) {
  if (sentenceIndex === 0) return;
  const first = block.sentences[sentenceIndex - 1];
  const second = block.sentences[sentenceIndex];
  emit("merge-sentences", block.id, first.id, second.id);
}
</script>

<template>
  <div class="block-editor">
    <button class="block-inserter" type="button" @click="emit('insert-block', null)">
      + 在开头插入段落
    </button>

    <section
      v-for="(block, blockIndex) in blocks"
      :key="block.id"
      class="block"
      :class="`block--${block.type}`"
      :data-block-id="block.id"
    >
      <header class="block-head">
        <span class="block-id">{{ block.id }}</span>
        <div class="block-tools">
          <template v-if="!isImage(block)">
            <NSelect
              class="block-type"
              size="tiny"
              :value="block.type"
              :options="blockTypeOptions"
              @update:value="(v: BlockType) => emit('set-block-type', block.id, v)"
            />
            <NButtonGroup size="tiny">
              <NButton
                quaternary
                :disabled="!canMergePrev(blockIndex)"
                title="与上一块合并"
                @click="emit('merge-blocks', blocks[blockIndex - 1].id, block.id)"
              >
                合并上块
              </NButton>
              <NButton quaternary type="error" title="删除整块" @click="emit('delete-block', block.id)">
                删块
              </NButton>
            </NButtonGroup>
          </template>
          <NTag v-else size="tiny" :bordered="false">图片（只读）</NTag>
        </div>
      </header>

      <!-- 图片块：MVP 只读展示。 -->
      <div v-if="isImage(block)" class="image-block">
        <img
          v-if="block.image?.src && projectId"
          class="image"
          :src="srpkgAssetUrl(projectId, block.image.src)"
          :alt="block.image.alt ?? ''"
        />
        <div v-else class="image-placeholder">
          <span>{{ block.image?.alt ?? block.image?.src ?? "包内图片" }}</span>
        </div>
        <p v-if="block.image?.caption" class="image-caption">{{ block.image.caption }}</p>
      </div>

      <!-- 文本块：逐句编辑。 -->
      <div v-else class="sentences">
        <SentenceEditor
          v-for="(sentence, sentenceIndex) in block.sentences"
          :key="sentence.id"
          :block-id="block.id"
          :sentence="sentence"
          :state="editor.sentences[sentence.id]"
          :is-first="sentenceIndex === 0"
          :is-last="sentenceIndex === block.sentences.length - 1"
          @edit-text="(text) => emit('edit-text', block.id, sentence.id, text)"
          @inject-translation="(text) => emit('inject-translation', block.id, sentence.id, text)"
          @split="(offset) => emit('split-sentence', block.id, sentence.id, offset)"
          @split-block-before="emit('split-block', block.id, sentence.id)"
          @merge-prev="onSentenceMergePrev(block, sentenceIndex)"
          @insert-after="emit('insert-sentence', block.id, sentence.id)"
          @delete="emit('delete-sentence', block.id, sentence.id)"
        />
      </div>

      <button class="block-inserter" type="button" @click="emit('insert-block', block.id)">
        + 在此块后插入段落
      </button>
    </section>

    <p v-if="blocks.length === 0" class="empty">本章暂无内容块。</p>
  </div>
</template>

<style scoped>
.block-editor {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-width: 860px;
  margin: 0 auto;
}
.block {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
  border: 1px solid var(--r-border, #30332f);
  border-radius: 10px;
  background: color-mix(in srgb, var(--r-panel-bg, #181a19) 60%, transparent);
}
.block--heading {
  border-color: var(--r-accent, #8577e8);
}
.block-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.block-id {
  font-family: ui-monospace, monospace;
  font-size: 11px;
  color: var(--r-text-faint, #8f8c84);
}
.block-tools {
  display: flex;
  align-items: center;
  gap: 6px;
}
.block-type {
  width: 88px;
}
.sentences {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.block-inserter {
  appearance: none;
  border: 1px dashed var(--r-border, #30332f);
  border-radius: 8px;
  background: transparent;
  color: var(--r-text-faint, #8f8c84);
  padding: 6px;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.block-inserter:hover {
  color: var(--r-accent, #8577e8);
  border-color: var(--r-accent, #8577e8);
}
.image-block {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.image {
  display: block;
  max-width: 100%;
  height: auto;
  border-radius: 8px;
}
.image-placeholder {
  min-height: 120px;
  border: 1px dashed var(--r-placeholder-border, #565950);
  border-radius: 8px;
  display: grid;
  place-items: center;
  color: var(--r-text-faint, #8f8c84);
}
.image-caption {
  margin: 0;
  color: var(--r-text-dim, #bebbb1);
  font-size: 13px;
}
.empty {
  color: var(--r-text-faint, #8f8c84);
  text-align: center;
  padding: 40px;
}
</style>
