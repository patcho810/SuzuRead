<script setup lang="ts">
import { BookOpen, Clock3, Settings, X } from "@lucide/vue";
import type {
  DictionaryHistoryItem,
  DictionaryLookupState,
} from "../composables/useDictionaryLookup";

defineProps<{
  state: DictionaryLookupState;
  history: DictionaryHistoryItem[];
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "settings"): void;
  (e: "restore", item: DictionaryHistoryItem): void;
}>();

const languageNames: Record<string, string> = {
  eng: "英语",
  dut: "荷兰语",
  fre: "法语",
  ger: "德语",
  hun: "匈牙利语",
  rus: "俄语",
  slv: "斯洛文尼亚语",
  spa: "西班牙语",
  swe: "瑞典语",
};
</script>

<template>
  <section class="dictionary-panel">
    <header class="dictionary-head">
      <div>
        <strong>离线词典</strong>
        <span>JMdict 释义</span>
      </div>
      <button type="button" aria-label="关闭词典面板" @click="emit('close')">
        <X :size="16" />
      </button>
    </header>

    <div class="dictionary-body">
      <div v-if="state.status === 'idle'" class="dictionary-state">
        <BookOpen :size="22" />
        <strong>点击正文中的词语</strong>
        <span>这里会显示读音、原形和离线释义。</span>
      </div>

      <div v-else-if="state.status === 'loading'" class="lookup-loading" aria-label="正在查词">
        <div class="skeleton skeleton--title" />
        <div class="skeleton" />
        <div class="skeleton skeleton--short" />
      </div>

      <div v-else-if="state.status === 'missing_dictionary'" class="dictionary-state">
        <BookOpen :size="22" />
        <strong>尚未安装释义词典</strong>
        <span>安装 JMdict 后即可离线查询词义。</span>
        <button class="settings-button" type="button" @click="emit('settings')">
          <Settings :size="15" />
          打开语言资源
        </button>
      </div>

      <div v-else-if="state.status === 'unsupported_language'" class="dictionary-state">
        <strong>暂不支持这种语言</strong>
        <span>首版离线查词仅支持日语。</span>
      </div>

      <div v-else-if="state.status === 'not_found'" class="dictionary-state">
        <strong>JMdict 未收录</strong>
        <span>可以尝试查询原形，或在 AI 面板中询问上下文含义。</span>
      </div>

      <div v-else-if="state.status === 'error'" class="dictionary-state dictionary-state--error">
        <strong>词典查询失败</strong>
        <span>{{ state.error }}</span>
      </div>

      <div v-else class="lookup-result">
        <div class="term-line">
          <div>
            <strong>{{ state.token?.surface }}</strong>
            <span v-if="state.token?.phonetic">{{ state.token.phonetic }}</span>
          </div>
          <small v-if="state.token?.pos">{{ state.token.pos }}</small>
        </div>
        <p v-if="state.token?.lemma && state.token.lemma !== state.token.surface" class="lemma">
          原形 {{ state.token.lemma }}
        </p>

        <article v-for="entry in state.entries" :key="entry.sequence" class="entry">
          <header>
            <div>
              <strong>{{ entry.headwords.join("・") }}</strong>
              <span>{{ entry.readings.join("・") }}</span>
            </div>
            <em v-if="entry.common">常用</em>
          </header>
          <ol class="sense-list">
            <li v-for="(sense, index) in entry.senses" :key="`${entry.sequence}-${index}`">
              <div v-if="sense.pos.length" class="sense-pos">{{ sense.pos.join(" / ") }}</div>
              <p v-for="gloss in sense.glosses" :key="`${gloss.language}-${gloss.text}`">
                {{ gloss.text }}
                <small>{{ languageNames[gloss.language] ?? gloss.language }}</small>
              </p>
            </li>
          </ol>
        </article>
      </div>
    </div>

    <footer v-if="history.length" class="dictionary-history">
      <div class="history-title"><Clock3 :size="13" />最近查询</div>
      <div class="history-strip">
        <button
          v-for="item in history.slice(0, 8)"
          :key="item.id"
          type="button"
          @click="emit('restore', item)"
        >
          <strong>{{ item.term }}</strong>
          <span>{{ item.summary }}</span>
        </button>
      </div>
    </footer>
  </section>
</template>

<style scoped>
.dictionary-panel {
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.dictionary-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 18px 12px;
}

