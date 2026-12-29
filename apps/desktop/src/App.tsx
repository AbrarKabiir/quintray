import { domAnimation, LazyMotion, MotionConfig } from 'motion/react';
import { lazy, memo, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { Air } from './air/Air';
import { Convert } from './convert/Convert';
import { useBelt, useConvert } from './convert/useConvert';
import type { Core, Start } from './core/core';
import { EnginePanel } from './engines/EnginePanel';
import { FirstRun } from './engines/FirstRun';
import { HistoryPanel } from './history/HistoryPanel';
import type { Does } from './palette/commands';
import { Palette } from './palette/Palette';
import { DarkRoom } from './panel/DarkRoom';
import { focusMain } from './panel/useKeepFocus';
import { airOf, isBright, type Season, type Tool } from './scene/seasons';
import { SettingsPanel } from './settings/SettingsPanel';
import { useSettings } from './settings/useSettings';
import { Header } from './shell/Header';
import { Links } from './shell/Links';
import { Menu } from './shell/Menu';
import { Skies } from './shell/Skies';
import { ToolName } from './shell/ToolName';
import { usePanelWidth } from './shell/usePanelWidth';
import { useStill } from './shell/useStill';
import { useSound } from './sound/useSound';
import { TOOL_NAMES } from './words';

// The controls come first. The house may arrive after them, never before.
const House = lazy(() => import('./scene/House').then((file) => ({ default: memo(file.House) })));

const BUILT = ['convert'] as const;

/** A page in the panel that belongs to no room. */
export type Aside = 'first-run' | 'history' | 'settings' | 'engine' | null;

export function App({ core, start }: { core: Core; start: Start }) {
  const [tool, setTool] = useState<Tool>('convert');
  const choices = useSettings(core, start.settings);
  const { settings, change } = choices;
  const { season } = settings;
  const [aside, setAside] = useState<Aside>(settings.welcomed ? null : 'first-run');
  const [asking, setAsking] = useState(false);

  const open = useCallback((next: Tool) => {
    setTool(next);
    setAside(null);
    setAsking(false);
  }, []);
  const close = useCallback(() => setAside(null), []);
  // Always the same function, or every row of the list would be drawn again at each piece of news.
  const toEngine = useCallback(() => setAside('engine'), []);
  const setSeason = (next: Season) => change({ season: next });
  const setSound = (sound: boolean) => change({ sound });

  // Files can be dropped or pasted in every room. Their own room opens.
  const convert = useConvert(
    core,
    settings.folder,
    useCallback(() => open('convert'), [open]),
    useCallback((folder: string) => change({ folder }), [change]),
  );
  const files = useBelt(convert.rows);
  useSound(settings, convert.busy, convert.rows);

  useEffect(() => {
    if (aside !== 'first-run' && !settings.welcomed) change({ welcomed: true });
  }, [aside, settings.welcomed, change]);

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
    if (does.is === 'sound') return setSound(does.on);
    if (does.is === 'convert') convert.does.want(does.kind, does.to);
    else if (does.is === 'aside') setAside(does.aside);
    else open(does.tool);
    // The panel has something new, so the person goes on there.
    requestAnimationFrame(focusMain);
  };
  const still = useStill();
  const panel = usePanelWidth();
  const chimney = useRef({ x: 0.4, y: 0.3 });

  const page = () => {
    const back = TOOL_NAMES[tool];
    switch (aside) {
      case 'first-run':
        return <FirstRun core={core} onEngine={toEngine} onStart={close} />;
      case 'history':
        return <HistoryPanel core={core} back={back} onBack={close} />;
      case 'settings':
        return (
          <SettingsPanel
            {...{ core, choices, back }}
            onSeason={setSeason}
            onEngine={toEngine}
            onBack={close}
          />
        );
      case 'engine': {
        const found = () => {
          convert.does.engineIsBack();
          close();
        };
        return <EnginePanel core={core} onBack={close} onFound={found} />;
      }
    }
    if (tool !== 'convert') return <DarkRoom tool={tool} onBack={() => open('convert')} />;
    return (
      <Convert convert={convert} season={season} folder={settings.folder} onEngine={toEngine} />
    );
  };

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
          <Header
            season={season}
            onSeason={setSeason}
            onAsk={() => setAsking(true)}
            sound={settings.sound}
            onSound={setSound}
          />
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
              onOpen={open}
            />
          </Suspense>
          <div className="shade" />
          <div className="dock">
            <Links open={aside} onOpen={setAside} />
            <Menu tool={tool} onOpen={open} />
          </div>
          {page()}
          {asking && (
            <Palette
              season={season}
              sound={settings.sound}
              onDo={carryOut}
              onClose={() => setAsking(false)}
            />
          )}
        </div>
      </MotionConfig>
    </LazyMotion>
  );
}
