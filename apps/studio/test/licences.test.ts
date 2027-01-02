import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";

test("the shipped web fonts and their licence texts are in the package notices", () => {
  const notices = execFileSync(process.execPath, ["licences.mjs"], { encoding: "utf8" });
  assert.match(notices, /@fontsource-variable\/source-code-pro [^:]+: OFL-1\.1/);
  assert.match(notices, /allo-font [^:]+: OFL-1\.1/);
  assert.match(notices, /SIL OPEN FONT LICENSE Version 1\.1/);
  assert.match(notices, /Copyright 2010, 2012 Adobe Systems Incorporated/);
  assert.match(notices, /Copyright 2026 Josh Puckett/);
});
