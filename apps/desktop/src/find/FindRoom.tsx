import { FoldersPage } from './FoldersPage';
import { FoundPage } from './FoundPage';
import { PickFolders } from './PickFolders';
import { SearchPage } from './SearchPage';
import type { Find } from './useFind';

/** The library: one field for everything that was saved. */
export function FindRoom({ find }: { find: Find }) {
  const { searched, page, shown } = find;
  if (searched?.folders.length === 0) return <PickFolders find={find} />;
  if (shown) return <FoundPage key={shown.path + shown.spot.key} find={find} shown={shown} />;
  return page === 'folders' ? <FoldersPage find={find} /> : <SearchPage find={find} />;
}
