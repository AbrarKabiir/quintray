import { useRef } from 'react';
import { TOOLS, type Tool } from '../scene/seasons';
import { TOOL_NAMES } from '../words';

interface Props {
  tool: Tool;
  onOpen: (tool: Tool) => void;
}

/** The five tools as words. Everything the house does can be done here, by keyboard as well. */
export function Menu({ tool, onOpen }: Props) {
  const buttons = useRef<Partial<Record<Tool, HTMLButtonElement | null>>>({});

  const keys = (event: React.KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    const end = { Home: 0, End: TOOLS.length - 1 }[event.key];
    if (step === undefined && end === undefined) return;
    event.preventDefault();
    const at = end ?? (TOOLS.indexOf(tool) + (step ?? 0) + TOOLS.length) % TOOLS.length;
    const next = TOOLS[at] ?? tool;
    onOpen(next);
    buttons.current[next]?.focus();
  };

  return (
    <nav aria-label="Tools" className="menu" onKeyDown={keys}>
      {TOOLS.map((name) => (
        <button
          key={name}
          type="button"
          ref={(button) => {
            buttons.current[name] = button;
          }}
          aria-current={name === tool ? 'true' : undefined}
          onClick={() => onOpen(name)}
        >
          {TOOL_NAMES[name]}
        </button>
      ))}
    </nav>
  );
}
