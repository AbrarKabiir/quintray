"""Lets Anki's own library read a file with cards, and write one. Only for a test.

Usage: anki.py <file with cards> <file to write> <true or false, whether as HTML>
Says as JSON what it has understood.
"""

import json
import os
import sys
import tempfile

from anki.collection import Collection, ImportCsvRequest

cards, out, as_html = sys.argv[1], sys.argv[2], sys.argv[3] == "true"
with tempfile.TemporaryDirectory() as folder:
    col = Collection(os.path.join(folder, "collection.anki2"))
    metadata = col.get_csv_metadata(path=cards, delimiter=None)
    log = col.import_csv(ImportCsvRequest(path=cards, metadata=metadata)).log
    notes = []
    for note in col.find_notes(""):
        note = col.get_note(note)
        notes.append({"fields": note.fields, "tags": note.tags})
    col.export_note_csv(
        out_path=out,
        limit=None,
        with_html=as_html,
        with_tags=True,
        with_deck=True,
        with_notetype=True,
        with_guid=True,
    )
    col.close()
said = {"notes": notes, "new": len(log.new), "found": log.found_notes}
print(json.dumps(said))
