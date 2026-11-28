<script setup lang="ts">
import { computed, ref, toRaw } from "vue";
import { ArrowDown, ArrowUp, Plus } from "@lucide/vue";
import { NButton, NCheckbox, NInput, NPopconfirm, useMessage } from "naive-ui";
import {
  deleteGlossaryCollection,
  linkBookGlossaries,
  saveGlossaryCollection,
  type GlossaryCollection,
} from "../../api/glossaries";
import { useGlossaries, notifyGlossariesChanged } from "./useGlossaries";

const props = defineProps<{ libraryId: string }>();
const message = useMessage();
const workspace = useGlossaries(computed(() => props.libraryId));
const draft = ref<GlossaryCollection | null>(null);
const busy = ref(false);
const query = ref("");
// One list: linked glossaries first, in priority order, then the rest.
const rows = computed(() => {
  const { collections, linkedIds } = workspace.data.value;
  const linked = linkedIds.flatMap((id) => collections.find((item) => item.id === id) ?? []);
  return [
    ...linked.map((collection, index) => ({ collection, rank: index, last: linked.length - 1 })),
    ...collections
      .filter((item) => !linkedIds.includes(item.id))
      .map((collection) => ({ collection, rank: -1, last: -1 })),
  ];
});
const filteredEntries = computed(
  () =>
    draft.value?.entries.filter((entry) =>
      `${entry.term} ${entry.gloss} ${entry.reading ?? ""}`
        .toLowerCase()
        .includes(query.value.toLowerCase()),
    ) ?? [],
);

async function mutate(operation: () => Promise<unknown>) {
  if (busy.value) return;
  busy.value = true;
  try {
    await operation();
    await workspace.reload();
    notifyGlossariesChanged();
  } catch (cause) {
    message.error(String(cause));
  } finally {
    busy.value = false;
  }
}
function startEditing(collection?: GlossaryCollection) {
  draft.value = collection
    ? structuredClone(toRaw(collection))
    : { id: "", name: "", entries: [], revision: 0 };
  query.value = "";
}
function addEntry() {
  draft.value?.entries.unshift({
    id: crypto.randomUUID(),
    term: "",
    gloss: "",
    reading: null,
    note: null,
  });
  query.value = "";
}
async function save() {
  const collection = draft.value;
  if (!collection) return;
  await mutate(async () => {
    await saveGlossaryCollection(structuredClone(toRaw(collection)));
    draft.value = null;
  });
}
function link(id: string, enabled: boolean) {
  const ids = workspace.data.value.linkedIds.filter((item) => item !== id);
  if (enabled) ids.push(id);
  void mutate(() => linkBookGlossaries(props.libraryId, ids));
}
function move(index: number, direction: number) {
  const ids = [...workspace.data.value.linkedIds];
  [ids[index], ids[index + direction]] = [ids[index + direction], ids[index]];
  void mutate(() => linkBookGlossaries(props.libraryId, ids));
}
</script>

