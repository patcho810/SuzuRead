<script setup lang="ts">
import { computed, h, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { BookOpenText, ChevronDown, Plus, Search, Upload } from "@lucide/vue";
import { NDropdown, NEmpty, NInput, NSkeleton, useDialog, useMessage } from "naive-ui";
import type { DropdownOption } from "naive-ui";
import { deletePackage } from "../../api/package";
import {
  listBooks,
  exportBookText,
  prepareBookImport,
  cancelBookImport,
  type ImportPreview,
  type BookRecord,
} from "../../api/books";
import { backupBook, restoreBookBackup } from "../../api/backup";
import ImportBookDialog from "./components/ImportBookDialog.vue";
import BookCard from "./components/BookCard.vue";
import { useAppCommandsStore } from "../../stores/appCommands";

const router = useRouter();
const message = useMessage();
const dialog = useDialog();
const commands = useAppCommandsStore();
const books = ref<BookRecord[]>([]);
const loading = ref(true);
const importing = ref(false);
const preview = ref<ImportPreview | null>(null);
const search = ref("");
const menu = ref<{ book: BookRecord; x: number; y: number } | null>(null);
let disposed = false;

/** Books arrive most-recently-opened first from the backend. */
const filtered = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return books.value;
  return books.value.filter((book) =>
    [book.title, ...book.authors].some((value) => value.toLocaleLowerCase().includes(query)),
  );
});

async function refresh() {
  try {
    books.value = await listBooks();
  } catch (error) {
    message.error(`加载书架失败：${String(error)}`);
  } finally {
    loading.value = false;
  }
}

/** Runs a menu action, reporting failures; the action returns a success message or null. */
async function run(action: () => Promise<string | null>) {
  try {
    const done = await action();
    if (done) message.success(done);
  } catch (error) {
    message.error(String(error));
  }
}

async function onImport() {
  if (importing.value || preview.value) return;
  importing.value = true;
  try {
    const result = await prepareBookImport();
    if (result && disposed) await cancelBookImport(result.importId);
    else preview.value = result;
  } catch (error) {
    message.error(`导入失败：${String(error)}`);
  } finally {
    importing.value = false;
  }
}

function closeImport() {
  const id = preview.value?.importId;
  preview.value = null;
  if (id) void cancelBookImport(id).catch((error) => message.error(String(error)));
}

function imported(book: BookRecord, existed: boolean) {
  preview.value = null;
  if (existed) message.info(`《${book.title}》已在书架中，保留原有设置与修订`);
  else message.success(`已导入《${book.title}》`);
  void refresh();
}

const importOptions: DropdownOption[] = [{ key: "restore", label: "从备份恢复…" }];
function onImportOption() {
  void run(async () => {
    const restored = await restoreBookBackup();
    if (!restored) return null;
    await refresh();
    return `已恢复为新副本《${restored.title}》`;
  });
}

const menuOptions = computed<DropdownOption[]>(() => {
  const book = menu.value?.book;
  if (!book) return [];
  return [
    { key: "read", label: "阅读" },
    { key: "edit", label: "编辑译文", disabled: !book.projectId },
    { type: "divider", key: "d1" },
    {
      key: "export",
      label: "导出",
      children: [
        { key: "export-txt", label: "TXT · 原文" },
        { key: "export-txt-bilingual", label: "TXT · 双语" },
        { key: "export-md-bilingual", label: "Markdown · 双语" },
      ],
    },
    { key: "backup", label: "备份…" },
    { type: "divider", key: "d2" },
    {
      key: "remove",
      label: () => h("span", { style: "color: var(--danger)" }, "从书架移除"),
    },
  ];
});

function openMenu(book: BookRecord, x: number, y: number) {
  menu.value = { book, x, y };
}

function onMenuSelect(key: string) {
  const book = menu.value?.book;
  menu.value = null;
  if (!book) return;
  if (key === "read") void router.push({ name: "reader", params: { libraryId: book.library_id } });
  else if (key === "edit" && book.projectId)
    void router.push({ name: "translate", params: { projectId: book.projectId } });
  else if (key.startsWith("export-"))
    void run(async () =>
      (await exportBookText(
        book.bookId,
        key.includes("md") ? "markdown" : "txt",
        key.endsWith("bilingual"),
      ))
        ? "已导出"
        : null,
    );
  else if (key === "backup")
    void run(async () =>
      (await backupBook(book.library_id)) ? "备份已保存（含编辑状态、阅读位置与关联术语表）" : null,
    );
  else if (key === "remove") confirmRemove(book);
}

