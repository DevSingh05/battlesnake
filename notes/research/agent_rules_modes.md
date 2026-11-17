# Agent log: rules correctness + modes (Royale / Duels / Constrictor)

Branch: worktree-agent-a59f3086abea057f0. Times US Eastern.

- 2026-11-17 03:16 Read STATUS, rules digest, board.rs, search/eval/arena, Go engine (standard.go,
  constrictor.go, royale.go, board.go, maps/standard.go, maps/royale.go, maps/empty.go, cli play.go).
- 03:20 Public arena API (arena.battlesnake.com/api/games/<id> and .../move-request?you=&turn=), ~1 req/s:
  - Standard + Duels: ruleset "standard", map "standard", foodSpawnChance 15, minimumFood 1,
    hazardDamagePerTurn 15 (no hazards), timeout 500, MaxTurns 5000.
  - Royale: **ruleset.name = "standard"**, **map = "royale"**, hazardDamagePerTurn 14, shrinkEveryNTurns 25,
    food 15%/min 1. Hazards at request turn T = floor(T/25) shrinks (verified: T24 0, T25 11, T49 11, T50 22).
    Side of each shrink comes from the game seed (unknown to us), so only the timing is predictable.
  - Constrictor: ruleset "constrictor", map "empty" (no food ever), foodSpawnChance 0, minimumFood 0.
    Arena stage order is feed -> modify_snakes.always_grow -> elimination (Go repo has grow AFTER elimination).
    Observed: turn0 len3, turn1 len3, turn2 len4, turn3 len5, health always 100.
