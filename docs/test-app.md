# BaneLit Test App: Notes

Reference app in `apps/notes/` exercising M3-M5 features.

## Features
- **Long list**: Sidebar of notes (scales to 10,000+ rows; virtualized list in M5) with search/filter input and keyboard/mouse selection.
- **Editor**: Title `<input>` + body `<textarea>` with caret, selection, clipboard copy/paste, and undo/redo.
- **Dialog**: `<dialog>` confirmation for deleting a note or resetting storage.
- **Settings page**: Toggle view between Editor and Settings (theme/font-size/info) persisted via atomic local `storage`.
- **Persistence**: Atomic write-and-rename local storage so crashes never corrupt notes.
- **Record & Replay**: Session events can be recorded to a trace file and replayed deterministically.
