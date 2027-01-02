import assert from "node:assert/strict";
import test from "node:test";
import { where } from "../src/here.ts";

test("desktop words name the host system", () => {
  assert.deepEqual(where("MacIntel"), { mac: true, HERE: "this Mac", BAR: "the menu bar" });
  assert.deepEqual(where("Linux x86_64"), { mac: false, HERE: "this computer", BAR: "the top bar" });
  assert.deepEqual(where("Win32"), { mac: false, HERE: "this computer", BAR: "the system tray" });
});
