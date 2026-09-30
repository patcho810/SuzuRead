<script setup lang="ts">
// 正文区：按 block 渲染文本/图片。块内的句先按**源码行**分组（line_start 标记行首）：
// 同一源码行的多句内联渲染在同一段里（阅读连贯），只有源文真的换行了才另起一行。
// 「句」仍是独立单位（可点击翻译 / 高亮），只是视觉上不再强制每句一行。
// 注音模式给有 phonetic 的 token 套 ruby；双语模式在每行下补该行各句的译文。
// 点词 → ask-token（查词弹窗）；点句 → select-sentence（设为 AI 面板的当前句，不直接发请求）。
import { reactive, ref } from "vue";
import type { Block, Sentence, Token } from "../../../types/srpkg";
import type { TokenAnchor, ViewMode } from "../types";
import { sentenceParts } from "../utils/sentenceParts";
import { srpkgAssetUrl } from "../../../api/asset";

const props = defineProps<{
  blocks: Block[];
  viewMode: ViewMode;
  /** 续读锚点所在块 id；highlight 开时给它加高亮 class。 */
  currentBlockId?: string | null;
  /** 当前块高亮开关（读者偏好）。 */
  highlight?: boolean;
  /** AI 面板当前句的 id，对应句加选中样式。 */
  focusedSentenceId?: string | null;
  /** 当前书 library_id；用于把图片块的包内相对路径拼成 srpkg:// URL。 */
  libraryId: string;
}>();

// 加载失败的图片块 id 集合：失败后回退到占位框（坏路径 / 缺资源不该留一张碎图）。
const failedImages = reactive(new Set<string>());

// 悬浮/聚焦分句联动高亮 ID
const activeHoverSentenceId = ref<string | null>(null);

// 图片块的 srpkg:// URL（走自定义协议按需读包内字节，见 api/asset + src-tauri/asset.rs）。
function imageUrl(src: string): string {
  return srpkgAssetUrl(props.libraryId, src);
}

const emit = defineEmits<{
  (e: "ask-token", token: Token, sentence: Sentence, anchor: TokenAnchor): void;
  (e: "select-sentence", sentence: Sentence): void;
}>();

// 拖选文字松开鼠标也会触发 click；有选区时视为在复制，不切换当前句。
function selectSentence(sentence: Sentence) {
  if (window.getSelection()?.toString().trim()) return;
  emit("select-sentence", sentence);
}

