<script setup lang="ts">
import type { DictionaryLookupEntry } from "../../../api/dictionary";
defineProps<{ entries: DictionaryLookupEntry[]; source?: string | null }>();
const names: Record<string, string> = {
  zh: "中文",
  eng: "英文",
  ger: "德文",
  fre: "法文",
  rus: "俄文",
};
</script>
<template>
  <div class="dictionary-results">
    <p v-if="source" class="dictionary-source">{{ source }} · 离线释义</p>
    <article v-for="entry in entries" :key="entry.sequence">
      <header>
        <strong>{{ entry.headwords.join("・") }}</strong
        ><span>{{ entry.readings.join("・") }}</span
        ><small v-if="entry.matchKind === 'lemma'">词形匹配</small>
      </header>
      <ol>
        <li v-for="(sense, index) in entry.senses" :key="index">
          <small v-if="sense.pos.length">{{ sense.pos.join(" / ") }}</small>
          <p v-for="(gloss, n) in sense.glosses" :key="n">
            <span>{{ names[gloss.language] ?? gloss.language }}</span
            >{{ gloss.text }}
          </p>
        </li>
      </ol>
    </article>
  </div>
</template>
<style scoped>
.dictionary-source {
  font-size: 11px;
  color: var(--text-muted);
}
article + article {
  border-top: 1px solid var(--border);
  padding-top: 14px;
}
header {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
}
header strong {
  font-size: 19px;
}
header span {
  color: var(--accent);
}
small {
  color: var(--text-muted);
  font-size: 11px;
}
ol {
  padding-left: 20px;
}
li {
  line-height: 1.7;
}
li p {
  margin: 6px 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
li p span {
  display: inline-block;
  margin-right: 8px;
  color: var(--text-faint);
  font-size: 10px;
}
</style>
