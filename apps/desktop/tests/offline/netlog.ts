import { readFileSync } from 'node:fs';

/** The own log of the browser engine. It has every request, lookup and connection. */
export interface NetLog {
  /** Requests that stay in the program. If there are none, the log was not read correctly. */
  inside: string[];
  /** Everything that wanted to leave this PC, or ask somebody else for an address. */
  outside: string[];
}

// The names in the log, and the part of the event that says where it goes.
const GOES_TO: Record<string, string> = {
  CORS_REQUEST: 'url',
  URL_REQUEST_START_JOB: 'url',
  HOST_RESOLVER_MANAGER_JOB: 'host',
  DNS_TRANSACTION: 'hostname',
  TCP_CONNECT_ATTEMPT: 'address',
  UDP_CONNECT: 'address',
};

const isInside = (to: string) => {
  if (/^(data|blob|devtools|edge|chrome|about):/.test(to)) return true;
  const host = /^\w+:/.test(to) && to.includes('//') ? new URL(to).hostname : to;
  return /(^|\.)localhost(:\d+)?$|^127\.|^\[::1\]/.test(host);
};

export function readNetLog(file: string): NetLog {
  const [first = '', ...lines] = readFileSync(file, 'utf8').split('\n');
  const { logEventTypes } = JSON.parse(`${first.replace(/,\s*$/, '')}}`).constants;
  const names = new Map(Object.entries(logEventTypes).map(([name, number]) => [number, name]));
  const inside = new Set<string>();
  const outside = new Set<string>();
  for (const line of lines) {
    if (!line.startsWith('{')) continue;
    // The last line is cut off when the program was killed.
    let event: { type: number; params?: Record<string, unknown> };
    try {
      event = JSON.parse(line.replace(/,\s*$/, ''));
    } catch {
      continue;
    }
    const name = names.get(event.type) ?? '';
    const to = event.params?.[GOES_TO[name] ?? ''];
    if (to === undefined) continue;
    (isInside(String(to)) ? inside : outside).add(`${name} ${to}`);
  }
  return { inside: [...inside], outside: [...outside] };
}
