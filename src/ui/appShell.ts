export type PrimaryRouteName = "library" | "dictionary" | "history" | "settings" | "about";

export function resolveActiveNav(
  routeName: string | symbol | null | undefined,
): PrimaryRouteName | "" {
  if (routeName === "reader") return "library";
  if (routeName === "translate" || routeName === "projects") return "library";
  if (
    routeName === "library" ||
    routeName === "dictionary" ||
    routeName === "history" ||
    routeName === "settings" ||
    routeName === "about"
  )
    return routeName;
  return "";
}

export const TOPBAR_MENU_COMMANDS = {
  file: ["import-books"],
  view: ["library", "dictionary", "history", "settings", "toggle-theme"],
  help: ["resources", "about"],
} as const;
