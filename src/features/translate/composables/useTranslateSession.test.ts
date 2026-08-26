import { beforeEach, describe, expect, it, vi } from "vitest";
import * as projectApi from "../../../api/project";
import { emptyEditorState } from "../../../types/editor";
import type { Chapter, Manifest } from "../../../types/srpkg";
import { useTranslateSession } from "./useTranslateSession";

vi.mock("../../../api/project", () => ({
  exportProject: vi.fn(),
  loadProject: vi.fn(),
  loadProjectChapter: vi.fn(),
  saveEditorState: vi.fn(),
  saveProjectChapter: vi.fn(),
}));

const manifest: Manifest = {
  spec_version: "2.1",
  manifest_package_id: "package-1",
  title: "测试工程",
  authors: [],
  description: null,
  cover: null,
  source_lang: "ja",
  target_lang: "zh-CN",
  features: { phonetic: false, fine_translation: true, tokenized: false, audio: false },
  chapters: [
    { id: "ch-1", title: "第一章", file: "chapter-1.json", word_count: null },
    { id: "ch-2", title: "第二章", file: "chapter-2.json", word_count: null },
  ],
  extensions: null,
};

describe("translate session", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("restores the saved chapter and keeps each page session isolated", async () => {
    const editor = emptyEditorState();
    editor.currentPosition = { chapterFile: "chapter-2.json", blockId: null, sentenceId: null };
    const chapter: Chapter = { chapter_id: "ch-2", blocks: [] };
    vi.mocked(projectApi.loadProject).mockResolvedValue({ manifest, editor });
    vi.mocked(projectApi.loadProjectChapter).mockResolvedValue(chapter);

    const first = useTranslateSession();
    const second = useTranslateSession();
    await first.open("project-1");

    expect(projectApi.loadProjectChapter).toHaveBeenCalledWith("project-1", "chapter-2.json");
    expect(first.currentChapterFile).toBe("chapter-2.json");
    expect(first.chapter?.chapter_id).toBe("ch-2");
    expect(second.projectId).toBeNull();

    first.reset();
    expect(first.projectId).toBeNull();
    expect(second.projectId).toBeNull();
  });
});
