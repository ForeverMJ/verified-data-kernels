// The model returns text only. The trusted parent builds and verifies that text.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { tmpdir } from "node:os"

const [boulder, work, promptFile, timeoutArg] = Bun.argv.slice(2)
if (!boulder || !work || !promptFile) throw new Error("expected BOULDER_REPO WORK PROMPT_FILE")
const { runTree } = await import(join(resolve(boulder), "src/orchestrator/agentLifecycle.ts"))
const bin = process.env.OPENCODE_BIN
if (!bin) throw new Error("supply an absolute path to the native OpenCode executable")
const model = process.env.MIGRATION_MODEL ?? "opencode-go/beam-free"
const timeoutMs = Number(timeoutArg ?? 90000)
if (!Number.isSafeInteger(timeoutMs) || timeoutMs <= 0) throw Error("invalid worker timeout")
const root = mkdtempSync(join(tmpdir(), "formal-opencode-"))
const data = join(root, "data/opencode")
mkdirSync(data, { recursive: true })
const auth = join(process.env.HOME!, ".local/share/opencode/auth.json")
if (existsSync(auth)) symlinkSync(auth, join(data, "auth.json"))
const config = { model, plugin: [], mcp: {}, instructions: [], share: "disabled", permission: { "*": "deny" }, enabled_providers: [model.split("/")[0]] }
const env = {
  // The capped xxHash repair shares a 2 GiB cgroup with Boulder. Give
  // JavaScriptCore a smaller GC sizing hint than the WSL host's RAM.
  ...(process.env.XXHASH_MIRI_ROOT ? { BUN_JSC_forceRAMSize: "536870912" } : {}),
  HOME: root, XDG_DATA_HOME: join(root, "data"), XDG_CONFIG_HOME: join(root, "config"),
  XDG_CACHE_HOME: join(root, "cache"), XDG_STATE_HOME: join(root, "state"),
  OPENCODE_CONFIG_DIR: join(root, "config/opencode"), OPENCODE_CONFIG_CONTENT: JSON.stringify(config),
  OPENCODE_DISABLE_AUTOUPDATE: "1", OPENCODE_DISABLE_CLAUDE_CODE: "1",
}
mkdirSync(work, { recursive: true })
const prompt = readFileSync(promptFile, "utf8")
const args = ["run", "--pure", "--format", "json", "--dir", resolve(work), "-m", model]
// Linux limits one argv element to 128 KiB. OpenCode accepts a complete message
// on stdin. Pass paths as separate argv elements and never interpolate source into shell code.
const piped = Buffer.byteLength(prompt) > 100000
const result = await runTree({
  command: piped ? "/bin/bash" : bin,
  args: piped ? ["-c", 'exec "$@" < "$0"', resolve(promptFile), bin, ...args] : [...args, prompt],
  cwd: resolve(work), env, timeoutMs,
})
writeFileSync(join(work, "events.ndjson"), result.stdout)
writeFileSync(join(work, "stderr.log"), result.stderr)
console.log(JSON.stringify({model, pure: true, exit: result.exitCode, timeout: result.timedOut,
  strays: result.straysAfter, durationMs: result.durationMs, config}))
rmSync(root, { recursive: true, force: true })
process.exitCode = result.exitCode || Number(result.timedOut)
