// 阅读会话层：AI 问答气泡流 + 查询历史。
// 目前全是本地拼的 mock（W3）。W4 接真 provider + 流式 Channel 时，只改这个文件——
// 组件只消费 messages/queryHistory 和这几个 ask* 方法，实现替换对 UI 透明。
import { ref } from "vue";
import type { Sentence, Token } from "../../../types/srpkg";

export type ChatMessage = { id: number; role: "user" | "assistant"; text: string };
export type QueryItem = {
  id: number;
  term: string;
  phonetic: string | null;
  meaning: string;
  kind: "词" | "句";
  createdAt: string;
};

export function useReaderConversation() {
  const messages = ref<ChatMessage[]>([]);
  const queryHistory = ref<QueryItem[]>([]);
  let nextMessageId = 1;
  let nextQueryId = 1;

  // 切章时重置：清空历史、放一条引导语。
  function resetForChapter() {
    messages.value = [
      {
        id: nextMessageId++,
        role: "assistant",
        text: "点击正文里的词或句子，我会把问题放到这里。AI 后端接入后，这里会切换成真实流式回答。",
      },
    ];
    queryHistory.value = [];
  }

  function askToken(token: Token, sentence: Sentence) {
    const prompt = `“${token.surface}” 是什么意思？`;
    const answer = [
      `${token.surface}${token.phonetic ? `（${token.phonetic}）` : ""}`,
      token.pos ? `词性：${token.pos}` : "",
      token.lemma ? `原形：${token.lemma}` : "",
      sentence.translation?.text ? `所在句精译：${sentence.translation.text}` : "",
    ]
      .filter(Boolean)
      .join("；");

    addConversation(
      prompt,
      answer || "这个词目前只有原文信息，等待 AI provider 接入后可生成解释。"
    );
    addHistory({
      term: token.surface,
      phonetic: token.phonetic,
      meaning: token.lemma ?? sentence.translation?.text ?? "待查询",
      kind: "词",
    });
  }

  function askSentence(sentence: Sentence) {
    const prompt = `“${sentence.text}” 怎么理解？`;
    const answer = sentence.translation?.text
      ? `精译：${sentence.translation.text}`
      : "这句还没有精译。AI provider 接入后会在这里生成解释和例句。";
    addConversation(prompt, answer);
    addHistory({
      term: sentence.text,
      phonetic: null,
      meaning: sentence.translation?.text ?? "待查询",
      kind: "句",
    });
  }

  function askQuestion(text: string) {
    const trimmed = text.trim();
    if (!trimmed) {
      return;
    }
    addConversation(trimmed, "已记录这个问题。真实 AI 对话会在 W4/W5 接入 provider 和流式响应后启用。");
  }

  function addConversation(prompt: string, answer: string) {
    messages.value.push({ id: nextMessageId++, role: "user", text: prompt });
    messages.value.push({ id: nextMessageId++, role: "assistant", text: answer });
  }

  function addHistory(item: Omit<QueryItem, "id" | "createdAt">) {
    queryHistory.value.unshift({
      id: nextQueryId++,
      createdAt: "刚刚",
      ...item,
    });
  }

  return {
    messages,
    queryHistory,
    resetForChapter,
    askToken,
    askSentence,
    askQuestion,
  };
}
