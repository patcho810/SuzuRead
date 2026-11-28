<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { NButton, NInput, NModal, NProgress, NRadio, NRadioGroup } from "naive-ui";
import type { Chapter } from "../../../types/srpkg";
import { FROM_HERE_LIMIT, planDraft, type DraftPlan, type DraftScope } from "../model/draftPlan";

const props = defineProps<{
  show: boolean;
  chapter: Chapter | null;
  currentSentenceId: string | null;
  brief: string;
  /** Progress of the run (see useAiDraft). */
  run: {
    phase: "idle" | "running" | "done";
    batch: number;
    batches: number;
    filled: number;
    missing: number;
    stopped: boolean;
    error: string | null;
  };
}>();
const emit = defineEmits<{
  (e: "start", plan: DraftPlan): void;
  (e: "stop" | "close"): void;
  (e: "update:brief", value: string): void;
}>();

const scope = ref<DraftScope>("from-here");
const briefDraft = ref("");
watch(
  () => props.show,
  (show) => {
    if (show) briefDraft.value = props.brief;
  },
  { immediate: true },
);

const plans = computed(() =>
  props.show && props.chapter
    ? {
        all: planDraft(props.chapter, "all", null),
        "from-here": planDraft(props.chapter, "from-here", props.currentSentenceId),
      }
    : null,
);
const plan = computed(() => plans.value?.[scope.value] ?? null);
const running = computed(() => props.run.phase === "running");

function start() {
  if (!plan.value?.sentences) return;
  emit("update:brief", briefDraft.value.trim());
  emit("start", plan.value);
}

function close() {
  if (running.value) return;
  if (props.run.phase === "idle") emit("update:brief", briefDraft.value.trim());
  emit("close");
}
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    title="生成译文基稿"
    style="width: min(520px, 92vw)"
    :closable="!running"
    :mask-closable="false"
    :close-on-esc="!running"
    @update:show="!$event && close()"
  >
    <template v-if="run.phase === 'idle'">
      <NRadioGroup v-model:value="scope" class="draft-scope">
        <NRadio value="from-here">
          从当前句往后（最多 {{ FROM_HERE_LIMIT }} 句）
          <span class="draft-count">{{ plans?.["from-here"].sentences ?? 0 }} 句未译</span>
        </NRadio>
        <NRadio value="all">
          本章全部未译的句子
          <span class="draft-count">{{ plans?.all.sentences ?? 0 }} 句未译</span>
        </NRadio>
      </NRadioGroup>

      <p v-if="plan?.sentences" class="draft-cost">
        将发送 <strong>{{ plan.sentences }}</strong> 句、约
        <strong>{{ plan.chars }}</strong> 字原文， 分
        <strong>{{ plan.batches.length }}</strong> 次请求。已有译文的句子不会改动。
      </p>
      <p v-else class="draft-cost">这个范围内没有未译的句子。</p>

      <label class="draft-label" for="draft-brief">本书的翻译要求（可选，每次生成都会附带）</label>
      <NInput
        id="draft-brief"
        v-model:value="briefDraft"
        type="textarea"
        :maxlength="2000"
        :autosize="{ minRows: 2, maxRows: 6 }"
        placeholder="例如：第一人称用“我”；对话口语化；人名保留原文汉字。"
      />
    </template>

    <template v-else>
      <NProgress
        type="line"
        :percentage="run.batches ? Math.round((run.batch / run.batches) * 100) : 0"
        :processing="running"
        :show-indicator="false"
      />
      <p class="draft-status">
        <template v-if="running"
          >正在生成第 {{ Math.min(run.batch + 1, run.batches) }} / {{ run.batches }} 批…</template
        >
        <template v-else-if="run.error">生成中断</template>
        <template v-else-if="run.stopped">已停止</template>
        <template v-else>生成完成</template>
        · 已写入 {{ run.filled }} 句
      </p>
      <p v-if="run.error" class="draft-error">{{ run.error }}</p>
      <p v-if="run.missing" class="draft-note">
        有 {{ run.missing }} 句模型没有给出译文，仍保持未译。
      </p>
      <p v-if="!running && run.filled" class="draft-note">
        写入的译文带有 AI 标记；这次生成可以用 Ctrl+Z 一次撤销。
      </p>
    </template>

    <template #action>
      <div class="draft-actions">
        <template v-if="run.phase === 'idle'">
          <NButton @click="close">取消</NButton>
          <NButton type="primary" :disabled="!plan?.sentences" @click="start">开始生成</NButton>
        </template>
        <NButton v-else-if="running" :disabled="run.stopped" @click="emit('stop')">
          {{ run.stopped ? "正在停止…" : "停止" }}
        </NButton>
        <NButton v-else type="primary" @click="close">完成</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.draft-scope {
  display: grid;
  gap: 8px;
}
.draft-count {
  margin-left: 8px;
  color: var(--text-faint);
  font-size: 12px;
}
.draft-cost {
  margin: 14px 0;
  border-radius: var(--radius-sm);
  padding: 10px 12px;
  color: var(--text-muted);
  background: var(--surface-muted);
  font-size: 13px;
  line-height: 1.6;
}
.draft-cost strong {
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
.draft-label {
  display: block;
  margin-bottom: 6px;
  color: var(--text-muted);
  font-size: 13px;
}
.draft-status {
  margin: 12px 0 0;
  font-size: 14px;
}
.draft-note,
.draft-error {
  margin: 8px 0 0;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}
.draft-error {
  color: var(--danger);
}
.draft-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
