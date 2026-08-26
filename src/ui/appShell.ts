export type PrimaryRouteName = "library" | "projects" | "history" | "settings" | "about";

export function resolveActiveNav(
  routeName: string | symbol | null | undefined,
): PrimaryRouteName | "" {
  if (routeName === "reader") return "library";
  if (routeName === "translate") return "projects";
  if (
    routeName === "library" ||
    routeName === "projects" ||
    routeName === "history" ||
    routeName === "settings" ||
    routeName === "about"
  )
    return routeName;
  return "";
}

export const TOPBAR_MENU_COMMANDS = {
  file: ["import-books"],
  view: ["library", "projects", "history", "settings", "toggle-theme"],
  help: ["resources", "about"],
} as const;
