import { domAnimation, LazyMotion, MotionConfig } from 'motion/react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Air } from './air/Air';
import { leftOut } from './bring/route';
import { useBring } from './bring/useBring';
import { useLook } from './bring/useLook';
import { Convert } from './convert/Convert';
import { useBelt, useConvert } from './convert/useConvert';
import type { Core, FoundFile, FoundText, Settings, Start } from './core/core';
import { EnginePanel } from './engines/EnginePanel';
import { FirstRun } from './engines/FirstRun';
import { FindRoom } from './find/FindRoom';
import { type Shown, useFind } from './find/useFind';
import { HistoryPanel } from './history/HistoryPanel';
import type { Does } from './palette/commands';
import { Palette } from './palette/Palette';
import { Frame } from './panel/Frame';
import { focusMain } from './panel/useKeepFocus';
import { Documents } from './papers/Documents';
import { useDesk } from './papers/onDesk';
import { usePapers } from './papers/usePapers';
import type { Chimney } from './scene/House';
import { SafeHouse } from './scene/SafeHouse';
import { airOf, isBright, lookOf, type Season, type Tool } from './scene/seasons';
import { LimitsPage } from './settings/LimitsPage';
import { SettingsPanel } from './settings/SettingsPanel';
import { useSettings } from './settings/useSettings';
import { useScale } from './share/onScale';
import { ShareRoom } from './share/ShareRoom';
import { useLimits } from './share/useLimits';
import { useShare } from './share/useShare';
import { Closing } from './shell/Closing';
import { Header } from './shell/Header';
import { Links } from './shell/Links';
import { Menu } from './shell/Menu';
import { Skies } from './shell/Skies';
import { ToolName } from './shell/ToolName';
import { useClosing } from './shell/useClosing';
import { useOneColumn, usePanelWidth, useStill } from './shell/useMedia';
import { useSound } from './sound/useSound';
import { boardOf } from './study/board';
import { sentenceOf } from './study/bring';
import { StudyRoom } from './study/StudyRoom';
import { todayLine } from './study/study';
import { useStudy } from './study/useStudy';
import { TOOL_NAMES } from './words';

const BUILT = ['convert', 'documents', 'share', 'find', 'study'] as const;

/** A page in the panel that belongs to no room. */
export type Aside = 'first-run' | 'history' | 'settings' | 'limits' | 'engine' | null;

