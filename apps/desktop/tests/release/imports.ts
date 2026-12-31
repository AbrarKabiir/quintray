import { readFileSync } from 'node:fs';

/**
 * Libraries that every Windows 10 and 11 has. The ones for Visual C++ are not among them, although
 * they are on nearly every PC of a programmer. That is how a missing one stays unseen.
 */
const IN_WINDOWS = new Set(
  `advapi32 avicap32 avrt bcrypt bcryptprimitives combase comctl32 comdlg32 crypt32 cryptbase
  d2d1 d3d11 dbghelp dnsapi dwmapi dwrite dxgi gdi32 gdiplus imm32 iphlpapi kernel32 msimg32
  ncrypt ntdll ole32 oleaut32 opengl32 powrprof propsys psapi rpcrt4 secur32 setupapi shell32
  shlwapi ucrtbase urlmon user32 userenv uxtheme version wininet winmm winspool wldap32 ws2_32
  xmllite`
    .split(/\s+/)
    .map((name) => `${name}.dll`),
);

export const isInWindows = (library: string) =>
  library.startsWith('api-ms-win-') || IN_WINDOWS.has(library);

/** The libraries that a program cannot start without, from its import table. */
export function imports(file: string): string[] {
  const bytes = readFileSync(file);
  const header = bytes.readUInt32LE(0x3c);
  const sections = bytes.readUInt16LE(header + 6);
  const options = header + 24;
  const is64 = bytes.readUInt16LE(options) === 0x20b;
  const table = bytes.readUInt32LE(options + (is64 ? 112 : 96) + 8);
  const firstSection = options + bytes.readUInt16LE(header + 20);

  // The table speaks of places in memory. The sections tell where these are in the file.
  const place = (address: number): number => {
    for (let i = 0; i < sections; i++) {
      const at = firstSection + 40 * i;
      const start = bytes.readUInt32LE(at + 12);
      const size = Math.max(bytes.readUInt32LE(at + 8), bytes.readUInt32LE(at + 16));
      if (address >= start && address < start + size) {
        return address - start + bytes.readUInt32LE(at + 20);
      }
    }
    throw new Error(`${file} has an address outside of its sections`);
  };

  const found: string[] = [];
  if (table === 0) return found;
  for (let at = place(table); ; at += 20) {
    const name = bytes.readUInt32LE(at + 12);
    if (name === 0) return found;
    const from = place(name);
    found.push(bytes.toString('latin1', from, bytes.indexOf(0, from)).toLowerCase());
  }
}
