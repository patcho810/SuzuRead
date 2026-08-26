<script setup lang="ts">
// 正文区：按 block 渲染文本/图片。块内的句先按**源码行**分组（line_start 标记行首）：
// 同一源码行的多句内联渲染在同一段里（阅读连贯），只有源文真的换行了才另起一行。
// 「句」仍是独立单位（可点击翻译 / 高亮），只是视觉上不再强制每句一行。
// 注音模式给有 phonetic 的 token 套 ruby；双语模式在每行下补该行各句的译文。
// 点词 → ask-token，点句 → ask-sentence（交给上层会话层处理）。
import { reactive } from "vue";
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
  /** 当前书 library_id；用于把图片块的包内相对路径拼成 srpkg:// URL。 */
  libraryId: string;
}>();

// 加载失败的图片块 id 集合：失败后回退到占位框（坏路径 / 缺资源不该留一张碎图）。
const failedImages = reactive(new Set<string>());

// 图片块的 srpkg:// URL（走自定义协议按需读包内字节，见 api/asset + src-tauri/asset.rs）。
function imageUrl(src: string): string {
  return srpkgAssetUrl(props.libraryId, src);
}

const emit = defineEmits<{
  (e: "ask-token", token: Token, sentence: Sentence, anchor: TokenAnchor): void;
  (e: "ask-sentence", sentence: Sentence): void;
}>();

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
              @click="emit('ask-sentence', sentence)"
            >
              <template
                v-for="(part, index) in sentenceParts(sentence)"
                :key="`${sentence.id}-${index}`"
              >
                <span v-if="part.kind === 'text'">{{ part.text }}</span>
                <button
                  v-else
                  class="token"
                  type="button"
                  @click.stop="askToken($event, part.token, sentence)"
                >
                  <ruby
                    v-if="(viewMode === 'ruby' || viewMode === 'bilingual') && part.token.phonetic"
                  >
                    {{ part.text }}
                    <rt>{{ part.token.phonetic }}</rt>
                  </ruby>
                  <span v-else>{{ part.text }}</span>
                </button>
              </template>
            </span>
          </p>
          <p
            v-if="viewMode === 'bilingual' && line.some((s) => s.translation?.text)"
            class="translation"
          >
            {{
              line
                .filter((s) => s.translation?.text)
                .map((s) => s.translation?.text)
                .join("")
            }}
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
  /* 段间距来自共享阅读排版 store 的 --reader-para-gap。 */
  gap: var(--reader-para-gap, 22px);
}

.text-block {
  position: relative;
  padding: 0;
  /* 长文性能：让浏览器跳过视口外块的渲染/布局，DOM 节点仍在（续读锚点照常工作）。
     contain-intrinsic-size 给未渲染块一个占位高度，避免滚动条尺寸跳动。 */
  content-visibility: auto;
  contain-intrinsic-size: auto 4em;
}

.text-block--heading {
  padding-top: 4px;
}

/* 当前阅读块高亮（读者可开关）：左侧色条 + 轻微底色，跟随续读锚点移动。
   用主题变量取色，明暗主题下都自适应（见 ReaderView 的 --reader-* 主题变量）。 */
.text-block--current {
  border-radius: 8px;
  box-shadow: inset 3px 0 0 var(--r-accent, #8577e8);
  background: var(--r-highlight, rgba(133, 119, 232, 0.1));
  transition: background 0.2s ease;
}

.sentence {
  margin: 0;
  color: var(--r-text, #f3f1ea);
  font-weight: 650;
  /* 字号 / 行距 / 字距来自共享阅读排版 store。 */
  font-size: var(--reader-font-size, 24px);
  line-height: var(--reader-line-height, 1.75);
  letter-spacing: var(--reader-letter-spacing, 0);
  cursor: pointer;
}

/* 行内的句：可单独点击（翻译 / 高亮），hover 时轻微提示句范围。 */
.sentence-span {
  border-radius: 4px;
}

.sentence-span:hover {
  background: var(--r-highlight, rgba(120, 110, 200, 0.16));
}

/* 段首缩进：叙述行首行缩进（对话 / 顶格行不带此 class）。缩进量来自读者偏好。 */
.sentence--indent {
  text-indent: var(--reader-indent, 2em);
}

/* 标题相对正文字号放大，随字号偏好一起缩放。 */
.text-block--heading .sentence {
  font-size: calc(var(--reader-font-size, 24px) * 1.25);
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
  background: var(--r-token-hover, #30265d);
  outline: none;
}

rt {
  color: var(--r-rt, #bbb3ff);
  font-size: 11px;
  font-weight: 500;
}

.translation {
  margin: 14px 0 0;
  color: var(--r-text-dim, #bebbb1);
  font-size: 17px;
  line-height: 1.7;
}

.caption {
  margin: 10px 0 0;
  color: var(--r-text-dim, #d6d2c7);
}

.image {
  display: block;
  max-width: 100%;
  height: auto;
  margin: 0 auto;
  border-radius: 8px;
}

.image-placeholder {
  min-height: 180px;
  border: 1px dashed var(--r-placeholder-border, #565950);
  border-radius: 8px;
  display: grid;
  place-items: center;
  color: var(--r-text-faint, #aaa69c);
  background: var(--r-placeholder-bg, #1d201d);
}

@media (max-width: 680px) {
  .sentence {
    font-size: 20px;
  }
}
</style>
