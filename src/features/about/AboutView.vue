<script setup lang="ts">
import { ExternalLink, Info } from "@lucide/vue";
import { useMessage } from "naive-ui";
import packageMeta from "../../../package.json";
import { openExternalUrl } from "../../platform/externalLinks";
import {
  ABOUT_CATEGORIES,
  ABOUT_LICENSE_NOTE,
  ABOUT_SOURCES,
  type SourceCategoryKey,
} from "./aboutData";

const message = useMessage();
const appVersion = packageMeta.version;

function getSourcesByCategory(category: SourceCategoryKey) {
  return ABOUT_SOURCES.filter((source) => source.category === category);
}

async function openExternal(url: string) {
  try {
    await openExternalUrl(url);
  } catch (cause) {
    message.error(`无法打开链接：${String(cause)}`);
  }
}
</script>

<template>
  <div class="about-route route-view">
    <header class="about-header">
      <div class="about-heading">
        <span class="about-icon" aria-hidden="true"><Info :size="20" /></span>
        <div>
          <h1 class="view-title">关于 SuzuRead</h1>
          <p class="view-description">离线优先的外语沉浸阅读与翻译工具</p>
        </div>
      </div>
      <span class="version-badge">v{{ appVersion }}</span>
    </header>

    <section class="about-content" aria-labelledby="sources-heading">
      <div class="content-heading">
        <h2 id="sources-heading">语言资源与致谢</h2>
        <p>SuzuRead 依赖以下开源词典与分词分析器提供高质量的离线语言支持：</p>
      </div>

      <div class="categories-container">
        <section v-for="cat in ABOUT_CATEGORIES" :key="cat.key" class="category-block">
          <div class="category-header">
            <h3>{{ cat.title }}</h3>
            <p>{{ cat.description }}</p>
          </div>

          <div class="source-list">
            <article
              v-for="source in getSourcesByCategory(cat.key)"
              :key="source.id"
              class="source-card"
            >
              <div class="source-main">
                <div class="source-title-line">
                  <h4>{{ source.name }}</h4>
                  <span class="source-lang-badge">{{ source.language }}</span>
                </div>
                <p class="source-detail">{{ source.detail }}</p>
              </div>
              <button
                type="button"
                :title="`打开 ${source.name} 官方页面`"
                :aria-label="`打开 ${source.name} 官方页面`"
                class="source-link-btn"
                @click="openExternal(source.url)"
              >
                <ExternalLink :size="15" />
              </button>
            </article>
          </div>
        </section>
      </div>

      <p class="license-note">
        {{ ABOUT_LICENSE_NOTE }}
      </p>
    </section>
  </div>
</template>

<style scoped>
.about-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 32px;
}

.about-heading {
  display: flex;
  align-items: flex-start;
  gap: 14px;
}

.about-icon {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  border-radius: var(--radius-sm);
  color: var(--accent);
  background: var(--accent-soft);
}

.version-badge {
  border-radius: var(--radius-xs);
  padding: 4px 10px;
  color: var(--accent);
  background: var(--accent-soft);
  font: 11px var(--font-label);
  font-weight: 600;
}

.about-content {
  max-width: 860px;
}

.content-heading {
  margin-bottom: 24px;
}

.content-heading h2 {
  margin: 0;
  font-size: 16.5px;
  font-weight: 700;
  color: var(--text);
}

.content-heading p {
  margin: 6px 0 0;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.categories-container {
  display: grid;
  gap: 24px;
}

.category-block {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.category-header h3 {
  margin: 0;
  font-size: 14.5px;
  font-weight: 650;
  color: var(--text);
}

.category-header p {
  margin: 2px 0 0;
  color: var(--text-faint);
  font-size: 12px;
}

.source-list {
  display: grid;
  gap: 10px;
}

.source-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 18px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  transition:
    border-color var(--transition-base),
    box-shadow var(--transition-base);
}

.source-card:hover {
  border-color: var(--border-strong);
}

.source-main {
  flex: 1;
  min-width: 0;
}

.source-title-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.source-title-line h4 {
  margin: 0;
  font-size: 14px;
  font-weight: 650;
  color: var(--text);
}

.source-lang-badge {
  font: 10px var(--font-label);
  font-weight: 600;
  padding: 1px 6px;
  border-radius: var(--radius-xs);
  color: var(--accent);
  background: var(--accent-soft);
}

.source-detail {
  margin: 4px 0 0;
  color: var(--text-muted);
  font-size: 12px;
  line-height: 1.5;
}

.source-link-btn {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  border-radius: var(--radius-xs);
  color: var(--text-muted);
  background: var(--surface-raised);
  cursor: pointer;
  flex-shrink: 0;
  transition: all var(--transition-base);
}

.source-link-btn:hover {
  border-color: var(--accent);
  color: var(--accent);
  background: var(--accent-soft);
}

.license-note {
  margin: 28px 0 0;
  padding-top: 16px;
  border-top: 1px solid var(--border);
  color: var(--text-faint);
  font-size: 11.5px;
  line-height: 1.6;
}

@media (max-width: 560px) {
  .about-header {
    align-items: flex-start;
  }

  .version-badge {
    flex-shrink: 0;
  }
}
</style>
