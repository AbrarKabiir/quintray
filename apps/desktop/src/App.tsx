import { domAnimation, LazyMotion, MotionConfig } from 'motion/react';
import { lazy, Suspense, useRef, useState } from 'react';
import { Air } from './air/Air';
import { Convert } from './convert/Convert';
import { DarkRoom } from './panel/DarkRoom';
import { airOf, isBright, type Season, type Tool } from './scene/seasons';
import { Header } from './shell/Header';
import { Menu } from './shell/Menu';

import { Skies } from './shell/Skies';
import { ToolName } from './shell/ToolName';
import { usePanelWidth } from './shell/usePanelWidth';
import { useStill } from './shell/useStill';
import { TOOL_NAMES } from './words';

// The controls come first. The house may arrive after them, never before.
const House = lazy(() => import('./scene/House').then((file) => ({ default: file.House })));

const BUILT = ['convert'] as const;
const NOTHING = [] as const;

export function App() {
  const [tool, setTool] = useState<Tool>('convert');
  const [season, setSeason] = useState<Season>('winter');
  const still = useStill();
  const panel = usePanelWidth();
  const chimney = useRef({ x: 0.4, y: 0.3 });

  const look = [isBright(tool, season) && 'bright', still && 'still', season, 'app'];
  return (
    <LazyMotion features={domAnimation} strict>
      <MotionConfig reducedMotion={still ? 'always' : 'never'} skipAnimations={still}>
        <div className={look.filter(Boolean).join(' ')}>
          <Header season={season} onSeason={setSeason} />
          <Skies tool={tool} season={season} />
          <ToolName name={TOOL_NAMES[tool]} panel={panel} />
          <Air kind={airOf(tool, season)} busy={false} still={still} chimney={chimney} />
          <Suspense>
            <House
              tool={tool}
              season={season}
              built={BUILT}
              files={NOTHING}
              busy={false}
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
            <Convert />
          ) : (
            <DarkRoom tool={tool} onBack={() => setTool('convert')} />
          )}
        </div>
      </MotionConfig>
    </LazyMotion>
  );
}
