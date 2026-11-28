export type PrimaryRouteName = "library" | "history" | "settings" | "about";

const PRIMARY: readonly string[] = ["library", "history", "settings", "about"];

export function resolveActiveNav(
  routeName: string | symbol | null | undefined,
): PrimaryRouteName | "" {
  if (routeName === "reader" || routeName === "translate") return "library";
  return typeof routeName === "string" && PRIMARY.includes(routeName)
    ? (routeName as PrimaryRouteName)
    : "";
}

export const TOPBAR_MENU_COMMANDS = {
  file: ["import-books"],
  view: ["library", "history", "settings", "toggle-theme"],
  help: ["resources", "about"],
} as const;
