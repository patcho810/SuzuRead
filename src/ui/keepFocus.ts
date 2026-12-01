/**
 * For toolbar `mousedown`: a mouse click must not move keyboard focus onto the button,
 * where a later Enter / Space would trigger it again, nor blur the text being edited.
 * The click itself and Tab navigation are unaffected.
 */
export function keepFocus(event: MouseEvent) {
  if ((event.target as Element).closest("button")) event.preventDefault();
}