function confirmRemove(book: BookRecord) {
  dialog.warning({
    title: "从书架移除",
    content: `确定移除《${book.title}》？阅读进度和编辑内容会一并删除，建议先备份。`,
    positiveText: "移除",
    negativeText: "取消",
    onPositiveClick: () =>
      run(async () => {
        await deletePackage(book.library_id);
        await refresh();
        return `已移除《${book.title}》`;
      }),
  });
}

watch(
  () => commands.pending,
  (command) => {
    if (command?.type !== "import-books") return;
    commands.consume(command.id);
    void onImport();
  },
  { immediate: true },
);

onMounted(refresh);
onBeforeUnmount(() => {
  disposed = true;
  const id = preview.value?.importId;
  if (id) void cancelBookImport(id).catch(() => {});
});
</script>

<template>
  <div class="library-view route-view">
    <header class="library-head">
      <h1 class="view-title">书架</h1>
      <NInput
        v-if="books.length"
        v-model:value="search"
        clearable
        class="library-search"
        placeholder="搜索书名或作者"
        aria-label="搜索书架"
      >
        <template #prefix><Search :size="15" class="search-icon" /></template>
      </NInput>
      <div class="import-split">
        <button
          class="surface-button surface-button--primary"
          type="button"
          :disabled="importing"
          @click="onImport"
        >
          <Upload :size="15" />
          <span>{{ importing ? "正在导入…" : "导入书籍" }}</span>
        </button>
        <NDropdown
          trigger="click"
          placement="bottom-end"
          :options="importOptions"
          @select="onImportOption"
        >
          <button
            class="surface-button surface-button--primary import-split__more"
            type="button"
            aria-label="更多导入方式"
          >
            <ChevronDown :size="15" />
          </button>
        </NDropdown>
      </div>
    </header>

    <div v-if="loading" class="book-grid" aria-label="正在加载书架">
      <NSkeleton v-for="index in 6" :key="index" class="book-skeleton" />
    </div>

    <section v-else-if="books.length === 0" class="empty-library">
      <BookOpenText :size="32" class="empty-library__icon" />
      <h2>书架还是空的</h2>
      <p>导入 TXT 或 .srpkg，在同一本书里阅读、查词和翻译。</p>
      <button class="surface-button surface-button--primary" type="button" @click="onImport">
        <Plus :size="15" /><span>导入第一本书</span>
      </button>
    </section>

    <NEmpty v-else-if="filtered.length === 0" description="没有找到匹配的书" class="search-empty" />

    <div v-else class="book-grid">
      <BookCard
        v-for="(book, index) in filtered"
        :key="book.library_id"
        :book="book"
        :tone="index"
        @open="router.push({ name: 'reader', params: { libraryId: book.library_id } })"
        @menu="(x, y) => openMenu(book, x, y)"
      />
    </div>

    <NDropdown
      trigger="manual"
      placement="bottom-start"
      :show="menu !== null"
      :x="menu?.x ?? 0"
      :y="menu?.y ?? 0"
      :options="menuOptions"
      @select="onMenuSelect"
      @clickoutside="menu = null"
    />
    <ImportBookDialog v-if="preview" :preview="preview" @close="closeImport" @imported="imported" />
  </div>
</template>

<style scoped>
.library-head {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 32px;
}

.library-head .view-title {
  flex: 1;
}

.library-search {
  width: 240px;
}

.search-icon {
  color: var(--text-faint);
}

.import-split {
  display: flex;
}

.import-split > .surface-button {
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}

.import-split__more {
  padding: 0 8px;
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
  border-left-color: color-mix(in srgb, var(--on-accent) 30%, var(--accent));
}

.book-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 32px 28px;
}

.book-skeleton {
  aspect-ratio: 0.7;
  height: auto;
  border-radius: var(--radius-sm);
}

.empty-library {
  max-width: 380px;
  margin: 80px auto 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}

.empty-library__icon {
  color: var(--accent);
  margin-bottom: 16px;
}

.empty-library h2 {
  margin: 0 0 8px;
  color: var(--text);
  font-size: 17px;
  font-weight: 650;
}

.empty-library p {
  margin: 0 0 22px;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.search-empty {
  padding: 80px 0;
}

@media (max-width: 760px) {
  .library-search {
    width: 160px;
  }
  .book-grid {
    grid-template-columns: repeat(auto-fill, minmax(124px, 1fr));
    gap: 24px 16px;
  }
}
</style>
