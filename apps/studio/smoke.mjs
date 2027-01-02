import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as wait } from "node:timers/promises";

const [app, cli, notices, version] = process.argv.slice(2);
if (![app, cli, notices, version].every(Boolean)) throw new Error("usage: node smoke.mjs APP CLI LIBRARIES.txt VERSION");
if (readFileSync(app).includes(Buffer.from("--remote-debugging-port"))) throw new Error("the package enables remote debugging");
if (execFileSync(cli, ["--version"], { encoding: "utf8" }).trim() !== `zesty-fault-proxy ${version}`) throw new Error("the packaged CLI has the wrong version");
if (/studio/i.test(execFileSync(cli, ["--help"], { encoding: "utf8" }))) throw new Error("the packaged CLI help still names Studio");
if (statSync(notices).size === 0) throw new Error("the package has no library notices");

const own = mkdtempSync(join(tmpdir(), "zesty-studio-smoke-"));
const env = { ...process.env, FAULT_PROXY_HOME: join(own, "zesty"), FAULT_PROXY_CONTROL: "127.0.0.1:8991" };
let studio;
try {
  execFileSync(cli, ["start", "--port", "8992"], { env, stdio: "pipe", timeout: 15000 });
  execFileSync(cli, ["status"], { env, stdio: "pipe", timeout: 10000 });
  const command = process.platform === "linux" ? "dbus-run-session" : app;
  const args = process.platform === "linux" ? ["--", "xvfb-run", "-a", app] : [];
  studio = spawn(command, args, { detached: process.platform !== "win32", env, stdio: "ignore" });
  await new Promise((resolve, reject) => {
    studio.once("spawn", resolve);
    studio.once("error", reject);
  });
  await wait(5000);
  if (studio.exitCode !== null) throw new Error(`Zesty exited during startup (${studio.exitCode})`);
  execFileSync(cli, ["status"], { env, stdio: "pipe", timeout: 10000 });
  console.log("Zesty stayed open and its isolated zesty answered status.");
} finally {
  if (studio?.pid && studio.exitCode === null) {
    try {
      if (process.platform === "win32") studio.kill();
      else process.kill(-studio.pid, "SIGTERM");
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
    await Promise.race([new Promise(resolve => studio.once("close", resolve)), wait(3000)]);
  }
  try { execFileSync(cli, ["stop"], { env, stdio: "ignore", timeout: 10000 }); } catch {}
  finally { rmSync(own, { recursive: true, force: true }); }
}