.dictionary-head > div {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.dictionary-head strong {
  color: var(--r-text, #f3f1ea);
  font-size: 14px;
}

.dictionary-head span {
  color: var(--r-text-faint, #8f8c84);
  font-size: 11px;
}

.dictionary-head button {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 8px;
  color: var(--r-text-faint, #8f8c84);
  background: transparent;
  cursor: pointer;
}

.dictionary-head button:hover,
.dictionary-head button:focus-visible {
  border-color: var(--r-border, #30332f);
  color: var(--r-text, #f3f1ea);
  outline: none;
}

.dictionary-body {
  flex: 1;
  min-height: 0;
  padding: 0 18px 16px;
  overflow: auto;
}

.dictionary-state {
  min-height: 150px;
  display: grid;
  place-items: center;
  align-content: center;
  gap: 8px;
  color: var(--r-text-faint, #8f8c84);
  text-align: center;
}

.dictionary-state strong {
  color: var(--r-text, #f3f1ea);
}

.dictionary-state span {
  max-width: 28ch;
  font-size: 12px;
  line-height: 1.55;
}

.dictionary-state--error span {
  color: #d98f8f;
}

.settings-button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin-top: 4px;
  border: 1px solid color-mix(in srgb, var(--r-accent, #8577e8) 65%, transparent);
  border-radius: 8px;
  padding: 8px 11px;
  color: var(--r-text, #f3f1ea);
  background: color-mix(in srgb, var(--r-accent, #8577e8) 24%, transparent);
  cursor: pointer;
}

.lookup-loading {
  display: grid;
  gap: 10px;
  padding-top: 12px;
}

.skeleton {
  height: 12px;
  border-radius: 6px;
  background: color-mix(in srgb, var(--r-text-faint, #8f8c84) 25%, transparent);
  animation: pulse 1.4s ease-in-out infinite;
}

.skeleton--title { width: 52%; height: 24px; }
.skeleton--short { width: 72%; }

@keyframes pulse {
  50% { opacity: 0.45; }
}

.term-line,
.entry header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.term-line > div,
.entry header > div {
  min-width: 0;
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px;
}

.term-line strong {
  color: var(--r-text-strong, #f1efe7);
  font-size: 25px;
}

.term-line span,
.entry header span {
  color: var(--r-accent, #8577e8);
  font-size: 13px;
}

.term-line small,
.entry em {
  border-radius: 6px;
  padding: 3px 6px;
  color: var(--r-chip-text, #dcd6ff);
  background: var(--r-chip-bg, #39248b);
  font-size: 11px;
  font-style: normal;
}

.lemma {
  margin: 3px 0 14px;
  color: var(--r-text-faint, #8f8c84);
  font-size: 12px;
}

.entry {
  padding: 13px 0;
  border-top: 1px solid var(--r-border, #30332f);
}

.entry header strong {
  color: var(--r-text, #f3f1ea);
  font-size: 15px;
}

.sense-list {
  margin: 10px 0 0;
  padding-left: 22px;
  color: var(--r-text-dim, #bebbb1);
}

.sense-list li + li { margin-top: 10px; }
.sense-list p { margin: 3px 0; line-height: 1.5; font-size: 13px; }
.sense-list p small { margin-left: 6px; color: var(--r-text-faint, #8f8c84); }
.sense-pos { color: var(--r-text-faint, #8f8c84); font-size: 11px; }

.dictionary-history {
  flex: 0 0 auto;
  border-top: 1px solid var(--r-border, #30332f);
  padding: 10px 14px 13px;
}

.history-title {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-bottom: 8px;
  color: var(--r-text-faint, #8f8c84);
  font-size: 11px;
}

.history-strip {
  display: flex;
  gap: 7px;
  overflow-x: auto;
}

.history-strip button {
  min-width: 92px;
  max-width: 130px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  border: 1px solid var(--r-border, #30332f);
  border-radius: 8px;
  padding: 7px 9px;
  color: var(--r-text, #f3f1ea);
  background: var(--r-input-bg, #262824);
  cursor: pointer;
}

.history-strip strong,
.history-strip span {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.history-strip span { color: var(--r-text-faint, #8f8c84); font-size: 10px; }
.history-strip button:active,
.settings-button:active,
.dictionary-head button:active { transform: translateY(1px); }

@media (prefers-reduced-motion: reduce) {
  .skeleton { animation: none; }
}
</style>
