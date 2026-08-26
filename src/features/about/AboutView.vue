<script setup lang="ts">
import { ExternalLink, Info } from "@lucide/vue";
import { useMessage } from "naive-ui";
import packageMeta from "../../../package.json";
import { openExternalUrl } from "../../platform/externalLinks";
import { ABOUT_LICENSE_NOTE, ABOUT_SOURCES } from "./aboutData";

const message = useMessage();
const appVersion = packageMeta.version;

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
          <p class="view-description">离线优先的阅读与翻译工具。</p>
        </div>
      </div>
      <span class="version-badge">v{{ appVersion }}</span>
    </header>

    <section class="about-content" aria-labelledby="sources-heading">
      <div class="content-heading">
        <h2 id="sources-heading">信息来源与许可证</h2>
        <p>感谢这些开源项目和字体，让 SuzuRead 能够提供本地词典与舒适的阅读体验。</p>
      </div>
      <div class="source-list">
        <article v-for="source in ABOUT_SOURCES" :key="source.name" class="source-row">
          <div>
            <h3>{{ source.name }}</h3>
            <p>{{ source.detail }}</p>
          </div>
          <button
            type="button"
            :aria-label="`打开 ${source.name} 官方页面`"
            @click="openExternal(source.url)"
          >
            <ExternalLink :size="15" />
          </button>
        </article>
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
  margin-bottom: 34px;
}

.about-heading {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.about-icon {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border-radius: var(--radius-sm);
  color: var(--accent);
  background: var(--accent-soft);
}

.version-badge {
  border-radius: 6px;
  padding: 5px 8px;
  color: var(--accent-hover);
  background: var(--accent-soft);
  font: 10px var(--font-label);
}

.about-content {
  max-width: 860px;
}

.content-heading {
  margin-bottom: 18px;
}

.content-heading h2 {
  margin: 0;
  font-size: 17px;
  font-weight: 680;
}

.content-heading p {
  margin: 6px 0 0;
  color: var(--text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.source-list {
  border-top: 1px solid color-mix(in srgb, var(--border) 68%, transparent);
}

.source-row {
  min-height: 82px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 16px;
  border-bottom: 1px solid color-mix(in srgb, var(--border) 68%, transparent);
  padding: 15px 2px;
}

.source-row h3 {
  margin: 0;
  font-size: 14px;
}

.source-row p {
  margin: 5px 0 0;
  color: var(--text-muted);
  font-size: 11px;
  line-height: 1.55;
}

.source-row button {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  border-radius: 7px;
  color: var(--text-muted);
  background: var(--surface-raised);
  cursor: pointer;
}

.source-row button:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.license-note {
  margin: 14px 0 0;
  color: var(--text-faint);
  font-size: 11px;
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
