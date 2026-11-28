// 「整理结构」的扫描与提案：本地识别 Markdown 记号（不花钱），挑出像标题的短行交给 AI 判断，
// 再把用户对每行的选择换成行级编辑（见 lineEdits）。
import type { StructureTaskRequest } from "../../../api/ai";
import { parseNumbered } from "./draftPlan";
import type { ChapterLine, LineAction } from "./lineEdits";

export type LineChoice = "heading" | "body" | "delete" | "skip";

export type ProposalGroup =
  "md-heading" | "md-comment" | "md-quote" | "md-inline" | "ai-heading" | "ai-noise";

export interface LineProposal {
  lineId: string;
  /** The line as it is now. */
  text: string;
  /** The line with Markdown marks removed; equal to `text` when there are none, empty if nothing is left. */
  cleaned: string;
  /** Heading level implied by the marks (`##` → 2). */
  level: number | null;
  group: ProposalGroup;
  suggestion: LineChoice;
}

/** Candidates sent to the model per request (the backend accepts up to 120). */
export const STRUCTURE_BATCH = 100;
const MAX_HEADING_CHARS = 30;
/** A line ending like a sentence, a quotation or a list item is body text, not a heading. */
const SENTENCE_END = /[。！？!?…—―」』）)\]】〉》．.,，、：:；;]$/u;

function stripInline(text: string): string {
  return text
    .replace(/\*\*(.+?)\*\*/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .trim();
}

/** Lines carrying Markdown marks (TXT exported from Markdown, OCR pipelines, etc.). */
export function detectMarkdown(lines: ChapterLine[]): LineProposal[] {
  const proposals: LineProposal[] = [];
  for (const line of lines) {
    if (line.annotated) continue;
    const text = line.text.trim();
    const propose = (
      group: ProposalGroup,
      cleaned: string,
      suggestion: LineChoice,
      level: number | null = null,
    ) =>
      proposals.push({
        lineId: line.id,
        text: line.text,
        cleaned,
        level,
        group,
        suggestion: cleaned ? suggestion : "delete",
      });
    const heading = text.match(/^(#{1,6})\s+(.*?)\s*#*$/);
    const quote = text.match(/^>\s?(.*)$/);
    if (heading) propose("md-heading", stripInline(heading[2]), "heading", heading[1].length);
    else if (/^<!--[\s\S]*-->$/.test(text)) propose("md-comment", "", "delete");
    else if (quote) propose("md-quote", stripInline(quote[1]), "body");
    else if (stripInline(text) !== text) propose("md-inline", stripInline(text), "body");
  }
  return proposals;
}

/** Short stand-alone lines that rules cannot tell apart: headings, epigraphs, names, OCR debris. */
export function headingCandidates(
  lines: ChapterLine[],
  exclude: ReadonlySet<string>,
): ChapterLine[] {
  return lines.filter((line) => {
    const text = line.text.trim();
    return (
      line.alone &&
      line.blockType === "paragraph" &&
      !line.annotated &&
      !exclude.has(line.id) &&
      text.length > 0 &&
      text.length <= MAX_HEADING_CHARS &&
      !SENTENCE_END.test(text)
    );
  });
}

export function structureRequest(
  lines: ChapterLine[],
  candidates: ChapterLine[],
  options: Pick<StructureTaskRequest, "requestId" | "sourceLang" | "title">,
): StructureTaskRequest {
  const index = new Map(lines.map((line, i) => [line.id, i]));
  return {
    kind: "structure",
    ...options,
    lines: candidates.map((candidate) => {
      const at = index.get(candidate.id)!;
      return {
        text: candidate.text,
        before: lines[at - 1]?.text ?? null,
        after: lines[at + 1]?.text ?? null,
      };
    }),
  };
}

/** Turn the model's "[n] heading|noise|body" answer into proposals; body lines need none. */
export function labelledProposals(candidates: ChapterLine[], answer: string): LineProposal[] {
  const labels = parseNumbered(answer);
  return candidates.flatMap((line, index): LineProposal[] => {
    const label = labels
      .get(index + 1)
      ?.match(/\b(heading|noise|body)\b/i)?.[1]
      .toLowerCase();
    if (label !== "heading" && label !== "noise") return [];
    const heading = label === "heading";
    return [
      {
        lineId: line.id,
        text: line.text,
        cleaned: line.text.trim(),
        level: null,
        group: heading ? "ai-heading" : "ai-noise",
        suggestion: heading ? "heading" : "delete",
      },
    ];
  });
}

/** A line with nothing left after cleaning can only be deleted or left alone. */
export function choiceAllowed(proposal: LineProposal, choice: LineChoice): boolean {
  return choice === "delete" || choice === "skip" || proposal.cleaned !== "";
}

export function choicesToActions(
  proposals: LineProposal[],
  choices: ReadonlyMap<string, LineChoice>,
): Map<string, LineAction> {
  const actions = new Map<string, LineAction>();
  for (const proposal of proposals) {
    const choice = choices.get(proposal.lineId) ?? "skip";
    if (!choiceAllowed(proposal, choice)) continue;
    const text = proposal.cleaned !== proposal.text ? { text: proposal.cleaned } : {};
    if (choice === "delete") actions.set(proposal.lineId, { kind: "delete" });
    else if (choice === "heading")
      actions.set(proposal.lineId, { kind: "heading", level: proposal.level, ...text });
    else if (choice === "body" && "text" in text)
      actions.set(proposal.lineId, { kind: "text", text: proposal.cleaned });
  }
  return actions;
}
