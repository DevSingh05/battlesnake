# Rules and API digest

Ground truth: `reference/rules/` (official Go engine, cloned 17 Nov 2026) and `reference/docs/docs/`.
Our Rust port of the turn pipeline is `snake/src/board.rs` (`State::advance`).

## API (v1)
- `GET /` -> `{"apiversion":"1","author","color","head","tail","version"}` (used for ping/latency).
- `POST /start`, `POST /end`: body = {game, turn, board, you}; response ignored.
- `POST /move`: same body; reply `{"move":"up|down|left|right","shout":"<=256 chars"}`.
- `game.timeout` (ms) is sent each request; 500 on the arena. It **includes network latency**. A missed
  deadline repeats the previous direction (even into a wall).
- `game.ruleset.name`: standard / royale / constrictor (wrapped also exists, not on the arena).
  `game.ruleset.settings`: foodSpawnChance (15), minimumFood (1), hazardDamagePerTurn (14), royale.shrinkEveryNTurns.
- `board.snakes` lists only alive snakes. `you` is also inside `board.snakes`.
- Coordinates: (0,0) bottom-left, `up` = y+1.
- The server must handle several games at once (one snake can be in many games).

## Turn pipeline (standard.go)
1. Move: every snake gets a new head, the tail is popped (so moving into a tail cell is safe
   unless that snake just ate; an eaten snake's tail is duplicated and stays one turn).
2. Starvation: health -1.
3. Hazard damage: if the head is on a hazard and there is **no food** on that cell, health -= damage
   **per hazard entry on the cell** (stacked hazards hurt more), clamped 0..100; 0 -> eliminated.
4. Feed: head on food -> health = 100, tail duplicated (grows next turn), food removed. Several snakes on
   the same food all eat it.
5. Eliminate (computed against the post-move board, applied together):
   out of health, out of bounds, then self-collision, body collision (any segment except the other
   snake's head), then head-to-head: the shorter dies, **equal length both die**.
6. Food spawn (standard map): if food < minimumFood add the difference, else with foodSpawnChance% add one
   at a random free cell.
7. Royale: hazards spread from the edges every N turns. Constrictor: no food, health reset to 100 and
   every snake grows every turn.

## Start (board.go)
- 11x11, up to 8 snakes: fixed spots: corners (1,1),(1,9),(9,1),(9,9) and mid-edges (1,5),(5,1),(5,9),(9,5);
  randomly corners first or mid-edges first. Body = 3 segments stacked on the start cell, health 100.
- Food: one food diagonally next to each snake (away from the centre, never a corner) + one in the centre.

## Win
Last snake standing. If the last snakes die on the same turn it's a draw among them.
