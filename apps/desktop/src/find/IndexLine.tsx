import { Bar } from '../panel/Bar';
import { progress } from './find';
import type { Find } from './useFind';

/** What the index does now, and the one thing that can be done about it. Nothing while it rests. */
export function IndexLine({ find }: { find: Find }) {
  const { news, does } = find;
  const words = progress(news);
  if (!words) return null;
  const [label, press] =
    news.is === 'working'
      ? ['Pause', () => does.pause(true)]
      : news.is === 'failed'
        ? ['Try again', does.lookAgain]
        : news.is === 'waiting' && news.why === 'paused'
          ? ['Go on', () => does.pause(false)]
          : news.is === 'waiting' && news.why === 'battery'
            ? ['Read anyway', () => does.battery(true)]
            : [null, () => {}];
  return (
    <div className={news.is === 'failed' ? 'index-line failed' : 'index-line'}>
      <div>
        <b>{words.title}</b>
        <small>{words.about}</small>
      </div>
      {label && (
        <button type="button" className="link" onClick={press}>
          {label}
        </button>
      )}
      {news.is === 'working' && (
        <Bar label="Reading your files" share={news.done / Math.max(1, news.total)} />
      )}
    </div>
  );
}
