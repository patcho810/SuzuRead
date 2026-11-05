<script setup lang="ts">
import { computed, ref, toRaw, watch } from "vue";
import { NPopconfirm } from "naive-ui";
import type { Chapter } from "../../types/srpkg";
import type { EditorState } from "../../types/editor";
import type { ChatContext } from "../../api/ai";
import type { WorkflowTask } from "./model/jobs";
import {
  applyProposal,
  proposalSummary,
  type ProposalEdit,
  type WorkflowKind,
} from "./model/proposals";
import { useEditorialWorkflow } from "./useEditorialWorkflow";
import BookPages from "../book-layout/components/BookPages.vue";

const props = defineProps<{
  projectId: string;
  chapterFile: string;
  chapter: Chapter;
  editor: EditorState;
  context: ChatContext;
  selectedBlockId: string | null;
  accept: (blockId: string, expected: string, edits: ProposalEdit[]) => void;
  flushContent: () => Promise<void>;
  assetUrl: (path: string) => string;
  layoutKey: string;
}>();
const kind = ref<WorkflowKind>("translation");
const instructions = ref("");
const scope = ref<"chapter" | "block">("block");
const previewTask = ref<WorkflowTask | null>(null);
const workflow = useEditorialWorkflow({
  projectId: () => props.projectId,
  chapterFile: () => props.chapterFile,
  chapter: () => props.chapter,
  editor: () => props.editor,
  context: () => props.context,
  accept: props.accept,
  flushContent: props.flushContent,
});
watch(
  () => [props.projectId, props.chapterFile],
  () => {
    previewTask.value = null;
  },
);
const pending = computed(
  () => workflow.job.value?.tasks.filter((task) => task.status === "pending").length ?? 0,
);
const inputCharacters = computed(
  () =>
    workflow.job.value?.tasks
      .filter((task) => task.status === "pending")
      .reduce(
        (sum, task) =>
          sum +
          task.input.sentences.reduce((length, sentence) => length + [...sentence.text].length, 0),
        0,
      ) ?? 0,
);
const preview = computed(() => {
  const task = previewTask.value;
  if (!task) return null;
  try {
    const result = applyProposal(
      props.chapter,
      props.editor,
      task.blockId,
      task.expectedBlock,
      toRaw(task.edits),
    );
    return {
      before: props.chapter.blocks.filter((block) => block.id === task.blockId),
      after: result.chapter.blocks.filter((block) => block.id === task.blockId),
      error: null,
    };
  } catch (cause) {
    return { before: [], after: [], error: String(cause) };
  }
});
const statusName = {
  pending: "待处理",
  running: "正在生成",
  ready: "待预览",
  accepted: "已接受",
  rejected: "已放弃",
  error: "需重试",
};

async function prepare() {
  previewTask.value = null;
  await workflow.prepare(
    kind.value,
    instructions.value,
    scope.value === "block" ? props.selectedBlockId : null,
  );
}
</script>

