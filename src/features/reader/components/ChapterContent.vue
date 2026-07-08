<script setup lang="ts">
// 正文区：按 block 渲染文本/图片；文本块逐句、句内逐 token。
// 注音模式给有 phonetic 的 token 套 ruby；双语模式在句下补译文。
// 点词 → ask-token，点句 → ask-sentence（交给上层会话层处理）。
import type { Block, Sentence, Token } from "../../../types/srpkg";
import type { ViewMode } from "../types";
import { sentenceParts } from "../utils/sentenceParts";

defineProps<{
  blocks: Block[];
  viewMode: ViewMode;
}>();

const emit = defineEmits<{
  (e: "ask-token", token: Token, sentence: Sentence): void;
  (e: "ask-sentence", sentence: Sentence): void;
}>();
</script>

<template>
  <div class="blocks">
    <section
      v-for="block in blocks"
      :key="block.id"
      class="text-block"
      :class="`text-block--${block.type}`"
    >
      <template v-if="block.type === 'image'">
        <div class="image-placeholder">
          <span>{{ block.image?.alt ?? block.image?.src ?? "包内图片" }}</span>
        </div>
        <p v-if="block.image?.caption" class="caption">{{ block.image.caption }}</p>
        <p v-if="block.translation?.text && viewMode === 'bilingual'" class="translation">
          {{ block.translation.text }}
        </p>
      </template>

      <template v-else>
        <p
          v-for="sentence in block.sentences"
          :key="sentence.id"
          class="sentence"
          @click="emit('ask-sentence', sentence)"
        >
          <template v-for="(part, index) in sentenceParts(sentence)" :key="`${sentence.id}-${index}`">
            <span v-if="part.kind === 'text'">{{ part.text }}</span>
            <button
              v-else
              class="token"
              type="button"
              @click.stop="emit('ask-token', part.token, sentence)"
            >
              <ruby v-if="(viewMode === 'ruby' || viewMode === 'bilingual') && part.token.phonetic">
                {{ part.text }}
                <rt>{{ part.token.phonetic }}</rt>
              </ruby>
              <span v-else>{{ part.text }}</span>
            </button>
          </template>
        </p>
        <p
          v-if="viewMode === 'bilingual'"
          v-for="sentence in block.sentences.filter((item) => item.translation?.text)"
          :key="`${sentence.id}-translation`"
          class="translation"
        >
          {{ sentence.translation?.text }}
        </p>
      </template>
    </section>
  </div>
</template>

<style scoped>
.blocks {
  display: flex;
  flex-direction: column;
  gap: 22px;
}

.text-block {
  position: relative;
  padding: 0;
}

.text-block--heading {
  padding-top: 4px;
}

.sentence {
  margin: 0;
  color: #f3f1ea;
  font-size: 24px;
  font-weight: 650;
  line-height: 1.75;
  cursor: pointer;
}

.text-block--heading .sentence {
  font-size: 30px;
}

.token {
  appearance: none;
  border: 0;
  border-radius: 6px;
  margin: 0;
  padding: 0 2px;
  color: inherit;
  background: transparent;
  font: inherit;
  cursor: pointer;
}

.token:hover,
.token:focus-visible {
  background: #30265d;
  outline: none;
}

rt {
  color: #bbb3ff;
  font-size: 11px;
  font-weight: 500;
}

.translation {
  margin: 14px 0 0;
  color: #bebbb1;
  font-size: 17px;
  line-height: 1.7;
}

.caption {
  margin: 10px 0 0;
  color: #d6d2c7;
}

.image-placeholder {
  min-height: 180px;
  border: 1px dashed #565950;
  border-radius: 8px;
  display: grid;
  place-items: center;
  color: #aaa69c;
  background: #1d201d;
}

@media (max-width: 680px) {
  .sentence {
    font-size: 20px;
  }
}
</style>
