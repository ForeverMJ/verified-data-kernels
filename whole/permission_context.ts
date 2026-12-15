// A loaded-permission mismatch identifies named objects in the accepted seed.
// Include their declarations and nearby macro definitions for an edit-only repair.
export function permissionContext(source: string, diagnostic: string): string | undefined {
  const message = diagnostic.split("\n").find(line => line.startsWith("ValueError: loaded data permissions differ: "))
  if (!message) return
  const names = [...message.matchAll(/'([A-Za-z_]\w*)': \{'original': '[rwx-]{3}', 'candidate': '[rwx-]{3}'\}/g)]
    .map(match => match[1])
  if (!names.length) return
  const lines = source.split("\n")
  const keep = new Set<number>()
  for (const name of names) {
    const symbol = new RegExp("\\b" + name + "\\b")
    const first = lines.findIndex(line => symbol.test(line))
    if (first < 0) return
    for (let i = Math.max(0, first - 24); i < Math.min(lines.length, first + 10); i++) keep.add(i)
  }
  if (keep.size > 200) return
  const selected = [...keep].sort((a,b) => a-b)
  return selected.map((line,i) => (i && selected[i-1] + 1 !== line ? "…\n" : "") + lines[line]).join("\n")
}
