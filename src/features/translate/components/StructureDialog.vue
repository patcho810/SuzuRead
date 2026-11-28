<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { NButton, NModal, NSelect } from "naive-ui";
import type { Chapter } from "../../../types/srpkg";
import { newRequestId } from "../../assistant/model/chatRequest";
import { chapterLines, type ChapterLine, type LineAction } from "../model/lineEdits";
import {
  STRUCTURE_BATCH,
  choiceAllowed,
  choicesToActions,
  detectMarkdown,
  headingCandidates,
  labelledProposals,
  structureRequest,
  type LineChoice,
  type LineProposal,
} from "../model/structureScan";
import { AiTaskCancelled, runAiTask } from "../services/aiTask";

const props = defineProps<{
  show: boolean;
  chapter: Chapter | null;
  sourceLang: string;
  title: string | null;
}>();
const emit = defineEmits<{
  (e: "apply", actions: Map<string, LineAction>): void;
  (e: "close"): void;
}>();

const CHOICES: { value: LineChoice; label: string }[] = [
  { value: "heading", label: "设为标题" },
  { value: "body", label: "保留为正文" },
  { value: "delete", label: "删除" },
  { value: "skip", label: "不处理" },
];

// Everything is scanned once when the dialog opens; the chapter cannot change while it is up.
const lines = ref<ChapterLine[]>([]);
const markdown = ref<LineProposal[]>([]);
const candidates = ref<ChapterLine[]>([]);
const judged = ref<LineProposal[]>([]);
const choices = reactive(new Map<string, LineChoice>());
const ai = reactive({
  phase: "idle" as "idle" | "running" | "done",
  batch: 0,
  batches: 0,
  error: null as string | null,
});
let task: { cancel(): void } | null = null;
let stopped = false;

watch(
  () => props.show,
  (show) => {
    task?.cancel();
    if (!show || !props.chapter) return;
    lines.value = chapterLines(props.chapter);
    markdown.value = detectMarkdown(lines.value);
    candidates.value = headingCandidates(
      lines.value,
      new Set(markdown.value.map((proposal) => proposal.lineId)),
    );
    judged.value = [];
    choices.clear();
    for (const proposal of markdown.value) choices.set(proposal.lineId, proposal.suggestion);
    Object.assign(ai, { phase: "idle", batch: 0, batches: 0, error: null });
  },
  { immediate: true },
);

const proposals = computed(() => [...markdown.value, ...judged.value]);
const requestCount = computed(() => Math.ceil(candidates.value.length / STRUCTURE_BATCH));

function groupLabel(proposal: LineProposal): string {
  switch (proposal.group) {
    case "md-heading":
      return `Markdown 标题记号（${"#".repeat(proposal.level ?? 1)}）`;
    case "md-comment":
      return "HTML 注释（<!-- -->）";
    case "md-quote":
      return "引用记号（>）";
    case "md-inline":
      return "行内记号（** 或 `）";
    case "ai-heading":
      return "AI 判断为标题";
    default:
      return "AI 判断为杂质";
  }
}

const groups = computed(() => {
  const map = new Map<string, LineProposal[]>();
  for (const proposal of proposals.value) {
    const label = groupLabel(proposal);
    if (!map.has(label)) map.set(label, []);
    map.get(label)!.push(proposal);
  }
  return [...map].map(([label, items]) => ({
    label,
    items,
    options: CHOICES.filter((choice) => items.some((item) => choiceAllowed(item, choice.value))),
    // The shared choice, when every line in the group has the same one.
    choice: items.every((item) => choices.get(item.lineId) === choices.get(items[0].lineId))
      ? choices.get(items[0].lineId)
      : undefined,
  }));
});

function setGroup(items: LineProposal[], choice: LineChoice) {
  for (const item of items) if (choiceAllowed(item, choice)) choices.set(item.lineId, choice);
}

const actions = computed(() => choicesToActions(proposals.value, choices));
const summary = computed(() => {
  const count = { heading: 0, text: 0, delete: 0 };
  for (const action of actions.value.values()) count[action.kind] += 1;
  return [
    count.heading && `设为标题 ${count.heading} 行`,
    count.text && `清理记号 ${count.text} 行`,
    count.delete && `删除 ${count.delete} 行`,
  ]
    .filter(Boolean)
    .join(" · ");
});

async function judge() {
  stopped = false;
  Object.assign(ai, { phase: "running", batch: 0, batches: requestCount.value, error: null });
  try {
    for (let start = 0; start < candidates.value.length && !stopped; start += STRUCTURE_BATCH) {
      const batch = candidates.value.slice(start, start + STRUCTURE_BATCH);
      const running = runAiTask(
        structureRequest(lines.value, batch, {
          requestId: newRequestId(),
          sourceLang: props.sourceLang,
          title: props.title,
        }),
      );
      task = running;
      const found = labelledProposals(batch, await running.promise);
      for (const proposal of found) choices.set(proposal.lineId, proposal.suggestion);
      judged.value = [...judged.value, ...found];
      ai.batch += 1;
    }
  } catch (cause) {
    if (!(cause instanceof AiTaskCancelled))
      ai.error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    task = null;
    ai.phase = "done";
  }
}

