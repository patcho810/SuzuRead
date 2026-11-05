<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NPopconfirm } from "naive-ui";
import type { Block, Sentence } from "../../../types/srpkg";
import type { TextRange } from "../../../types/layout";
import type { ContentEdit } from "../model/contentEdits";
import type { AnnotationDraft } from "./AnnotationEditor.vue";
import BlockLayoutEditor from "./BlockLayoutEditor.vue";
import { numberedNotes } from "../../book-layout/model/annotations";

const props = defineProps<{
  block: Block;
  sentence: Sentence | null;
  previousBlockId: string | null;
}>();
const emit = defineEmits<{
  (event: "edit", edit: ContentEdit): void;
  (event: "annotation", draft: AnnotationDraft): void;
  (event: "select", sentenceId: string): void;
  (event: "selection-menu", ranges: TextRange[], x: number, y: number): void;
}>();
const drafts = reactive<Record<string, string>>({});
const sourceInput = ref<HTMLTextAreaElement | null>(null);
const layoutEditor = ref<InstanceType<typeof BlockLayoutEditor> | null>(null);
watch(
  () => props.sentence,
  (sentence, previous) => {
    if (
      sentence &&
      (!(sentence.id in drafts) ||
        (sentence.id === previous?.id && sentence.text !== previous.text))
    )
      drafts[sentence.id] = sentence.text;
  },
  { immediate: true },
);
const sentenceIndex = computed(() =>
  props.block.sentences.findIndex((s) => s.id === props.sentence?.id),
);
const nextSentence = computed(() => props.block.sentences[sentenceIndex.value + 1]);
const notes = computed(() => numberedNotes([props.block]));
const textChanged = computed(
  () => props.sentence && drafts[props.sentence.id] !== props.sentence.text,
);
const hasPendingChanges = computed(() =>
  Boolean(textChanged.value || layoutEditor.value?.hasPendingChanges),
);
defineExpose({ hasPendingChanges });

function selectionMenu(event: MouseEvent) {
  const input = sourceInput.value;
  if (!input || !props.sentence || textChanged.value || input.selectionStart === input.selectionEnd)
    return;
  event.preventDefault();
  emit(
    "selection-menu",
    [{ sentence_id: props.sentence.id, start: input.selectionStart, end: input.selectionEnd }],
    event.clientX,
    event.clientY,
  );
}
function splitAtCursor() {
  if (!props.sentence || !sourceInput.value) return;
  emit("edit", {
    kind: "split-sentence",
    blockId: props.block.id,
    sentenceId: props.sentence.id,
    offset: sourceInput.value.selectionStart,
  });
}
</script>

