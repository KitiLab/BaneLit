# BaneLit Benchmark Protocol

All numbers must be measured on this machine and reported with the exact command used. Never assume or extrapolate.

## Targets
1. **Hello-world executable size**: `< 5 MB` (stripped release binary).
   - Command: `ls -lh target/release/<bin>` (or `banelit size`).
2. **Idle memory**: `< 30 MB` RSS at `1280x720`, `1x` scale.
   - Command: `/usr/bin/time -l` or `ps -o rss= -p <pid>` after settling.
3. **Cold start**: `< 100 ms` from process launch to first frame presented.
   - Command: `banelit bench --cold-start` (measures spawn to first present).
4. **99th percentile frame time (10,000 rows)**: `< 16.7 ms` (scroll + relayout + rasterize).
   - Command: `banelit bench --rows 10000`.
5. **Idle CPU**: `~0%` (no busy-loop; event-driven wakeup only).
   - Command: `ps -o %cpu= -p <pid>` over 5s idle window.