export function App({ core, start }: { core: Core; start: Start }) {
  const [tool, setTool] = useState<Tool>('convert');
  const choices = useSettings(core, start.settings);
  const { settings, change } = choices;
  const { season } = settings;
  const [aside, setAside] = useState<Aside>(settings.welcomed ? null : 'first-run');
  const [fromSettings, setFromSettings] = useState(false);
  const [asking, setAsking] = useState(false);
  const toAside = (aside: Aside, from = false) => {
    setAside(aside);
    setFromSettings(from);
  };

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
  const { looking, look } = useLook(core);
  const setFolder = useCallback((folder: string) => change({ folder }), [change]);
  const convert = useConvert(
    core,
    look,
    settings.folder,
    useCallback(() => open('convert'), [open]),
    setFolder,
    start.crashed,
  );
  const papers = usePapers({
    core,
    look,
    folder: settings.folder,
    microsoft: settings.microsoft,
    onOpen: useCallback(() => open('documents'), [open]),
    onFolder: setFolder,
    onMicrosoft: useCallback((microsoft: boolean) => change({ microsoft }), [change]),
  });
  const list = useLimits(core);
  const setAssignment = useCallback(
    (assignment: Settings['assignment']) => change({ assignment }),
    [change],
  );
  const share = useShare({
    core,
    look,
    list,
    folder: settings.folder,
    assignment: settings.assignment,
    onAssignment: setAssignment,
    onOpen: useCallback(() => open('share'), [open]),
    onFolder: setFolder,
  });
  const find = useFind({
    core,
    battery: settings.indexOnBattery,
    onBattery: useCallback((indexOnBattery: boolean) => change({ indexOnBattery }), [change]),
    onOpen: useCallback(() => open('find'), [open]),
  });
  const study = useStudy(
    core,
    useCallback(() => open('study'), [open]),
  );
  const { add } = find.does;
  const library = {
    all: (paths: string[]) => {
      void add(paths);
      return true;
    },
    take: () => {},
    tell: find.tell,
  };
  const attic = {
    all: study.does.bring,
    take: (found: FoundFile[]) => study.does.tell(leftOut(found, 'study')),
    tell: study.does.tell,
  };
  const rooms = { convert, documents: papers, share, find: library, study: attic };
  const over = useBring(core, look, tool, rooms);
  const { packing } = share.pack;
  const sent = packing?.job ? [...share.jobs, packing.job] : share.jobs;
  const busy = convert.busy || papers.busy || share.busy;
  // Typing an answer is no reason to draw the attic again.
  const { day, page: tray, turned, again } = study;
  const { exercise, checked } = study.practice;
  const learn = useMemo(
    () => boardOf({ day, page: tray, turned, again, practice: { exercise, checked } }),
    [day, tray, turned, again, exercise, checked],
  );
  const closing = useClosing(core, convert.rows, [...papers.jobs, ...sent]);
  useSound(settings, busy, convert.rows, papers.jobs, sent);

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
    else if (does.is === 'papers') papers.does.want(does.wanted);
    else if (does.is === 'share') share.does.want(does.wanted);
    else if (does.is === 'find') find.does.want(does.asked);
    else if (does.is === 'study') study.does.want(does.wanted);
    else if (does.is === 'aside') toAside(does.aside);
    else open(does.tool);
    // The panel has something new, so the person goes on there.
    requestAnimationFrame(focusMain);
  };
  const still = useStill();
  const files = useBelt(convert.rows, convert.busy, still);
  const desk = useDesk(papers);
  const post = useScale({ parcels: share.parcels, jobs: share.jobs, aim: share.desk.aim }, packing);
  // What is moving in this moment arrives at once.
  useEffect(() => {
    if (still) for (const animation of document.getAnimations()) animation.finish();
  }, [still]);
  const panel = usePanelWidth();
  const oneColumn = useOneColumn();
  const chimney = useRef<Chimney>({ at: null, moved: () => {} });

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
            onRules={() => toAside('limits', true)}
            onBack={close}
          />
        );
      case 'limits':
        return (
          <LimitsPage
            {...{ core, list }}
            assignment={settings.assignment}
            onAssignment={setAssignment}
            back={fromSettings ? 'the settings' : back}
            onBack={() => (fromSettings ? setAside('settings') : close())}
          />
        );
      case 'engine': {
        const found = () => {
          convert.does.engineIsBack();
          papers.does.engineIsBack();
          share.does.engineIsBack();
          close();
        };
        return <EnginePanel core={core} onBack={close} onFound={found} />;
      }
    }
    const shared = { looking, season, folder: settings.folder, onEngine: toEngine };
    if (tool === 'convert') return <Convert convert={convert} {...shared} />;
    if (tool === 'documents') return <Documents papers={papers} {...shared} />;
    if (tool === 'share')
      return <ShareRoom share={share} {...shared} onRules={() => toAside('limits')} />;
    if (tool === 'find') return <FindRoom find={find} onCard={toCard} />;
    return <StudyRoom study={study} />;
  };

  /** A page of the library becomes a card: its sentence is the answer, and the question is missing. */
  const toCard = ({ path, name, spot, asked }: Shown, text: FoundText | null) =>
    study.does.newCard({
      back: text ? sentenceOf(text) : '',
      place: { path, name, spot: spot.key, asked, words: spot.words },
    });

  const classes = [
    isBright(tool, season) && 'bright',
    still && 'still',
    over && 'over',
    season,
    'app',
  ];
  return (
    <LazyMotion features={domAnimation} strict>
      <MotionConfig reducedMotion={still ? 'always' : 'never'} skipAnimations={still}>
        <div className={classes.filter(Boolean).join(' ')}>
          <Header
            season={season}
            onSeason={setSeason}
            onAsk={() => setAsking(true)}
            sound={settings.sound}
            onSound={setSound}
            today={todayLine(study.today.cards, study.today.deadlines)}
          />
          <Skies tool={tool} season={season} />
          <ToolName name={TOOL_NAMES[tool]} panel={panel} shade={lookOf(tool, season).shade} />
          <Air kind={airOf(tool, season)} busy={busy} still={still} chimney={chimney} />
          {!oneColumn && (
            <SafeHouse
              tool={tool}
              season={season}
              built={BUILT}
              files={files}
              desk={desk}
              post={post}
              search={find.hunted}
              learn={learn}
              busy={busy}
              still={still}
              panel={panel}
              chimney={chimney}
              onOpen={open}
            />
          )}
          <div className="shade" />
          <div className="dock">
            <Links open={aside} onOpen={setAside} />
            <Menu tool={tool} onOpen={open} />
          </div>
          <Frame>{page()}</Frame>
          {closing && <Closing asked={closing} />}
          {asking && !closing && (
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
