import { useEffect, useRef, useState } from 'react';
import type { FoundPicture, FoundText } from '../core/core';
import { Panel } from '../panel/Panel';
import { capital, sheet } from './find';
import type { Find, Shown } from './useFind';

/** `null` while it is on its way. */
interface Came {
  text: FoundText | null;
  picture: FoundPicture | null;
}

interface Props {
  /** The library, or the attic when a card leads to its page. */
  find: Pick<Find, 'core' | 'note' | 'gone'> & { does: Pick<Find['does'], 'back' | 'open'> };
  shown: Shown;
  /** The page becomes a card. The attic made one from it already. */
  onCard?: (shown: Shown, text: FoundText | null) => void;
}

/** One place that was found: the page itself, or the words around it. */
export function FoundPage({ find, shown, onCard }: Props) {
  const { core, note, gone, does } = find;
  const { path, name, spot, asked } = shown;
  const { kind } = sheet(name);
  const hasPicture = kind === 'picture' || (kind === 'pdf' && spot.words !== '');
  const [came, setCame] = useState<Came | null>(null);
  useEffect(() => {
    let isOver = false;
    const text = core.seeFound(path, spot.key, asked).catch(() => null);
    const picture = hasPicture
      ? core.pictureOfFound(path, spot.key, asked).catch(() => null)
      : null;
    void Promise.all([text, picture]).then(([text, picture]) => {
      if (!isOver) setCame({ text, picture });
    });
    return () => {
      isOver = true;
    };
  }, [core, path, spot.key, asked, hasPicture]);

  const isMarked = came?.picture !== null && (came?.picture.marks.length ?? 0) > 0;
  const isGone = gone.has(path) || (came !== null && !came.text && !came.picture);
  const words = came?.text && <Words text={came.text} isCode={kind === 'code'} />;
  return (
    <Panel
      view="found-page"
      title={name}
      aloud={note || `${name}, ${spot.words}`}
      {...(spot.words && { intro: capital(spot.words) })}
      onClose={does.back}
      action={
        <>
          <button type="button" className="soft" onClick={does.back}>
            Back
          </button>
          <button type="button" className="main" onClick={() => void does.open(path)}>
            Open the file
          </button>
        </>
      }
    >
      {isGone && (
        <p className="problem" role="alert">
          It is not there any more, or it has changed. Quintray looks again now.
        </p>
      )}
      {note && <p className="left-out">{note}</p>}
      {hasPicture && !isGone && (came === null || came.picture) && (
        <Sheet picture={came?.picture ?? null} name={name} spot={spot.words} />
      )}
      {isMarked && words ? (
        <details className="as-text">
          <summary>Read it as text</summary>
          {words}
        </details>
      ) : (
        words
      )}
      {onCard && came && !isGone && (
        <button type="button" className="link more" onClick={() => onCard(shown, came.text)}>
          Make a card from this
        </button>
      )}
    </Panel>
  );
}

/** The page is wider than the panel, so that it can be read. It begins at the words. */
function Sheet({
  picture,
  name,
  spot,
}: {
  picture: FoundPicture | null;
  name: string;
  spot: string;
}) {
  const frame = useRef<HTMLElement>(null);
  const [first] = picture?.marks ?? [];
  const toTheWords = () => {
    const it = frame.current;
    if (!it || !first) return;
    const [left, top, width, height] = first;
    it.scrollTo({
      left: (left + width / 2) * it.scrollWidth - it.clientWidth / 2,
      top: (top + height / 2) * it.scrollHeight - it.clientHeight / 2,
    });
  };
  return (
    <section
      ref={frame}
      className={first ? 'found-sheet wide' : 'found-sheet'}
      aria-label={spot ? `${capital(spot)} of ${name}` : name}
      aria-busy={picture === null}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys move the page in its frame
      tabIndex={0}
    >
      {picture && (
        <div>
          <img src={picture.src} alt="" onLoad={toTheWords} />
          {picture.marks.map(([left, top, width, height]) => (
            <i
              key={`${left} ${top}`}
              style={{
                left: `${left * 100}%`,
                top: `${top * 100}%`,
                width: `${width * 100}%`,
                height: `${height * 100}%`,
              }}
            />
          ))}
        </div>
      )}
    </section>
  );
}

/** The words around the place, with their lines. */
function Words({ text, isCode }: { text: FoundText; isCode: boolean }) {
  const found = useRef<HTMLElement>(null);
  useEffect(() => {
    // Newer browsers give a promise back, which is not for React.
    void found.current?.scrollIntoView({ block: 'center' });
  }, []);
  return (
    <p className={isCode ? 'found-words is-code' : 'found-words'}>
      {text.startsLater && '…\n'}
      {text.parts.map(({ text: part, marked }, i) =>
        marked ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one text never move.
          <mark key={i} ref={i === text.first ? found : undefined}>
            {part}
          </mark>
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one text never move.
          <span key={i}>{part}</span>
        ),
      )}
      {text.goesOn && '\n…'}
    </p>
  );
}
