import { describe, expect, it } from "vitest";
import {
  READER_PANEL_DEFAULT_WIDTH,
  READER_PANEL_MAX_WIDTH,
  READER_PANEL_MIN_WIDTH,
  clampReaderPanelWidth,
} from "./readerPanelSizing";

describe("reader panel sizing", () => {
  it("uses one boundary rule for stored, dragged and keyboard widths", () => {
    expect(clampReaderPanelWidth(100)).toBe(READER_PANEL_MIN_WIDTH);
    expect(clampReaderPanelWidth(900)).toBe(READER_PANEL_MAX_WIDTH);
    expect(clampReaderPanelWidth("348.6")).toBe(349);
    expect(clampReaderPanelWidth("invalid")).toBe(READER_PANEL_DEFAULT_WIDTH);
  });
});
