import { recordQueryHistory, type HistorySource, type NewHistory } from "../../api/history";
import type { ChatAsk } from "../../api/ai";

/** 页面提供来源快照与错误提示；归档不改变查词或回答本身的成功状态。 */
export interface QueryArchive {
  source(sentenceId?: string): HistorySource;
  onError(message: string): void;
  write?: (input: NewHistory) => Promise<void>;
}

export function archiveResult(archive: QueryArchive, input: NewHistory) {
  void Promise.resolve()
    .then(() => (archive.write ?? recordQueryHistory)(input))
    .catch((cause: unknown) => archive.onError(`结果已生成，但保存历史失败：${String(cause)}`));
}

export function describeHistoryAsk(ask: ChatAsk) {
  return {
    kind: ask.kind,
    text:
      ask.kind === "word" ? ask.surface : ask.kind === "sentence" ? ask.sentence.text : ask.text,
    context: ask.kind === "question" ? (ask.focus?.text ?? null) : ask.sentence.text,
    phonetic: ask.kind === "word" ? ask.reading : null,
  };
}
