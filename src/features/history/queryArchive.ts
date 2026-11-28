import { recordQueryHistory, type HistorySource, type NewHistory } from "../../api/history";

/** 页面提供来源快照与错误提示；归档失败不影响查词本身。 */
export interface QueryArchive {
  source(sentenceId?: string): HistorySource;
  onError(message: string): void;
  write?: (input: NewHistory) => Promise<void>;
}

export function archiveResult(archive: QueryArchive, input: NewHistory) {
  void Promise.resolve()
    .then(() => (archive.write ?? recordQueryHistory)(input))
    .catch((cause: unknown) => archive.onError(`查词结果未能记入查词记录：${String(cause)}`));
}
