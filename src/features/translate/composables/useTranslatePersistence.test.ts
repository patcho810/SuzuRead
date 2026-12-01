import { ref, shallowRef } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as projectApi from "../../../api/project";
import { emptyEditorState } from "../../../types/editor";
import type { Chapter } from "../../../types/srpkg";
import { ExportCheckFailed, useTranslatePersistence } from "./useTranslatePersistence";

vi.mock("../../../api/project", () => ({
  exportProject: vi.fn(),
  saveEditorState: vi.fn(),
  saveProjectChapter: vi.fn(),
}));

function chapterFixture(): Chapter {
  return { chapter_id: "ch-1", blocks: [] };
}

function createState() {
  return {
    projectId: ref<string | null>("project-1"),
    currentChapterFile: ref<string | null>("chapter-1.json"),
    chapter: shallowRef<Chapter | null>(chapterFixture()),
    editor: ref(emptyEditorState()),
    dirty: ref(false),
    saving: ref(false),
    errorMsg: ref<string | null>(null),
  };
}

describe("translate persistence", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("saves the chapter, then the editor state", async () => {
    const issue = {
      chapterFile: "chapter-1.json",
      blockId: "b-1",
      sentenceId: null,
      code: "test",
      message: "test issue",
    };
    vi.mocked(projectApi.saveProjectChapter).mockResolvedValue([issue]);
    vi.mocked(projectApi.saveEditorState).mockResolvedValue();
    const state = createState();
    const persistence = useTranslatePersistence(state);

    persistence.markDirty();
    await persistence.save();

    expect(projectApi.saveProjectChapter).toHaveBeenCalledWith(
      "project-1",
      "chapter-1.json",
      state.chapter.value,
    );
    expect(projectApi.saveEditorState).toHaveBeenCalledOnce();
    expect(state.dirty.value).toBe(false);
    expect(state.saving.value).toBe(false);
  });

  it("reports a state that cannot be copied as a failed save instead of throwing", async () => {
    const state = createState();
    // Functions (like reactive proxies) cannot be structured-cloned.
    (state.editor.value as unknown as Record<string, unknown>).broken = () => undefined;
    const persistence = useTranslatePersistence(state);

    persistence.markDirty();
    await expect(persistence.flushSave()).resolves.toBeUndefined();

    expect(state.dirty.value).toBe(true);
    expect(state.saving.value).toBe(false);
    expect(state.errorMsg.value).toContain("保存失败");
    expect(projectApi.saveProjectChapter).not.toHaveBeenCalled();
  });
  it("keeps dirty state when persistence fails", async () => {
    vi.mocked(projectApi.saveProjectChapter).mockRejectedValue(new Error("disk full"));
    const state = createState();
    const persistence = useTranslatePersistence(state);

    persistence.markDirty();
    await persistence.save();

    expect(state.dirty.value).toBe(true);
    expect(state.errorMsg.value).toContain("disk full");
  });

  it("turns export validation payloads into a domain error carrying the issues", async () => {
    const issue = {
      chapterFile: "chapter-1.json",
      blockId: "b-1",
      sentenceId: "s-1",
      code: "missing_translation",
      message: "缺少译文",
    };
    vi.mocked(projectApi.exportProject).mockRejectedValue(
      new Error(`导出校验未通过：${JSON.stringify([issue])}`),
    );
    const state = createState();
    const persistence = useTranslatePersistence(state);

    const failure = await persistence.exportProject().catch((cause: unknown) => cause);
    expect(failure).toBeInstanceOf(ExportCheckFailed);
    expect((failure as ExportCheckFailed).issues).toEqual([issue]);
  });
});
