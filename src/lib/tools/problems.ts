/** Turn tool output (tsc, eslint, svelte-check, cargo, generic `file:line:col: message`) into a Problems list. No language server is involved. */
export interface Problem { severity: 'error' | 'warning' | 'info'; message: string; path: string; line: number; col: number; source: string; code?: string }
const sev = (s: string): Problem['severity'] => (/^err/i.test(s) ? 'error' : /^warn/i.test(s) ? 'warning' : 'info');
const norm = (p: string) => p.trim().replace(/^["']|["']$/g, '').replace(/\\/g, '/').replace(/^\.\//, '');
export function parseProblems(text: string, source: string): Problem[] {
  const out: Problem[] = []; const lines = text.split('\n'); let eslintFile = ''; let pendingRust: { severity: Problem['severity']; message: string; code?: string } | null = null;
  for (const raw of lines) {
    const line = raw.replace(/\r$/, ''); let m: RegExpMatchArray | null;
    if ((m = line.match(/^(.+?)\((\d+),(\d+)\):\s*(error|warning)\s+(TS\d+):\s*(.*)$/))) { out.push({ severity: sev(m[4]), message: m[6], path: norm(m[1]), line: +m[2], col: +m[3], source, code: m[5] }); continue; }
    if ((m = line.match(/^(?:ERROR|WARNING)\s+"?([^"\s]+)"?\s+(\d+):(\d+)\s+"(.*)"$/))) { out.push({ severity: sev(line), message: m[4], path: norm(m[1]), line: +m[2], col: +m[3], source }); continue; }
    if ((m = line.match(/^\s*-->\s+(.+?):(\d+):(\d+)\s*$/)) && pendingRust) { out.push({ ...pendingRust, path: norm(m[1]), line: +m[2], col: +m[3], source }); pendingRust = null; continue; }
    if ((m = line.match(/^(error|warning)(?:\[(E\d+)\])?:\s+(.*)$/)) && !/aborting due to|could not compile/.test(line)) { pendingRust = { severity: sev(m[1]), message: m[3], code: m[2] }; continue; }
    if ((m = line.match(/^(\/?[^\s:()]+\.[A-Za-z0-9]+|[A-Za-z]:[^\s:]+\.[A-Za-z0-9]+):(\d+):(\d+):\s*(error|warning|note|info)?[:\s]*(.*)$/))) { out.push({ severity: m[4] ? sev(m[4]) : 'error', message: m[5] || m[4] || 'Problem', path: norm(m[1]), line: +m[2], col: +m[3], source }); continue; }
    if (/^\S.*\.[A-Za-z0-9]+$/.test(line) && !/^\s/.test(line) && /[\\/]/.test(line)) { eslintFile = norm(line); continue; }
    if (eslintFile && (m = line.match(/^\s+(\d+):(\d+)\s+(error|warning)\s+(.*?)(?:\s{2,}(\S+))?$/))) { out.push({ severity: sev(m[3]), message: m[4], path: eslintFile, line: +m[1], col: +m[2], source, code: m[5] }); continue; }
  }
  return out;
}
