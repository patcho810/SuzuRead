<script setup lang="ts">
// 句编辑单元（Phase B：可编辑原文 + 译文输入 + stale 徽标）。
// 结构编辑（split/merge/insert/delete）的按钮在 Phase C 接入，这里先留操作行占位。
//
// 交互模型与只读的 ChapterContent 不同（那边是点句/点词查询、token 套 ruby），
// 故不复用：编辑器要 textarea 改原文 + 译文输入 + 状态徽标，强行复用会 if 分支爆炸。
import { computed, ref, watch } from "vue";
import { NInput, NButton, NButtonGroup, NTag, NTooltip } from "naive-ui";
import type { Sentence } from "../../../types/srpkg";
import type { SentenceEditState } from "../../../types/editor";
import { defaultSentenceEditState } from "../../../types/editor";

const props = defineProps<{
  blockId: string;
  sentence: Sentence;
  /** 稀疏编辑态，查不到用默认。 */
  state?: SentenceEditState;
  /** 块内是否首句（决定「与上句合并」「在此句前拆块」是否可用）。 */
  isFirst: boolean;
  /** 块内是否末句（决定删句连块）。 */
  isLast: boolean;
}>();

const emit = defineEmits<{
  (e: "edit-text", text: string): void;
  (e: "inject-translation", text: string): void;
  /** 在光标处把本句拆成两句（offset 为源文 textarea 的 UTF-16 光标下标）。 */
  (e: "split", offsetUtf16: number): void;
  /** 从本句处把所在块拆成两块（本句起入新块）。仅非首句可用。 */
  (e: "split-block-before"): void;
  (e: "merge-prev"): void;
  (e: "insert-after"): void;
  (e: "delete"): void;
}>();

const st = computed(() => props.state ?? defaultSentenceEditState());

// 原文 / 译文本地草稿：与 store 解耦，失焦（blur）时才提交，避免每次按键跑一遍纯函数 + 快照。
const draftText = ref(props.sentence.text);
const draftTranslation = ref(props.sentence.translation?.text ?? "");

// 外部（撤销/切章/结构编辑）改了句内容时，同步回本地草稿。
watch(
  () => props.sentence.text,
  (v) => {
    draftText.value = v;
  },
);
watch(
  () => props.sentence.translation?.text ?? "",
  (v) => {
    draftTranslation.value = v;
  },
);

function commitText() {
  if (draftText.value !== props.sentence.text) {
    emit("edit-text", draftText.value);
  }
}

function commitTranslation() {
  const current = props.sentence.translation?.text ?? "";
  if (draftTranslation.value !== current) {
    emit("inject-translation", draftTranslation.value);
  }
}

// 源文光标位置（UTF-16 下标）：从原文 textarea 的 selectionStart 取，供「在光标处拆句」。
// 记录最后一次已知光标位置；失焦提交后 canSplit 才成立（避免用旧 text 的 offset 切新 text）。
const caret = ref(0);
function trackCaret(e: Event) {
  const el = e.target as HTMLTextAreaElement | null;
  if (el && typeof el.selectionStart === "number") caret.value = el.selectionStart;
}

// 拆句可用性：草稿与句 text 一致（无待提交改动）且光标落在句内真空隙（0 < caret < len）。
const canSplit = computed(() => {
  const text = props.sentence.text;
  return draftText.value === text && caret.value > 0 && caret.value < text.length;
});

function onSplit() {
  if (canSplit.value) emit("split", caret.value);
}
</script>

<template>
  <div class="sentence-editor" :data-sentence-id="sentence.id">
    <div class="se-head">
      <span class="se-id">{{ sentence.id }}</span>
      <div class="se-badges">
        <NTag v-if="st.translated" size="tiny" type="success" :bordered="false">已译</NTag>
        <NTooltip v-if="st.translationStale">
          <template #trigger>
            <NTag size="tiny" type="warning" :bordered="false">译文待复核</NTag>
          </template>
          原文已改，旧译文可能不再匹配。
        </NTooltip>
        <NTooltip v-if="st.tokensStale">
          <template #trigger>
            <NTag size="tiny" :bordered="false">分词失效</NTag>
          </template>
          原文改动后 token 偏移已失效，导出为纯文本（分词待 AI 阶段重建）。
        </NTooltip>
        <NTag v-if="st.reviewNeeded" size="tiny" type="error" :bordered="false">待复核</NTag>
      </div>
    </div>

    <NInput
      v-model:value="draftText"
      type="textarea"
      class="se-source"
      placeholder="原文（留空为草稿待填）"
      :autosize="{ minRows: 1 }"
      @blur="commitText"
      @click="trackCaret"
      @keyup="trackCaret"
    />

    <NInput
      v-model:value="draftTranslation"
      type="textarea"
      class="se-translation"
      placeholder="译文"
      :autosize="{ minRows: 1 }"
      @blur="commitTranslation"
    />

    <div class="se-ops">
      <NButtonGroup size="tiny">
        <NTooltip>
          <template #trigger>
            <NButton
              quaternary
              :disabled="!canSplit"
              title="在原文光标处把本句拆成两句"
              @click="onSplit"
            >
              光标处拆句
            </NButton>
          </template>
          把光标停在原文里要断开的位置（先失焦提交改动），再点此拆句。
        </NTooltip>
        <NButton
          quaternary
          :disabled="isFirst"
          title="从本句起把所在块拆成新块"
          @click="emit('split-block-before')"
        >
          在此拆块
        </NButton>
        <NButton quaternary :disabled="isFirst" title="与上句合并" @click="emit('merge-prev')">
          合并上句
        </NButton>
        <NButton quaternary title="在此句后插入空句" @click="emit('insert-after')">
          插入句
        </NButton>
        <NButton quaternary type="error" title="删除此句" @click="emit('delete')">
          删除
        </NButton>
      </NButtonGroup>
    </div>
  </div>
</template>

<style scoped>
.sentence-editor {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
  border: 1px solid var(--r-border, #30332f);
  border-radius: 8px;
  background: var(--r-panel-bg, #181a19);
}
.se-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.se-id {
  font-family: ui-monospace, monospace;
  font-size: 11px;
  color: var(--r-text-faint, #8f8c84);
}
.se-badges {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-wrap: wrap;
}
.se-source :deep(textarea) {
  font-size: 16px;
  line-height: 1.6;
  color: var(--r-text, #f3f1ea);
}
.se-translation :deep(textarea) {
  font-size: 14px;
  color: var(--r-text-dim, #bebbb1);
}
.se-ops {
  display: flex;
  justify-content: flex-end;
  opacity: 0.5;
  transition: opacity 0.15s ease;
}
.sentence-editor:hover .se-ops {
  opacity: 1;
}
</style>