function stop() {
  stopped = true;
  task?.cancel();
}

function close() {
  stop();
  emit("close");
}
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    title="整理结构"
    style="width: min(720px, 94vw)"
    :mask-closable="false"
    @update:show="!$event && close()"
  >
    <div class="structure">
      <p v-if="!proposals.length && !candidates.length" class="structure-empty">
        没有发现需要整理的内容。
      </p>

      <section v-if="candidates.length" class="structure-ai">
        <template v-if="ai.phase === 'idle'">
          <p>
            有 <strong>{{ candidates.length }}</strong> 个单独成段的短行，可能是标题、题词、人名或
            杂质，规则分不出来。让 AI 判断需要
            {{ requestCount }} 次请求，只发送这些行和它们的前后一行。
          </p>
          <NButton size="small" @click="judge">让 AI 判断</NButton>
        </template>
        <template v-else-if="ai.phase === 'running'">
          <p>正在判断第 {{ Math.min(ai.batch + 1, ai.batches) }} / {{ ai.batches }} 批…</p>
          <NButton size="small" @click="stop">停止</NButton>
        </template>
        <template v-else>
          <p v-if="ai.error" class="structure-error">AI 判断中断：{{ ai.error }}</p>
          <p v-else>
            AI 在 {{ candidates.length }} 个短行里标出
            {{ judged.length }} 行，其余视为正文。结果列在下面， 应用前可以逐行修改。
          </p>
          <NButton v-if="ai.error" size="small" @click="judge">重试</NButton>
        </template>
      </section>

      <details v-for="group in groups" :key="group.label" class="structure-group" open>
        <summary>
          <span class="structure-group__label">{{ group.label }}</span>
          <span class="structure-group__count">{{ group.items.length }} 行</span>
          <NSelect
            class="structure-select structure-select--group"
            size="tiny"
            :value="group.choice ?? null"
            :options="
              group.options.map((option) => ({
                value: option.value,
                label: `全部${option.label}`,
              }))
            "
            placeholder="分别设置"
            :consistent-menu-width="false"
            :aria-label="`${group.label}：全部设为`"
            @click.stop.prevent
            @update:value="setGroup(group.items, $event)"
          />
        </summary>
        <ul>
          <li v-for="item in group.items" :key="item.lineId">
            <span
              class="structure-line"
              :class="{ 'structure-line--off': choices.get(item.lineId) === 'delete' }"
              :title="item.cleaned !== item.text ? `原文：${item.text}` : undefined"
              >{{ item.cleaned || item.text }}</span
            >
            <NSelect
              class="structure-select"
              size="tiny"
              :value="choices.get(item.lineId)"
              :options="CHOICES.filter((option) => choiceAllowed(item, option.value))"
              :consistent-menu-width="false"
              :aria-label="`处理方式：${item.text.slice(0, 20)}`"
              @update:value="choices.set(item.lineId, $event)"
            />
          </li>
        </ul>
      </details>
    </div>

    <template #action>
      <div class="structure-actions">
        <span class="structure-summary">{{ summary || "没有要应用的修改" }}</span>
        <NButton @click="close">取消</NButton>
        <NButton
          type="primary"
          :disabled="!actions.size || ai.phase === 'running'"
          @click="emit('apply', actions)"
          >应用</NButton
        >
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.structure {
  max-height: 62vh;
  overflow: auto;
  display: grid;
  gap: 12px;
}
.structure-empty {
  margin: 24px 0;
  color: var(--text-muted);
  text-align: center;
}
.structure-ai {
  display: flex;
  align-items: center;
  gap: 16px;
  border-radius: var(--radius-sm);
  padding: 10px 12px;
  background: var(--surface-muted);
  font-size: 13px;
  line-height: 1.6;
}
.structure-ai p {
  flex: 1;
  margin: 0;
  color: var(--text-muted);
}
.structure-ai strong {
  color: var(--text);
}
.structure-error {
  color: var(--danger) !important;
}
.structure-group {
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
.structure-group summary {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  cursor: pointer;
  font-size: 13px;
}
.structure-group__label {
  font-weight: 600;
}
.structure-group__count {
  flex: 1;
  color: var(--text-faint);
  font-size: 12px;
}
.structure-group ul {
  max-height: 240px;
  overflow: auto;
  margin: 0;
  border-top: 1px solid var(--border);
  padding: 4px 12px;
  list-style: none;
}
.structure-group li {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 3px 0;
}
.structure-line {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-family: var(--font-reader);
  font-size: 14px;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.structure-line--off {
  color: var(--text-faint);
  text-decoration: line-through;
}
.structure-select {
  flex-shrink: 0;
  width: 116px;
}
.structure-select--group {
  width: 148px;
}
.structure-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}
.structure-summary {
  flex: 1;
  color: var(--text-muted);
  font-size: 13px;
}
</style>