<template>
  <aside class="glossary-manager">
    <p v-if="workspace.error.value" class="gm-error" role="alert">
      {{ workspace.error.value }}
      <NButton text type="primary" @click="workspace.reload">重试</NButton>
    </p>

    <template v-if="draft">
      <label class="gm-field">
        <span>名称</span>
        <NInput
          v-model:value="draft.name"
          :maxlength="120"
          :disabled="busy"
          placeholder="术语表名称"
        />
      </label>
      <div class="gm-toolbar">
        <NInput v-model:value="query" size="small" clearable placeholder="筛选：原文、译名或读音" />
        <NButton size="small" :disabled="busy" @click="addEntry">
          <template #icon><Plus :size="15" /></template>
          添加词条
        </NButton>
      </div>
      <p v-if="!draft.entries.length" class="gm-empty">还没有词条。</p>
      <fieldset v-for="entry in filteredEntries" :key="entry.id" class="gm-entry" :disabled="busy">
        <div class="gm-entry__pair">
          <NInput v-model:value="entry.term" size="small" :maxlength="200" placeholder="原文" />
          <NInput v-model:value="entry.gloss" size="small" :maxlength="2000" placeholder="译名" />
        </div>
        <NInput
          v-model:value="entry.reading"
          size="small"
          :maxlength="200"
          placeholder="读音（可选）"
        />
        <NInput
          v-model:value="entry.note"
          size="small"
          type="textarea"
          :autosize="{ minRows: 1, maxRows: 4 }"
          :maxlength="2000"
          placeholder="备注（可选）"
        />
        <NButton
          text
          size="tiny"
          class="gm-entry__remove"
          @click="draft.entries = draft.entries.filter((item) => item.id !== entry.id)"
        >
          移除此词条
        </NButton>
      </fieldset>
      <footer class="gm-footer">
        <NButton :disabled="busy" @click="draft = null">放弃修改</NButton>
        <NButton type="primary" :disabled="busy || !draft.name.trim()" @click="save">
          保存术语表
        </NButton>
      </footer>
    </template>

    <template v-else>
      <header class="gm-head">
        <p>勾选后作为这本书的 AI 参考，可供多本书共用。排在前面的优先。</p>
        <NButton size="small" :disabled="busy" @click="startEditing()">
          <template #icon><Plus :size="15" /></template>
          新建
        </NButton>
      </header>

      <ul v-if="rows.length" class="gm-list">
        <li v-for="row in rows" :key="row.collection.id" :class="{ 'gm-row--off': row.rank < 0 }">
          <NCheckbox
            :checked="row.rank >= 0"
            :disabled="busy"
            :aria-label="`关联 ${row.collection.name}`"
            @update:checked="link(row.collection.id, $event)"
          />
          <div class="gm-row__text">
            <strong>{{ row.collection.name }}</strong>
            <small>{{ row.collection.entries.length }} 个词条</small>
          </div>
          <template v-if="row.rank >= 0 && row.last > 0">
            <NButton
              quaternary
              circle
              size="tiny"
              :disabled="busy || row.rank === 0"
              aria-label="提高优先级"
              title="提高优先级"
              @click="move(row.rank, -1)"
            >
              <template #icon><ArrowUp :size="14" /></template>
            </NButton>
            <NButton
              quaternary
              circle
              size="tiny"
              :disabled="busy || row.rank === row.last"
              aria-label="降低优先级"
              title="降低优先级"
              @click="move(row.rank, 1)"
            >
              <template #icon><ArrowDown :size="14" /></template>
            </NButton>
          </template>
          <NButton text size="small" :disabled="busy" @click="startEditing(row.collection)">
            编辑
          </NButton>
          <NPopconfirm
            @positive-click="
              mutate(() => deleteGlossaryCollection(row.collection.id, row.collection.revision))
            "
          >
            <template #trigger>
              <NButton text size="small" :disabled="busy">删除</NButton>
            </template>
            删除此术语表及其与所有作品的关联？
          </NPopconfirm>
        </li>
      </ul>
      <p v-else-if="!workspace.loading.value" class="gm-empty">
        还没有术语表。新建后勾选即可关联到当前作品。
      </p>

      <details v-if="workspace.resolved.value.conflicts.length" class="gm-conflicts" open>
        <summary>{{ workspace.resolved.value.conflicts.length }} 个术语存在不同定义</summary>
        <div
          v-for="conflict in workspace.resolved.value.conflicts"
          :key="conflict.term"
          class="gm-conflict"
        >
          <strong>{{ conflict.term }}</strong>
          <p>采用 {{ conflict.chosen.collectionName }}：{{ conflict.chosen.entry.gloss }}</p>
          <p v-for="alternative in conflict.alternatives" :key="alternative.collectionId">
            {{ alternative.collectionName }}：{{ alternative.entry.gloss }}
          </p>
        </div>
      </details>
    </template>
  </aside>
</template>

<style scoped>
/* Used both inside the reader drawer (teleported, global tokens only) and in the
   translate side panel (reading palette), hence the fallbacks. */
.glossary-manager {
  --gm-text: var(--r-text, var(--text));
  --gm-dim: var(--r-text-dim, var(--text-muted));
  --gm-border: var(--r-border, var(--border));
  overflow: auto;
  color: var(--gm-text);
  font: 13px/1.6 var(--font-ui);
}
.gm-head {
  display: flex;
  align-items: center;
  gap: 12px;
}
.gm-head p {
  flex: 1;
  margin: 0;
  color: var(--gm-dim);
  font-size: 12px;
}
.gm-error {
  margin: 0 0 12px;
  color: var(--danger);
}
.gm-empty {
  margin: 28px 0;
  color: var(--gm-dim);
  text-align: center;
}
.gm-list {
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}
.gm-list li {
  display: flex;
  align-items: center;
  gap: 8px;
  border-top: 1px solid var(--gm-border);
  padding: 10px 0;
}
.gm-row__text {
  flex: 1;
  min-width: 0;
  display: grid;
}
.gm-row__text strong {
  overflow: hidden;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.gm-row__text small {
  color: var(--gm-dim);
  font-size: 12px;
}
.gm-row--off .gm-row__text strong {
  color: var(--gm-dim);
  font-weight: 500;
}
.gm-field {
  display: grid;
  gap: 6px;
  color: var(--gm-dim);
}
.gm-toolbar {
  display: flex;
  gap: 8px;
  margin: 12px 0 4px;
}
.gm-entry {
  display: grid;
  gap: 6px;
  margin: 0;
  border: 0;
  border-top: 1px solid var(--gm-border);
  padding: 12px 0;
}
.gm-entry__pair {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
}
.gm-entry__remove {
  justify-self: end;
  color: var(--gm-dim);
}
.gm-footer {
  position: sticky;
  bottom: 0;
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  border-top: 1px solid var(--gm-border);
  padding: 12px 0 0;
  background: inherit;
}
.gm-conflicts {
  margin-top: 16px;
  color: var(--gm-dim);
}
.gm-conflicts summary {
  color: var(--danger);
  cursor: pointer;
}
.gm-conflict {
  border-top: 1px solid var(--gm-border);
  padding: 8px 0;
}
.gm-conflict strong {
  color: var(--gm-text);
}
.gm-conflict p {
  margin: 0;
}
</style>
