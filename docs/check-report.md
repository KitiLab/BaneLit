# `banelit check` Report on Open-Source HTML Apps

Tested with `cargo run -p banelit-cli -- check` against 4 open-source HTML5 starters/apps:

| Project | First Diagnostic | Line:Col | Actionable Fix |
|---|---|---:|---|
| `h5bp/html5-boilerplate` (`src/index.html`) | `unsupported attribute lang on <html>` | `2:7` | Remove `lang` or wait for v0.5 i18n/bidi |
| `picocss/examples` (`v2-html/index.html`) | `unsupported attribute lang on <html>` | `2:7` | Remove `lang` or use `data-*` |
| `kevquirk/simple.css` (`index.html`) | `unsupported attribute lang on <html>` | `2:7` | Remove `lang` or use `data-*` |
| `kognise/water.css` (`docs/index.html`) | `unsupported attribute lang on <html>` | `2:7` | Remove `lang` or use `data-*` |

## Findings
1. **Strict fail-closed behavior works**: Every violation prints file, line, column, source line with `^` caret, and a concrete fix hint.
2. **Most common real-world blocker**: `<html lang="en">` appears on line 2 of all 4 projects, halting before `<meta>`/`<link>`/CSS checks.
3. **BaneLit's 4 example apps** (`apps/notes`, `apps/notes-cjk`, `apps/todo`, `apps/calculator`) all pass `banelit check apps/` with 0 errors.
