/** Source line endings consume one transition; additional breaks are blank lines. */
export function blankSourceLines(whitespace: string, startsChapter = false): number {
  const newlines = whitespace.split("\n").length - 1;
  return Math.max(0, newlines - (startsChapter ? 0 : 1));
}
