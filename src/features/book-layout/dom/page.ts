import type { BookPage, PageGeometry } from "../model/types";
import type { MeasuredDocument } from "./measureDocument";
import { renderContent } from "./content";

export function renderPageBody(
  page: BookPage,
  layout: MeasuredDocument,
  geometry: PageGeometry,
  assetUrl: (path: string) => string,
): DocumentFragment {
  const body = document.createDocumentFragment();
  const context = { notes: layout.notes, gridStep: geometry.gridStep, assetUrl };
  for (const unit of page.units) {
    const item = layout.content.get(unit.unitId)!;
    const wrapper = document.createElement("div");
    wrapper.className = "book-page-unit";
    wrapper.style.top = `${unit.top}px`;
    wrapper.style.width = `${item.width}px`;
    wrapper.style.transform = `scale(${unit.scale * item.baseScale})`;
    wrapper.append(renderContent(item.content, context));
    body.append(wrapper);
  }
  return body;
}

export function renderPageNotes(page: BookPage, layout: MeasuredDocument): DocumentFragment {
  const notes = document.createDocumentFragment();
  for (const fragment of page.notes) {
    const note = layout.notes.find((item) => item.id === fragment.noteId)!;
    const measured = layout.measuredNotes.find((item) => item.id === fragment.noteId)!;
    const row = document.createElement("div");
    row.className = "book-footnote-row";
    row.dataset.noteId = note.id;
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.noteId = note.id;
    button.textContent = `${note.number}${fragment.continued ? "续" : ""}`;
    button.setAttribute("aria-label", `注释 ${note.number}${fragment.continued ? "（续）" : ""}`);
    const text = document.createElement("p");
    text.className = "book-footnote-text";
    text.textContent = note.text.slice(
      measured.lines[fragment.startLine].start,
      measured.lines[fragment.endLine - 1].end,
    );
    row.append(button, text);
    notes.append(row);
  }
  return notes;
}
