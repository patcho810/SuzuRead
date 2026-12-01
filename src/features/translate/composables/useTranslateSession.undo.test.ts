import { beforeEach, describe, expect, it, vi } from "vitest";
import * as projectApi from "../../../api/project";
import { emptyEditorState } from "../../../types/editor";
import type { Chapter, Manifest, Sentence } from "../../../types/srpkg";
import { useTranslateSession } from "./useTranslateSession";

vi.mock("../../../api/project", () => ({
  exportProject: vi.fn(),
  loadProject: vi.fn(),
  loadProjectChapter: vi.fn(),
  saveEditorState: vi.fn(),
  saveProjectChapter: vi.fn(),
}));

const manifest: Manifest = {
  spec_version: "2.2",
  manifest_package_id: "package-1",
  title: "测试",
  authors: [],
  description: null,
  cover: null,
  source_lang: "ja",
  target_lang: "zh-CN",
  features: { phonetic: false, fine_translation: false, tokenized: false, audio: false },
  chapters: [{ id: "ch-1", title: "第一章", file: "chapter-1.json", word_count: null }],
  extensions: null,
};

function sentence(id: string, text: string): Sentence {
  return { id, text, tokens: [], translation: null, indent: false, line_start: true };
}

function chapter(): Chapter {
  return {
    chapter_id: "ch-1",
    blocks: [
      {
        id: "ch-1-b001",
        type: "paragraph",
        image: null,
        translation: null,
        notes: [],
        gap_before: 0,
        sentences: [sentence("s1", "# 題"), sentence("s2", "本文。")],
      },
    ],
  };
}

async function openSession() {
  vi.mocked(projectApi.loadProject).mockResolvedValue({ manifest, editor: emptyEditorState() });
  vi.mocked(projectApi.loadProjectChapter).mockResolvedValue(chapter());
  vi.mocked(projectApi.saveProjectChapter).mockResolvedValue(undefined);
  vi.mocked(projectApi.saveEditorState).mockResolvedValue();
  const session = useTranslateSession();
  await session.open("project-1");
  // The page records the selected sentence as soon as the chapter is shown.
  session.setPosition({ blockId: "ch-1-b001", sentenceId: "s1" });
  return session;
}

describe("editing and saving through the session", () => {
  beforeEach(() => vi.clearAllMocks());

  it("edits and saves without any undo", async () => {
    const session = await openSession();
    session.injectTranslations([{ blockId: "ch-1-b001", sentenceId: "s2", text: "正文。" }], "ai");
    session.editLines(new Map([["s1", { kind: "heading", level: 1, text: "題" }]]));
    session.setBrief("口语化");
    await session.flushSave();
    expect(session.dirty).toBe(false);
    expect(session.chapter?.blocks[0]).toMatchObject({ type: "heading" });
  });
  it("can still edit and save after an undo", async () => {
    const session = await openSession();
    session.injectTranslation("ch-1-b001", "s2", "正文。");
    session.undo();

    // Every kind of edit clones the state; none may trip over what undo left behind.
    session.injectTranslation("ch-1-b001", "s2", "正文。");
    session.injectTranslations([{ blockId: "ch-1-b001", sentenceId: "s1", text: "题" }], "ai");
    session.editLines(new Map([["s1", { kind: "heading", level: 1, text: "題" }]]));
    session.editContent({ kind: "insert-sentence", blockId: "ch-1-b001", afterId: "s1" });

    await session.flushSave();
    expect(session.dirty).toBe(false);
    expect(projectApi.saveEditorState).toHaveBeenCalled();
  });

  it("keeps the working position and the brief across undo and redo", async () => {
    const session = await openSession();
    session.injectTranslation("ch-1-b001", "s2", "正文。");
    session.setPosition({ blockId: "ch-1-b001", sentenceId: "s2" });
    session.setBrief("口语化");
    session.undo();
    expect(session.editor.currentPosition?.sentenceId).toBe("s2");
    expect(session.editor.translationBrief).toBe("口语化");
    session.redo();
    expect(session.editor.currentPosition?.sentenceId).toBe("s2");
    expect(session.chapter?.blocks[0].sentences[1].translation?.text).toBe("正文。");
    await session.flushSave();
    expect(session.dirty).toBe(false);
  });
});
