import { describe, expect, it } from "vitest";
import { resolveActiveNav, TOPBAR_MENU_COMMANDS } from "./appShell";

describe("application shell navigation", () => {
  it("keeps child workspaces associated with their parent navigation item", () => {
    expect(resolveActiveNav("reader")).toBe("library");
    expect(resolveActiveNav("translate")).toBe("library");
    expect(resolveActiveNav("projects")).toBe("library");
    expect(resolveActiveNav("dictionary")).toBe("dictionary");
    expect(resolveActiveNav("settings")).toBe("settings");
    expect(resolveActiveNav("about")).toBe("about");
    expect(resolveActiveNav("missing")).toBe("");
  });

  it("only exposes effective topbar menus", () => {
    expect(TOPBAR_MENU_COMMANDS.file).toEqual(["import-books"]);
    expect(TOPBAR_MENU_COMMANDS).not.toHaveProperty("edit");
    expect(TOPBAR_MENU_COMMANDS.help).toContain("about");
  });
});