// 把一个块的句按源码行分组：line_start=true 起新行，其余并入当前行。
// 老包 / 缺字段时 line_start 缺省 true（每句独立成行，与升级前一致）。
function toLines(sentences: Sentence[]): Sentence[][] {
  const lines: Sentence[][] = [];
  for (const s of sentences) {
    if (s.line_start || lines.length === 0) {
      lines.push([s]);
    } else {
      lines[lines.length - 1].push(s);
    }
  }
  return lines;
}
const PUNCTUATION_REGEX =
  /^[\p{P}\p{S}\s。、！？「」『』（）［］【】〔〕〈〉《》…—～·・：；“”‘’"'\-.,!?/\\()]+$/u;

/**
 * 判断是否为标点符号/非词汇符号
 * 标点符号不作为可点击选词的 Token 按钮
 */
function isPunctuationToken(token: Token, text: string): boolean {
  if (token.pos && (token.pos.includes("記号") || token.pos.includes("補助記号"))) {
    return true;
  }
  return PUNCTUATION_REGEX.test(text.trim()) || PUNCTUATION_REGEX.test(token.surface.trim());
}

function hasKanji(text: string): boolean {
  return /[\u4E00-\u9FFF\u3400-\u4DBF\uF900-\uFAFF々〆ヵヶ]/.test(text);
}

function shouldShowRuby(token: Token, text: string): boolean {
  if (!token.phonetic || !token.phonetic.trim()) return false;
  return hasKanji(text) || hasKanji(token.surface);
}

function formatRuby(phonetic: string | null): string {
  if (!phonetic) return "";
  return phonetic.replace(/[\u30A1-\u30F6]/g, (ch) => String.fromCharCode(ch.charCodeAt(0) - 0x60));
}

function askToken(event: MouseEvent, token: Token, sentence: Sentence) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  emit("ask-token", token, sentence, {
    top: rect.top,
    right: rect.right,
    bottom: rect.bottom,
    left: rect.left,
    width: rect.width,
    height: rect.height,
  });
}
</script>
<template>
  <div class="blocks">
    <section
      v-for="block in blocks"
      :key="block.id"
      :data-block-id="block.id"
      class="text-block"
      :class="[
        `text-block--${block.type}`,
        { 'text-block--current': highlight && block.id === currentBlockId },
      ]"
      :style="
        block.gap_before
          ? { marginTop: `calc(var(--reader-para-gap) * ${block.gap_before})` }
          : undefined
      "
    >
      <template v-if="block.type === 'image'">
        <img
          v-if="block.image?.src && !failedImages.has(block.id)"
          class="image"
          :src="imageUrl(block.image.src)"
          :alt="block.image.alt ?? ''"
          :width="block.image.width ?? undefined"
          :height="block.image.height ?? undefined"
          loading="lazy"
          decoding="async"
          @error="failedImages.add(block.id)"
        />
        <div v-else class="image-placeholder">
          <span>{{ block.image?.alt ?? block.image?.src ?? "包内图片" }}</span>
        </div>
        <p v-if="block.image?.caption" class="caption">{{ block.image.caption }}</p>
        <p v-if="block.translation?.text && viewMode === 'bilingual'" class="translation">
          {{ block.translation.text }}
        </p>
      </template>

      <template v-else>
        <template
          v-for="(line, lineIndex) in toLines(block.sentences)"
          :key="`${block.id}-l${lineIndex}`"
        >
          <p class="sentence" :class="{ 'sentence--indent': line[0].indent }">
            <span
              v-for="sentence in line"
              :key="sentence.id"
              class="sentence-span"
              :data-sentence-id="sentence.id"
              :class="{
                'sentence-span--active': activeHoverSentenceId === sentence.id,
                'sentence-span--focused': focusedSentenceId === sentence.id,
              }"
              @mouseenter="activeHoverSentenceId = sentence.id"
              @mouseleave="activeHoverSentenceId = null"
              @click="selectSentence(sentence)"
            >
              <template
                v-for="(part, index) in sentenceParts(sentence)"
                :key="`${sentence.id}-${index}`"
              >
                <span v-if="part.kind === 'text' || isPunctuationToken(part.token, part.text)">
                  {{ part.text }}
                </span>
                <button
                  v-else
                  class="token"
                  type="button"
                  @click.stop="askToken($event, part.token, sentence)"
                >
                  <ruby v-if="viewMode === 'ruby' && shouldShowRuby(part.token, part.text)">
                    {{ part.text }}
                    <rt>{{ formatRuby(part.token.phonetic) }}</rt>
                  </ruby>
                  <span v-else>{{ part.text }}</span>
                </button>
              </template>
            </span>
          </p>
          <p
            v-if="viewMode === 'bilingual' && line.some((s) => s.translation?.text)"
            class="translation"
            :class="{ 'sentence--indent': line[0].indent }"
          >
            <span
              v-for="sentence in line.filter((s) => s.translation?.text)"
              :key="`trans-${sentence.id}`"
              class="translation-span"
              :class="{
                'translation-span--active': activeHoverSentenceId === sentence.id,
                'translation-span--focused': focusedSentenceId === sentence.id,
              }"
              @mouseenter="activeHoverSentenceId = sentence.id"
              @mouseleave="activeHoverSentenceId = null"
              @click="selectSentence(sentence)"
            >
              {{ sentence.translation?.text }}
            </span>
          </p>
        </template>
      </template>
    </section>
  </div>
