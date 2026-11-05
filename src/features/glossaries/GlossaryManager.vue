<script setup lang="ts">
import { computed, ref, toRaw } from "vue";
import { NPopconfirm, useMessage } from "naive-ui";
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
const linked = computed(() =>
  workspace.data.value.linkedIds
    .map((id) => workspace.data.value.collections.find((item) => item.id === id)!)
    .filter(Boolean),
);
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
    <header>
      <strong>独立术语表</strong
      ><button v-if="!draft" :disabled="busy" @click="startEditing()">新建</button>
    </header>
    <p>可供多个作品使用，仅作为 AI 参考。排在前面的术语表优先。</p>
    <p v-if="workspace.error.value" role="alert">
      {{ workspace.error.value }}<button @click="workspace.reload">重试</button>
    </p>
    <template v-if="draft">
      <label>名称<input v-model="draft.name" maxlength="120" :disabled="busy" /></label>
      <label>筛选词条<input v-model="query" placeholder="原文、译名或读音" /></label>
      <button :disabled="busy" @click="addEntry">添加词条</button>
      <fieldset v-for="entry in filteredEntries" :key="entry.id" :disabled="busy">
        <label>原文<input v-model="entry.term" maxlength="200" /></label>
        <label>译名<input v-model="entry.gloss" maxlength="2000" /></label>
        <label>读音<input v-model="entry.reading" maxlength="200" /></label>
        <label>备注<textarea v-model="entry.note" rows="2" maxlength="2000" /></label>
        <button @click="draft.entries = draft.entries.filter((item) => item.id !== entry.id)">
          移除此词条
        </button>
      </fieldset>
      <footer>
        <button :disabled="busy" @click="save">保存术语表</button
        ><button :disabled="busy" @click="draft = null">放弃修改</button>
      </footer>
    </template>
    <template v-else>
      <ol v-if="linked.length" aria-label="关联优先级">
        <li v-for="(collection, index) in linked" :key="collection.id">
          <span>{{ collection.name }}</span>
          <button :disabled="busy || index === 0" aria-label="提高优先级" @click="move(index, -1)">
            ↑
          </button>
          <button
            :disabled="busy || index === linked.length - 1"
            aria-label="降低优先级"
            @click="move(index, 1)"
          >
            ↓
          </button>
        </li>
      </ol>
      <div
        v-for="collection in workspace.data.value.collections"
        :key="collection.id"
        class="collection"
      >
        <label class="check"
          ><input
            type="checkbox"
            :disabled="busy"
            :checked="workspace.data.value.linkedIds.includes(collection.id)"
            @change="link(collection.id, ($event.target as HTMLInputElement).checked)"
          />{{ collection.name }}</label
        >
        <small>{{ collection.entries.length }} 个词条</small>
        <div>
          <button :disabled="busy" @click="startEditing(collection)">编辑</button
          ><NPopconfirm
            @positive-click="
              mutate(() => deleteGlossaryCollection(collection.id, collection.revision))
            "
            ><template #trigger><button :disabled="busy">删除</button></template
            >删除此术语表及其与所有作品的关联？</NPopconfirm
          >
        </div>
      </div>
      <p v-if="!workspace.loading.value && !workspace.data.value.collections.length">
        还没有术语表。新建后勾选即可关联到当前作品。
      </p>
      <details v-if="workspace.resolved.value.conflicts.length" open>
        <summary>{{ workspace.resolved.value.conflicts.length }} 个术语存在不同定义</summary>
        <div
          v-for="conflict in workspace.resolved.value.conflicts"
          :key="conflict.term"
          class="conflict"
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
.glossary-manager {
  padding: 16px;
  overflow: auto;
  background: var(--r-panel-bg);
  color: var(--r-text);
  font: 13px/1.6 var(--font-ui);
}
header,
footer,
li {
  display: flex;
  align-items: center;
  gap: 8px;
}
header {
  justify-content: space-between;
}
li span {
  flex: 1;
}
ol {
  padding: 0;
  list-style-position: inside;
}
label {
  display: grid;
  gap: 4px;
  margin-bottom: 8px;
}
label.check {
  display: flex;
  align-items: center;
  gap: 8px;
}
input,
textarea,
button {
  font: inherit;
  color: inherit;
  background: transparent;
  border: 1px solid var(--r-border);
  border-radius: 4px;
  padding: 6px;
  min-width: 0;
}
button {
  cursor: pointer;
  margin-right: 5px;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
p,
small {
  color: var(--r-text-dim);
}
fieldset {
  border: 0;
  padding: 12px 0;
  margin: 0;
}
.collection,
.conflict,
fieldset {
  border-bottom: 1px solid var(--r-border);
  padding-block: 12px;
}
footer {
  position: sticky;
  bottom: 0;
  padding-block: 12px;
  background: var(--r-panel-bg);
}
</style>
