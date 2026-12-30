const openDialogs: HTMLElement[] = [];

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, [tabindex]:not([tabindex="-1"])';

/** Attachment for a modal dialog: Escape closes it, focus moves in, stays inside and goes back. */
export function dialogFocus(onClose: () => void) {
  return (node: HTMLElement) => {
    const opener = document.activeElement as HTMLElement | null;
    openDialogs.push(node);
    if (!node.contains(opener)) node.focus();

    function onKeydown(e: KeyboardEvent) {
      if (openDialogs[openDialogs.length - 1] !== node || e.defaultPrevented) return;
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key !== "Tab") return;
      const items = [...node.querySelectorAll<HTMLElement>(FOCUSABLE)];
      const first = items[0] ?? node;
      const last = items[items.length - 1] ?? node;
      const active = document.activeElement;
      const outside = !node.contains(active) || active === node;
      if (e.shiftKey ? outside || active === first : !node.contains(active) || active === last) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      }
    }

    // On window, because focus falls back to the body when the focused button disappears.
    window.addEventListener("keydown", onKeydown);
    return () => {
      window.removeEventListener("keydown", onKeydown);
      openDialogs.splice(openDialogs.indexOf(node), 1);
      if (opener?.isConnected && !node.contains(opener)) opener.focus();
    };
  };
}
