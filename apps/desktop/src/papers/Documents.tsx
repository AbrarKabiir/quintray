import { Panel } from '../panel/Panel';
import { useSettling } from '../panel/useSettling';
import type { Season } from '../scene/seasons';
import { AskOffice } from './AskOffice';
import { CheckPage } from './CheckPage';
import { JobRow } from './JobRow';
import { Offers } from './Offers';
import { Options } from './Options';
import { PageGrid } from './PageGrid';
import { headline, lacks, mainAction, notYet, phase, promise, story } from './papers';
import { ReadingText } from './ReadingText';
import { ReportRows } from './ReportRows';
import { readingOf } from './reading';
import { checkThem, reportOf } from './report';
import { inOrder, SheetRow } from './SheetRow';
import { useDragSort } from './useDragSort';
import type { Papers } from './usePapers';

interface Props {
  papers: Papers;
  looking: number;
  season: Season;
  folder: string | null;
  onEngine: () => void;
}

/** The office. It shows only what fits the papers on the desk. */
export function Documents({ papers, looking, season, folder, onEngine }: Props) {
  const { sheets, jobs, wanted, does, office } = papers;
  const pull = useDragSort(does.moveTo);
  const pdf = sheets.find(({ is }) => is === 'pdf');
  if (papers.asking) return <AskOffice names={papers.asking.names} papers={papers} />;

  const { checking } = papers;
  const checked = jobs.find(({ key }) => key === checking?.job);
  if (checking && checked) return <CheckPage job={checked} at={checking.at} papers={papers} />;

  const now = phase(sheets, jobs);
  // One Word file has room for its whole report.
  const [only] = jobs.length === 1 ? jobs : [];
  const report = only && reportOf(only);
  const reading = only && readingOf(only);
  const title = headline(sheets, jobs);
  const sorts = inOrder(wanted) && sheets.length > 1;
  const missing = now === 'ready' ? lacks(wanted, sheets, office) : '';
  const air = season === 'winter' ? 'the snow' : 'the breeze';
  return (
    <Panel
      view="documents"
      title={title}
      aloud={papers.said || title}
      intro={
        looking > 0
          ? `Looking at ${looking === 1 ? 'your file' : `${looking} files`}.`
          : story(sheets, jobs, air, folder)
      }
      action={<Buttons papers={papers} missing={missing} />}
    >
      {now === 'empty' && (
        <div className="zone">
          <b>Drop papers here</b>
          or press Ctrl V to paste
        </div>
      )}
      {now === 'ready' && (
        <>
          <Offers offers={papers.offers} wanted={wanted} onWant={does.want} />
          <p
            className={missing ? 'promise problem' : 'promise'}
            role={missing ? 'alert' : undefined}
          >
            {missing || promise(wanted)}
          </p>
          {!missing && <Options papers={papers} />}
          <ul className={sorts ? 'rows sortable' : 'rows'} onPointerDown={sorts ? pull : undefined}>
            {sheets.map((sheet, i) => (
              <SheetRow
                key={sheet.key}
                {...{ sheet, wanted, does }}
                first={i === 0}
                last={i === sheets.length - 1}
              />
            ))}
          </ul>
          {wanted === 'pages' && pdf?.about && (
            <PageGrid
              key={pdf.key}
              core={papers.core}
              sheet={pdf}
              places={papers.places}
              onPlace={does.place}
              onSay={papers.say}
            />
          )}
        </>
      )}
      {(now === 'busy' || now === 'done') && (
        <ul className="rows">
          {jobs.map((job) => (
            <JobRow key={job.key} {...{ job, papers, onEngine }} alone={jobs.length === 1} />
          ))}
        </ul>
      )}
      {report && <ReportRows report={report} />}
      {reading && <ReadingText pages={reading} />}
      {papers.note && <p className="left-out">{papers.note}</p>}
      {now === 'ready' && (
        <button type="button" className="link more" onClick={() => does.chooseFiles()}>
          Add more files
        </button>
      )}
      {now === 'done' && (
        <button type="button" className="link more" onClick={does.clear}>
          Clear the desk
        </button>
      )}
    </Panel>
  );
}

/** The main button names what will happen. It is one button all the time, so it keeps the focus. */
function Buttons({ papers, missing }: { papers: Papers; missing: string }) {
  const { sheets, jobs, desk, does } = papers;
  const now = phase(sheets, jobs);
  const settling = useSettling(now === 'done');
  const waits = now === 'ready' && !missing ? notYet(desk) : '';
  const [only] = jobs.length === 1 ? jobs : [];
  const report = now === 'done' && only ? reportOf(only) : null;
  const check = report && report.lookAt.length > 0 ? checkThem(report) : '';
  const isSeen = only && papers.seen.includes(only.key);
  const reading = now === 'done' && only ? readingOf(only) : null;
  const isCopied = only && papers.copied === only.key;
  const look = () => only && does.check({ job: only.key, at: 0 });
  const stopping = now === 'busy' && jobs.every(({ stopping }) => stopping);

  const label = {
    empty: 'Choose files',
    ready: missing ? 'Look again' : mainAction(desk),
    busy: stopping ? 'Stopping' : jobs.length === 1 ? 'Stop' : 'Stop all',
    done:
      (!isSeen && check) ||
      (reading && (isCopied ? 'Copied' : 'Copy the text')) ||
      'Do something else',
  }[now];
  const press = (event: React.MouseEvent) => {
    // The second half of a double click was meant for what the button said before.
    if (event.detail > 1 || settling || waits || stopping) return;
    if (now === 'empty') does.chooseFiles();
    else if (missing) papers.lookAround();
    else if (now === 'ready') papers.start();
    else if (now === 'busy') does.stopAll();
    else if (check && !isSeen) look();
    else if (reading && only) void does.copy(only);
    else does.back();
  };
  return (
    <div className="stack">
      {waits && (
        <p className="waits" id="waits">
          {waits}
        </p>
      )}
      <button
        type="button"
        className={now === 'busy' ? 'main stop' : 'main'}
        aria-disabled={settling || Boolean(waits) || stopping}
        aria-describedby={waits ? 'waits' : undefined}
        onClick={press}
      >
        {label}
      </button>
      {reading && (
        <button type="button" className="link" onClick={does.back}>
          Do something else
        </button>
      )}
      {check && (
        <button type="button" className="link" onClick={isSeen ? look : does.back}>
          {isSeen ? check : 'Do something else'}
        </button>
      )}
    </div>
  );
}