<template>
  <section class="editorial-workflow">
    <header><strong>AI 编辑工作流</strong><span>逐段生成 · 接受后写入 · 可撤销</span></header>
    <div class="workflow-controls">
      <label
        >任务<select v-model="kind" :disabled="workflow.running.value">
          <option value="translation">翻译未确认内容</option>
          <option value="structure">结构与排版</option>
        </select></label
      >
      <label
        >范围<select v-model="scope" :disabled="workflow.running.value">
          <option value="block" :disabled="!selectedBlockId">当前段落</option>
          <option value="chapter">当前章节</option>
        </select></label
      >
      <label class="instructions"
        >编辑要求<textarea
          v-model="instructions"
          rows="2"
          maxlength="2000"
          :disabled="workflow.running.value"
          placeholder="例如：识别标题，保留正文内容；或指定翻译风格。"
        />
      </label>
      <NPopconfirm v-if="workflow.job.value" @positive-click="prepare"
        ><template #trigger
          ><button
            :disabled="
              workflow.running.value ||
              workflow.loading.value ||
              (scope === 'block' && !selectedBlockId)
            "
          >
            重新准备任务
          </button></template
        >替换本章已有任务记录？已接受的书内修改会保留。</NPopconfirm
      >
      <button
        v-else
        :disabled="workflow.loading.value || (scope === 'block' && !selectedBlockId)"
        @click="prepare"
      >
        准备任务
      </button>
    </div>
    <p v-if="workflow.error.value" role="alert" class="workflow-error">
      {{ workflow.error.value }}
      <button
        v-if="workflow.job.value"
        :disabled="workflow.loading.value || workflow.running.value"
        @click="workflow.saveProgress"
      >
        再次保存
      </button>
    </p>
    <div v-if="workflow.job.value" class="workflow-run">
      <p>
        待处理 {{ pending }} 段，原文约 {{ inputCharacters.toLocaleString() }} 字。按当前 AI
        服务计费；术语、提示和输出也会计入用量。已有人工译文和已确认译文受保护。
      </p>
      <button v-if="workflow.running.value" @click="workflow.stop">取消后续处理</button>
      <button v-else :disabled="!pending || workflow.loading.value" @click="workflow.run">
        开始 / 继续
      </button>
      <span v-if="workflow.running.value" role="status"
        >本段已接收 {{ workflow.receivedCharacters.value }} 字符</span
      >
    </div>
    <div class="workflow-results">
      <div
        v-for="(task, index) in workflow.job.value?.tasks ?? []"
        :key="task.id"
        class="workflow-task"
      >
        <header>
          <strong>{{ index + 1 }} · {{ task.input.sentences[0]?.text.slice(0, 30) }}</strong
          ><span>{{ statusName[task.status] }}</span>
        </header>
        <p v-if="task.error" role="alert">{{ task.error }}</p>
        <ul v-if="task.status === 'ready'">
          <li v-for="(edit, editIndex) in task.edits" :key="editIndex">
            {{ proposalSummary(edit) }}
          </li>
        </ul>
        <p v-if="task.status === 'ready' && !task.edits.length">AI 建议保持当前内容。</p>
        <div v-if="task.status === 'ready'">
          <button :disabled="workflow.running.value" @click="previewTask = task">
            分页对比预览
          </button>
          <button :disabled="workflow.running.value" @click="workflow.accept(task)">
            接受修改
          </button>
          <button :disabled="workflow.running.value" @click="workflow.reject(task)">放弃</button>
        </div>
        <button
          v-if="task.status === 'error' || task.status === 'rejected'"
          :disabled="workflow.running.value"
          @click="workflow.retry(task)"
        >
          按当前内容重试
        </button>
      </div>
    </div>
    <section v-if="preview" class="proposal-preview" aria-label="AI 修改对比">
      <header>
        <strong>接受前预览</strong><button @click="previewTask = null">关闭预览</button>
      </header>
      <p v-if="preview.error" role="alert">{{ preview.error }}</p>
      <div v-else class="preview-pair">
        <div>
          <h3>当前内容</h3>
          <BookPages
            :blocks="preview.before"
            bilingual
            :layout-key="layoutKey"
            :asset-url="assetUrl"
          />
        </div>
        <div>
          <h3>修改提案</h3>
          <BookPages
            :blocks="preview.after"
            bilingual
            :layout-key="layoutKey"
            :asset-url="assetUrl"
          />
        </div>
      </div>
    </section>
  </section>
</template>

<style scoped>
.editorial-workflow {
  padding: 20px;
  font: 14px/1.7 var(--font-ui);
}
header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
}
header span,
p {
  color: var(--r-text-dim);
}
.workflow-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 12px;
  margin-block: 20px;
}
label {
  display: grid;
  gap: 6px;
}
.instructions {
  flex: 1;
  min-width: 240px;
}
input,
select,
textarea,
button {
  font: inherit;
  color: inherit;
  background: var(--r-panel-bg);
  border: 1px solid var(--r-border);
  border-radius: 5px;
  padding: 7px 10px;
}
button {
  cursor: pointer;
  margin-right: 8px;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
.workflow-run {
  padding-block: 12px;
  border-block: 1px solid var(--r-border);
}
.workflow-task {
  padding-block: 16px;
  border-bottom: 1px solid var(--r-border);
}
.workflow-task li {
  white-space: pre-wrap;
  max-height: 180px;
  overflow: auto;
}
.workflow-error {
  color: var(--danger);
}
.proposal-preview {
  margin-top: 20px;
}
.preview-pair {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}
.preview-pair > div {
  height: 620px;
  min-width: 0;
  display: flex;
  flex-direction: column;
  border: 1px solid var(--r-border);
}
h3 {
  font: 600 14px var(--font-ui);
  padding-inline: 16px;
}
.preview-pair :deep(.book-pages) {
  flex: 1;
  height: auto;
}
@media (max-width: 1100px) {
  .preview-pair {
    grid-template-columns: 1fr;
  }
}
</style>
