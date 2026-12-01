import type { Block } from "../../../types/srpkg";

/**
 * The block as shown with word lookup off. Sentences are views, not copies: copying would
 * read every translation, so editing one would rebuild (and re-render) the whole chapter.
 */
export function withoutTokens(block: Block): Block {
  return {
    ...block,
    sentences: block.sentences.map(
      (sentence) =>
        new Proxy(sentence, {
          get: (target, key, receiver) =>
            key === "tokens" ? [] : Reflect.get(target, key, receiver),
        }),
    ),
  };
}
