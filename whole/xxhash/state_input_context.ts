// A gate diagnostic for state-backed input selects the two macro expansions
// together so a repair can preserve the ordering and types of both widths.
export function stateInputContext(seed: string, upstream: string, diagnostic: string): string | undefined {
  if (!/XXH32_update\/XXH64_update|Classic xxHash update disagrees/.test(diagnostic)) return
  const stateTypes = seed.match(/#\[repr\(C\)\]\s*pub struct XXH32_state_s\s*\{[\s\S]*?pub type XXH64_state_t[^;]+;/)?.[0]
  const legacy = seed.match(/^macro_rules! legacy \{[\s\S]*?^legacy!\(\s*XXH64_state_t,[\s\S]*?^\);/m)?.[0]
  const functions = ["32", "64"].flatMap(width =>
    ["consumeLong", "update"].map(name =>
      upstream.match(new RegExp("^XXH" + width + "_" + name + "\\s*\\([^;]*?\\)\\s*\\{[\\s\\S]*?^\\}", "m"))?.[0]))
  if (!stateTypes || !legacy || functions.some(fn => !fn)) return
  return "Repair the shared classic streaming update on the pinned Linux x86-64 ABI. Preserve C ordering for all defined state-backed and disjoint inputs. Miri checks the caller's raw pointer aliases.\nPinned C:\n" +
    functions.join("\n") + "\nRust state layouts and legacy macro with both invocations:\n" + stateTypes + "\n" + legacy
}
