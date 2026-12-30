import { afterEach, expect, it, vi } from "vitest";
import { fireEvent } from "@testing-library/svelte";
import { dialogFocus } from "./dialogFocus";

afterEach(() => { document.body.replaceChildren(); });

function button(id: string) {
  const node = document.createElement("button");
  node.id = id;
  return node;
}

function dialog(...children: Node[]) {
  const node = document.createElement("div");
  node.tabIndex = -1;
  node.append(...children);
  document.body.append(node);
  return node;
}

it("keeps Tab inside and gives the focus back", async () => {
  const opener = button("opener");
  document.body.append(opener);
  opener.focus();
  const node = dialog(button("a"), button("b"));
  const close = dialogFocus(() => {})(node);
  expect(node).toHaveFocus();

  await fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
  expect(document.getElementById("b")).toHaveFocus();
  await fireEvent.keyDown(window, { key: "Tab" });
  expect(document.getElementById("a")).toHaveFocus();

  close();
  expect(opener).toHaveFocus();
});

it("lets Escape close only the topmost dialog", async () => {
  const lower = vi.fn();
  const upper = vi.fn();
  const closeLower = dialogFocus(lower)(dialog());
  const closeUpper = dialogFocus(upper)(dialog());

  await fireEvent.keyDown(window, { key: "Escape" });
  expect(upper).toHaveBeenCalledOnce();
  expect(lower).not.toHaveBeenCalled();

  closeUpper();
  await fireEvent.keyDown(window, { key: "Escape" });
  expect(lower).toHaveBeenCalledOnce();
  closeLower();
});
