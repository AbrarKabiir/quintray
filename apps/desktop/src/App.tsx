import { domAnimation, LazyMotion, MotionConfig } from 'motion/react';
import { lazy, memo, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { Air } from './air/Air';
import { Convert } from './convert/Convert';
import { useBelt, useConvert } from './convert/useConvert';
import type { Core, Start } from './core/core';
import type { Does } from './palette/commands';
import { Palette } from './palette/Palette';
import { DarkRoom } from './panel/DarkRoom';
import { focusMain } from './panel/useKeepFocus';
import { airOf, isBright, type Season, type Tool } from './scene/seasons';
import { Header } from './shell/Header';
import { Menu } from './shell/Menu';
import { Skies } from './shell/Skies';
import { ToolName } from './shell/ToolName';
import { usePanelWidth } from './shell/usePanelWidth';
import { useStill } from './shell/useStill';
import { TOOL_NAMES } from './words';

// The controls come first. The house may arrive after them, never before.
const House = lazy(() => import('./scene/House').then((file) => ({ default: memo(file.House) })));

const BUILT = ['convert'] as const;

export function App({ core, start }: { core: Core; start: Start }) {
  const [tool, setTool] = useState<Tool>('convert');
  const [season, setSeason] = useState<Season>(start.settings.season);
  const [asking, setAsking] = useState(false);
  // Files can be dropped or pasted in every room. Their own room opens.
  const convert = useConvert(
    core,
    useCallback(() => {
      setTool('convert');
      setAsking(false);
    }, []),
  );
  const files = useBelt(convert.rows);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      // By its place too, because a Bangla keyboard has no K there.
      const isK = event.key.toLowerCase() === 'k' || event.code === 'KeyK';
      if (!isK || !(event.ctrlKey || event.metaKey)) return;
      event.preventDefault();
      setAsking((now) => !now);
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, []);

  const carryOut = (does: Does) => {
    setAsking(false);
    if (does.is === 'season') return setSeason(does.season);
    if (does.is === 'convert') convert.does.want(does.kind, does.to);
    else setTool(does.tool);
    // The panel has something new, so the person goes on there.
    requestAnimationFrame(focusMain);
  };
  const still = useStill();
  const panel = usePanelWidth();
  const chimney = useRef({ x: 0.4, y: 0.3 });

  const look = [
    isBright(tool, season) && 'bright',
    still && 'still',
    convert.over && 'over',
    season,
    'app',
  ];
  return (
    <LazyMotion features={domAnimation} strict>
      <MotionConfig reducedMotion={still ? 'always' : 'never'} skipAnimations={still}>
        <div className={look.filter(Boolean).join(' ')}>
          <Header season={season} onSeason={setSeason} onAsk={() => setAsking(true)} />
          <Skies tool={tool} season={season} />
          <ToolName name={TOOL_NAMES[tool]} panel={panel} />
          <Air kind={airOf(tool, season)} busy={convert.busy} still={still} chimney={chimney} />
          <Suspense>
            <House
              tool={tool}
              season={season}
              built={BUILT}
              files={files}
              busy={convert.busy}
              still={still}
              panel={panel}
              chimney={chimney}
              onOpen={setTool}
            />
          </Suspense>
          <div className="shade" />
          <div className="dock">
            <Menu tool={tool} onOpen={setTool} />
          </div>
          {tool === 'convert' ? (
            <Convert convert={convert} season={season} folder={start.settings.folder} />
          ) : (
            <DarkRoom tool={tool} onBack={() => setTool('convert')} />
          )}
          {asking && <Palette season={season} onDo={carryOut} onClose={() => setAsking(false)} />}
        </div>
      </MotionConfig>
    </LazyMotion>
  );
}
