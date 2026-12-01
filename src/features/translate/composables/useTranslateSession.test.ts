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

  it("keeps the current chapter and dirty edits when persistence fails", async () => {
    const chapter: Chapter = {
      chapter_id: "ch-1",
      blocks: [
        {
          id: "b1",
          type: "paragraph",
          image: null,
          translation: null,
          notes: [],
          gap_before: 0,
          sentences: [
            {
              id: "s1",
              text: "猫",
              tokens: [],
              translation: null,
              indent: false,
              line_start: true,
            },
          ],
        },
      ],
    };
    vi.mocked(projectApi.loadProject).mockResolvedValue({ manifest, editor: emptyEditorState() });
    vi.mocked(projectApi.loadProjectChapter).mockResolvedValue(chapter);
    vi.mocked(projectApi.saveProjectChapter).mockRejectedValue(new Error("disk unavailable"));
    const session = useTranslateSession();
    await session.open("project-1");
    session.injectTranslation("b1", "s1", "小猫");
    await expect(session.loadChapterFile("chapter-2.json")).rejects.toThrow("保存失败");
    expect(session.currentChapterFile).toBe("chapter-1.json");
    expect(session.chapter?.blocks[0].sentences[0].translation?.text).toBe("小猫");
    expect(session.dirty).toBe(true);
    expect(projectApi.loadProjectChapter).toHaveBeenCalledTimes(1);
    session.reset();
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
