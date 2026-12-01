# Demo: one book, several people

A small, simulated server so the shared-review screens of this branch can be
tried on one machine. It is not our real server: it keeps everything in
memory, forgets it on exit, and accepts any origin.

1. Run Postext as usual on this branch: `pnpm install`, then `pnpm dev`
   (the Sandbox at http://localhost:3000/es/sandbox).
2. In another terminal: `node proposals/demo/demo-server.mjs`
   (http://127.0.0.1:8795; `--sandbox <url>` if the Sandbox is elsewhere,
   `--port <n>` for another port). Node 22 or later, no dependencies.
3. Open http://127.0.0.1:8795: four accounts (maquetacion@demo,
   correccion@demo, jefa@demo, lectura@demo; password `demo`) and a link per
   person that opens the book in the Sandbox.

One person per browser window with its own storage (normal, private, another
profile or browser) to see the screens side by side; in a single window the
Sandbox offers to change accounts.

The walkthrough, in Spanish, is `proposals/edicion-compartida.html`.
