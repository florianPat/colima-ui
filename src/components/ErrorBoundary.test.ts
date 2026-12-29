import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import ErrorBoundary from "./ErrorBoundary.svelte";

const children = createRawSnippet(() => ({ render: () => "<p>the app</p>" }));

describe("ErrorBoundary", () => {
  it("keeps the app for a ResizeObserver loop message and replaces it for a real error", async () => {
    render(ErrorBoundary, { children });

    for (const message of [
      "ResizeObserver loop completed with undelivered notifications.",
      "ResizeObserver loop limit exceeded",
    ]) {
      window.dispatchEvent(new ErrorEvent("error", { message }));
    }
    await tick();
    expect(screen.queryByText("the app")).not.toBeNull();

    window.dispatchEvent(new ErrorEvent("error", { message: "boom" }));
    await tick();
    expect(screen.queryByText("the app")).toBeNull();
  });
});
