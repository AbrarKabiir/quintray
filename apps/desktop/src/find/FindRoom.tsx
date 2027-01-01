import type { FoundText } from '../core/core';
import { FoldersPage } from './FoldersPage';
import { FoundPage } from './FoundPage';
import { PickFolders } from './PickFolders';
import { SearchPage } from './SearchPage';
import type { Find, Shown } from './useFind';

/** The library: one field for everything that was saved. */
export function FindRoom({
  find,
  onCard,
}: {
  find: Find;
  onCard: (shown: Shown, text: FoundText | null) => void;
}) {
  const { searched, page, shown } = find;
  if (searched?.folders.length === 0) return <PickFolders find={find} />;
  if (shown) {
    const key = shown.path + shown.spot.key;
    return <FoundPage key={key} {...{ find, shown, onCard }} />;
  }
  return page === 'folders' ? <FoldersPage find={find} /> : <SearchPage find={find} />;
}