<template>
  <div class="content-inspector">
    <label
      >段落类型
      <select
        v-if="block.type !== 'image'"
        :value="block.type"
        @change="
          emit('edit', {
            kind: 'block-type',
            blockId: block.id,
            type: ($event.target as HTMLSelectElement).value as 'paragraph' | 'heading' | 'note',
          })
        "
      >
        <option value="paragraph">正文</option>
        <option value="heading">标题</option>
        <option value="note">补充段落</option></select
      ><span v-else>插图</span>
    </label>
    <template v-if="sentence">
      <label
        >当前句<select
          :value="sentence.id"
          @change="emit('select', ($event.target as HTMLSelectElement).value)"
        >
          <option v-for="(item, index) in block.sentences" :key="item.id" :value="item.id">
            {{ index + 1 }} · {{ item.text.slice(0, 20) || "空句" }}
          </option>
        </select></label
      >
      <label
        >原文<textarea
          ref="sourceInput"
          v-model="drafts[sentence.id]"
          rows="5"
          spellcheck="false"
          @contextmenu="selectionMenu"
        />
      </label>
      <button
        :disabled="!textChanged"
        @click="
          emit('edit', {
            kind: 'text',
            blockId: block.id,
            sentenceId: sentence.id,
            text: drafts[sentence.id],
          })
        "
      >
        应用原文修改
      </button>
      <button v-if="textChanged" @click="drafts[sentence.id] = sentence.text">
        还原未应用的原文
      </button>
      <small>选中文字后右键可添加注释、特殊注音。请先应用原文修改。</small>
      <label class="check"
        ><input
          type="checkbox"
          :checked="sentence.line_start"
          :disabled="sentenceIndex === 0"
          @change="
            emit('edit', {
              kind: 'line-start',
              blockId: block.id,
              sentenceId: sentence.id,
              value: ($event.target as HTMLInputElement).checked,
            })
          "
        />本句另起一行</label
      >
      <details>
        <summary>句子与段落</summary>
        <div class="actions">
          <button :disabled="Boolean(textChanged)" @click="splitAtCursor">在光标处分句</button>
          <button
            v-if="nextSentence"
            @click="
              emit('edit', {
                kind: 'merge-sentences',
                blockId: block.id,
                firstId: sentence.id,
                secondId: nextSentence.id,
              })
            "
          >
            合并下一句
          </button>
          <button
            @click="
              emit('edit', { kind: 'insert-sentence', blockId: block.id, afterId: sentence.id })
            "
          >
            后插空句
          </button>
          <button
            :disabled="sentenceIndex === 0"
            @click="
              emit('edit', { kind: 'split-block', blockId: block.id, sentenceId: sentence.id })
            "
          >
            从本句另起一段
          </button>
          <NPopconfirm
            @positive-click="
              emit('edit', { kind: 'delete-sentence', blockId: block.id, sentenceId: sentence.id })
            "
            ><template #trigger><button>删除本句</button></template
            >删除原文及其译文？可通过撤销恢复。</NPopconfirm
          >
        </div>
      </details>
    </template>
    <details open>
      <summary>段落排版</summary>
      <BlockLayoutEditor
        ref="layoutEditor"
        :block="block"
        @save="emit('edit', { kind: 'layout', blockId: block.id, layout: $event })"
      />
    </details>
    <details v-if="notes.length || sentence?.ruby?.length" open>
      <summary>注释与特殊注音</summary>
      <div v-for="note in notes" :key="note.id" class="annotation-entry">
        <button
          @click="
            emit('annotation', { kind: 'note', id: note.id, ranges: note.ranges, text: note.text })
          "
        >
          注释 · {{ note.text.slice(0, 32) }}
        </button>
        <button
          aria-label="移除注释"
          @click="emit('edit', { kind: 'remove-note', blockId: block.id, id: note.id })"
        >
          移除
        </button>
      </div>
      <div v-for="ruby in sentence?.ruby ?? []" :key="ruby.id" class="annotation-entry">
        <button
          @click="
            emit('annotation', {
              kind: 'ruby',
              id: ruby.id,
              ranges: [{ sentence_id: sentence!.id, start: ruby.start, end: ruby.end }],
              text: ruby.text,
              style: ruby.style,
            })
          "
        >
          注音 · {{ ruby.text }}
        </button>
        <button
          aria-label="移除注音"
          @click="
            emit('edit', {
              kind: 'remove-ruby',
              blockId: block.id,
              sentenceId: sentence!.id,
              id: ruby.id,
            })
          "
        >
          移除
        </button>
      </div>
    </details>
    <div class="actions">
      <button @click="emit('edit', { kind: 'insert-block', afterId: block.id })">后插段落</button>
      <button
        v-if="previousBlockId"
        @click="
          emit('edit', { kind: 'merge-blocks', firstId: previousBlockId, secondId: block.id })
        "
      >
        合并到上一段
      </button>
      <NPopconfirm @positive-click="emit('edit', { kind: 'delete-block', blockId: block.id })"
        ><template #trigger><button>删除段落</button></template
        >删除此段原文、译文及注释？可通过撤销恢复。</NPopconfirm
      >
    </div>
  </div>
</template>

<style scoped>
.content-inspector {
  display: grid;
  gap: 14px;
  font: 13px/1.6 var(--font-ui);
}
label {
  display: grid;
  gap: 6px;
}
label.check {
  display: flex;
  align-items: center;
  gap: 8px;
}
input,
select,
textarea,
button {
  font: inherit;
  color: inherit;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 4px;
  padding: 6px;
  min-width: 0;
}
textarea {
  resize: vertical;
  white-space: pre-wrap;
}
button,
summary {
  cursor: pointer;
}
button:disabled {
  opacity: 0.45;
  cursor: default;
}
small {
  color: var(--r-text-dim);
}
summary {
  margin-bottom: 10px;
  font-weight: 600;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.annotation-entry {
  display: flex;
  gap: 6px;
  margin-bottom: 6px;
}
.annotation-entry button:first-child {
  flex: 1;
  text-align: left;
}
</style>
