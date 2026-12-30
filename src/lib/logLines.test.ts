import { expect, it } from "vitest";
import { parseLog } from "./logLines";

it("strips colour codes, numbers the lines and finds errors and warnings", () => {
  expect(parseLog("\x1b[31mERROR\x1b[0m boom\r\nWarning: old\nready\n")).toEqual([
    { number: 1, text: "ERROR boom", level: "error" },
    { number: 2, text: "Warning: old", level: "warn" },
    { number: 3, text: "ready", level: null },
  ]);
  expect(parseLog("")).toEqual([]);
});
