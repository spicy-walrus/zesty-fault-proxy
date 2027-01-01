import assert from "node:assert/strict";
import { test } from "node:test";
import { asBuilt } from "../src/dock.ts";

test("as it comes, the Dock keeps the icon the app was built with", () => {
  assert.equal(asBuilt({ mood: "dark", edition: "orange" }), true);
  for (const other of [{ mood: "dark", edition: "lime" }, { mood: "rust", edition: "orange" }, { mood: "dark", edition: "orange", pair: ["cream", "dark"] as [string, string] }]) assert.equal(asBuilt(other), false, JSON.stringify(other));
});
