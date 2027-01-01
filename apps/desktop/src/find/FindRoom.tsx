import { FoldersPage } from './FoldersPage';
import { PickFolders } from './PickFolders';
import { SearchPage } from './SearchPage';
import type { Find } from './useFind';

/** The library: one field for everything that was saved. */
export function FindRoom({ find }: { find: Find }) {
  const { searched, page } = find;
  if (searched?.folders.length === 0) return <PickFolders find={find} />;
  return page === 'folders' ? <FoldersPage find={find} /> : <SearchPage find={find} />;
}
