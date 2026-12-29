import { execFileSync } from 'node:child_process';
import { cpus } from 'node:os';

export interface Running {
  id: number;
  name: string;
  /** Seconds of processor time since it started. */
  cpu: number;
  /** Megabytes that belong to this process alone. */
  memory: number;
}

// Every process below one, found by following the parent numbers.
const TREE = `
$all = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,KernelModeTime,UserModeTime
$private = @{}
Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,WorkingSetPrivate |
  ForEach-Object { $private[[int]$_.IDProcess] = $_.WorkingSetPrivate }
$found = @($all | Where-Object ProcessId -eq ROOT)
$next = $found
while ($next.Count -gt 0) {
  $ids = $next.ProcessId
  $next = @($all | Where-Object { $ids -contains $_.ParentProcessId -and $found.ProcessId -notcontains $_.ProcessId })
  $found += $next
}
ConvertTo-Json -Compress @($found | ForEach-Object { @{
  id = $_.ProcessId; name = $_.Name
  cpu = ($_.KernelModeTime + $_.UserModeTime) / 1e7
  memory = [math]::Round($private[[int]$_.ProcessId] / 1MB, 1)
} })`;

/** The program, its WebView2 processes and any engine it started. */
export function family(root: number): Running[] {
  const said = execFileSync(
    'powershell',
    ['-NoProfile', '-Command', TREE.replace('ROOT', String(root))],
    { encoding: 'utf8' },
  );
  return JSON.parse(said);
}

/** Processor use of the whole family while `seconds` pass, as Task Manager shows it. */
export async function processorShare(root: number, seconds: number): Promise<number> {
  const total = () => family(root).reduce((sum, p) => sum + p.cpu, 0);
  const from = total();
  const start = performance.now();
  await new Promise((done) => setTimeout(done, seconds * 1000));
  const used = total() - from;
  return (used / ((performance.now() - start) / 1000) / cpus().length) * 100;
}