</template>

<style scoped>
.blocks {
  display: flex;
  flex-direction: column;
  gap: var(--reader-para-gap, 22px);
}

.text-block {
  position: relative;
  padding: 4px 6px;
  border-radius: var(--radius-sm);
  content-visibility: auto;
  contain-intrinsic-size: auto 4em;
  transition:
    background var(--transition-base),
    box-shadow var(--transition-base);
}

.text-block--heading {
  padding-top: 8px;
}

/* 当前阅读块高亮 */
.text-block--current {
  border-radius: var(--radius-sm);
  box-shadow: inset 3px 0 0 var(--r-accent);
  background: var(--r-highlight);
}

.sentence {
  margin: 0;
  color: var(--r-text);
  font-weight: 550;
  font-size: var(--reader-font-size, 24px);
  line-height: var(--reader-line-height, 1.8);
  letter-spacing: var(--reader-letter-spacing, 0);
  cursor: pointer;
}

/* 行内的句 */
.sentence-span,
.translation-span {
  border-radius: var(--radius-xs);
  padding: 0;
  margin: 0;
  box-decoration-break: clone;
  -webkit-box-decoration-break: clone;
  transition:
    background var(--transition-base),
    color var(--transition-base);
}

.sentence-span:hover,
.sentence-span--active {
  background: var(--r-highlight);
}

/* AI 面板的当前句：高亮底色 + 强调色下划线，与悬停区分。 */
.sentence-span--focused,
.translation-span--focused {
  background: var(--r-highlight);
  text-decoration: underline 2px var(--r-accent);
  text-underline-offset: 0.28em;
}

/* 段首缩进 */
.sentence--indent {
  text-indent: var(--reader-indent, 2em);
}

/* 标题相对正文字号放大 */
.text-block--heading .sentence {
  font-size: calc(var(--reader-font-size, 24px) * 1.25);
  font-weight: 700;
}

.token {
  appearance: none;
  display: inline;
  border: 0;
  border-radius: var(--radius-xs);
  margin: 0;
  padding: 0;
  color: inherit;
  background: transparent;
  font: inherit;
  cursor: pointer;
  box-decoration-break: clone;
  -webkit-box-decoration-break: clone;
  transition: background var(--transition-base);
}

.token:hover,
.token:focus-visible {
  background: var(--r-token-hover);
  outline: none;
}

ruby {
  ruby-align: center;
  ruby-position: over;
}

rt {
  font-family: var(--font-label);
  font-size: 0.55em;
  line-height: 1;
  font-weight: 500;
  color: var(--r-rt);
  user-select: none;
  text-align: center;
}
/* 典雅古籍双语译文样式：匹配衬线体 + 和谐字阶 + 句级联动高亮 */
.translation {
  margin: 8px 0 2px 0;
  color: var(--r-text-dim);
  font-family: var(--font-reader);
  font-size: calc(var(--reader-font-size, 24px) * 0.88);
  line-height: var(--reader-line-height, 1.8);
  letter-spacing: var(--reader-letter-spacing, 0);
  cursor: pointer;
}

.translation-span:hover,
.translation-span--active {
  background: var(--r-highlight);
  color: var(--r-text-strong);
}

.caption {
  margin: 10px 0 0;
  color: var(--r-text-dim);
  font-size: 13px;
}

.image {
  display: block;
  max-width: 100%;
  height: auto;
  margin: 0 auto;
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-sm);
}

.image-placeholder {
  min-height: 180px;
  border: 1px dashed var(--r-placeholder-border);
  border-radius: var(--radius-md);
  display: grid;
  place-items: center;
  color: var(--r-text-faint);
  background: var(--r-placeholder-bg);
  font-size: 13px;
}

@media (max-width: 680px) {
  .sentence {
    font-size: 20px;
  }
  .translation {
    font-size: 17.5px;
  }
}
</style>
