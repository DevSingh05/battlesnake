# What wins in Battlesnake (research, 17 Nov 2026)

Scope: what the strong snakes on arena.battlesnake.com (and past champions) actually do, and what that
means for our bot (`snake/src/search.rs`, `snake/src/eval.rs`, `snake/src/main.rs`). Sources are public
GitHub repos, papers, blog posts, and a small read-only sample of public arena games (1 req/s).

TL;DR
- **The biggest finding: a full coalition (paranoid) search makes a 4-player snake too passive.** The one
  snake on the current ladder that publishes its arena data (honey_badger, #8 Standard, Rust, built almost
  the same way we are) measured it. With paranoid search it sat on the board edge 38% of early turns (the
  top snakes sit there 13-20%), was the shortest snake at turn 60/100, and finished **last in 32% of
  Standard games** (the top snakes finish last in 12-20%). Replacing the coalition with a "focus search"
  (each opponent attacks you alone, worst case over opponents) gave about +50 Elo in self-play and +104
  in a production check. It also brought their behaviour into line with the top snakes.
- **Food handling matters more than eval weights.** honey_badger's three food fixes together were worth
  +150 to +300 Elo. coreyja's snake gets 72% against itself just from raising the 4-player "go eat" health
  threshold from 60 to 85.
- The current #1 (Tensor Terror Zero) and the new "Return of the Greg" (brensch, AlphaZero-style
  decoupled-PUCT MCTS plus a policy/value net, open source) win about **50% of 4-player games**. The best
  hand-written search snakes win 28-39%. Neural nets are now the ceiling, but they are a long project.
  Search quality and food handling are the next steps for us.
- Concrete ranked list in section 6 ("What we should do next"); the staged path from heuristics to a learned-eval snake for #1 is in section 7; what is known about each top snake (and which are open source) is in 2.10.

---

## 1. Ladder facts (arena.battlesnake.com, read 17 Nov 2026)

Standard leaderboard (columns on the page: rating = mu - 3 sigma, Win %, Food, Games):

| # | Snake | Author | Lang | Rating | Win % | Food/game | Games |
|---|---|---|---|---|---|---|---|
| 1 | Tensor Terror Zero | misha | Python (NN) | 66.0 | **50.0** | 21.0 | 212 |
| 2 | rattler | Snakes Alive | ? | 64.4 | 27.5 | 19.9 | 4877 |
| 3 | AlphaSlinky | nathanWolo | Rust | 63.9 | 28.4 | 20.0 | 3259 |
| 4 | Oberon Orange | skalermo | Python | 63.1 | 30.7 | 17.7 | 1002 |
| 5 | AlphaSlinky-256 | nathanWolo | Rust | 60.7 | 18.0 | 17.9 | 3384 |
| 6 | Odiodin | Odiodin | Rust | 60.7 | 39.1 | 17.3 | 4882 |
| 7 | Bwukinator | Bwuk | Rust | 60.5 | 38.6 | 17.5 | 4592 |
| 8 | honey_badger | nickhrm | Rust | 60.4 | 33.0 | 18.3 | 1474 |
| 9 | NMC² | wiggels | Rust | 59.7 | 37.2 | 18.2 | 5027 |
| 12 | Return of the Greg | brensch | Rust (AlphaZero) | 59.0 | **52.2** | 20.1 | 92 (still in early games) |
| 21 | Hovering Hobbs | coreyja | Rust | 53.9 | 25.3 | 15.1 | 4829 |

Duels top: Odiodin 52.7 (61.7% wins), Bwukinator 51.9, NMC² 49.3, Natrix Portia 48.9 (63% wins, 413
games, q3ok, Rust), rattler, Natrix Bianca, Tensor Terror Zero 45.3 (61.7%).

Rating mechanics (from the open-source arena server, `BattlesnakeOfficial/arena`,
`server/src/leaderboard_ratings.rs`, `server/src/scoring/weng_lin.rs`): Weng-Lin on **placement**. Every
game ranks all 4 snakes, so 2nd beats 3rd and 4th. **Not finishing last counts almost as much as
winning.** The matchmaker (`leaderboard_matchmaker.rs`) groups snakes of similar rating with some
jitter (RANK_JITTER 4, duel 5).

Our sample of top-snake Standard games: see section 5.

## 2. Sources, one by one

### 2.1 honey_badger (nickhrm), #8 Standard, #9 Duels, Rust. Closest to us and the best-documented
- Repo: https://github.com/nickhrm/battle_snake (README, `EXPERIMENTS.md` (German, about 100 KB of arena
  and self-play results, 3 to 16 Nov 2026), `src/search.rs`, `src/eval.rs`).
- **Search:** iterative-deepening paranoid alpha-beta over simultaneous moves, the same structure as
  ours. Far-away opponents play one cheap heuristic move. One thread per root move with a **shared
  alpha** (+1 ply). **Killer moves** at max and min nodes; with these the search expands about 1.6
  children per ply. A path-hash TT gave no extra node savings for them. Leaves dominate the cost:
  about 1 µs per leaf, 0.6 µs of which is Voronoi on a `u128` bitboard.
- **Focus search (Standard, ≥2 opponents alive):** one search per opponent. In it, only that opponent
  plus any opponent whose head is adjacent to ours (`focus_reach` 1) chooses freely; the others play a
  "smart" heuristic move. The first ply stays fully paranoid. A move's value is the minimum over the
  per-opponent searches, with alpha shared between the sub-searches.
  - Why: "every way out has some joint answer of all three opponents that punishes it", so the
    coalition search hides at the wall.
  - Self-play results: Focus vs paranoid, 7 runs pooled: 800-599, about +50 Elo, z ≈ 5.4. Production
    re-check: +104 Elo [+42, +174]. In a field of focus snakes the paranoid snake is first out 32.5% of
    the time, the same as its real arena rate.
  - `focus_reach` 1 vs 2: +2 points of move agreement with the top snakes. Loosening the first ply
    (`focus_root`) loses that gain and raises blunders, so **keep ply 1 fully paranoid**.
  - "smart" default move for unsearched snakes (`smart_move_p`): avoids cells next to equal-or-longer
    heads, avoids traps (small region), hunger-scaled food pull, small centre pull.
- **Things they tried that did NOT work (save us the time):** Best-Reply Search −53 Elo in 4-player.
  Limiting how far opponents can reach (`max_reach` 5/7) −133/−61 ("far opponents must be searched
  fully"). Searching 2 instead of 3 opponents: neutral. Weights fitted by logistic regression on arena
  games: useless in 4-player (collinear). Most single-weight tweaks in Standard stay inside ±1 point of
  move agreement. Their verdict: "weights do not move Standard; the search structure does".
- **Food (worth far more than weights):**
  - The search spawns no food, so eating the last food on the board looked like starvation (penalty
    plus max distance). Fixing this (`food_empty`) gave **+301 Elo in 4-player, +142 to +166 in duels**.
  - Food gradient toward contested food too, not only Voronoi-owned food (`food_contest` 3): +110
    (4-player).
  - "Eat early" bonus inside the search (8 points, decaying ×0.85 per half-move) so the snake doesn't
    hover next to food at the horizon: +153 (4-player) and +110 (duel) together with the gradient.
  - Length: `length` weight 15→25 with cap 8→10 and "want lead" 2→4: +53 (4-player), +84 (duel).
- **Other eval terms that helped:** checkerboard parity bound counted at 0.5 (`parity`): duel +25,
  4-player +25, Royale +16; 1.0 was −40. Edge penalty 3 plus trap 12 in multiplayer: +26.
  Duel-specific "look-ahead" territory (`free_horizon` 12) plus a wait rule: +81 duel.
  Royale profile (health weight 0.3, hunger threshold 90): +58 Royale. Constrictor: opponent area 1.0,
  opponent area sum 0.3: +68.
- **Time management:** they estimate network overhead per game from the latency the engine reports
  each turn, and set budget = timeout − network − safety (cap 360 ms). "Timeout rule": if the move the
  engine would substitute on a timeout (repeat last move = straight) is fatal or more than 25 points
  worse, answer 100 ms early; if it's our move anyway, think up to 60 ms longer. Timeouts cost them
  11 of 120 duel losses before this fix. Daytime (09-18 UTC) timeouts were twice the night rate.
  Halving think time cost about 24 Elo (Standard) and 65 Elo (duel) in self-play.
- **Arena observations (their data, Standard):** the top snakes eat their first food at turn 2. They
  leave food alone at high health (HP > 50 in 93% of top-snake moves), chase smaller heads, follow
  their own tail, and stay central. In Standard the top snakes are 7.5-8.9 long at turn 60 (honey_badger
  was 6.6) and sit 4.1-4.7 from the centre (honey_badger 6.3). They almost never step next to an
  equal or longer head (0.1-0.9%). "The difference is restraint at a distance, not risk in close
  combat."
- **Method lesson:** self-play hid a shared flaw: both sides ate late. Always compare against
  real top-snake games too. Their main offline metric is "move agreement with top snakes in games
  they won" (`src/bin/agree.rs`, 538 Standard games, about 1.5 min per run, ±0.3 points noise).

### 2.2 Shapeshifter (JonathanArns): "most successful battlesnake of 2022", Rust
- Repo: https://github.com/JonathanArns/shapeshifter. 2022: two elite tournament wins and one top 8.
  Production build = features `tt`, `parallel_search`, `mcts_fallback`.
- **Search** (`src/minimax/mod.rs`): paranoid alpha-beta over simultaneous moves (max node = us, min node
  = joint enemy moves), **Best Node Search** (null-window probes that narrow the set of root moves) on
  top of iterative deepening, with root moves searched in parallel threads after depth 3.
- **Limited joint enemy moves** (`ordered_limited_move_combinations`): instead of the full product of
  enemy moves (up to 27-81 in 4-player), it generates only enough joint moves for **each enemy move to
  appear at least once** (≤4 per node), ordered by a **history heuristic** (per cell × direction
  counters). So branching stays ≤4×4 whatever the number of snakes. (BRS+ generation code exists but
  is unused.)
- **Transposition table** (2×10^8 entries, depth/bound/best-move), TT move tried first at both node
  types. History heuristic updated at max and min nodes.
- **Quiescence search:** in Standard, if any enemy head is within distance 2 of ours at the horizon,
  extend up to 5 more plies. **Forcing-sequence extension:** if our moves × enemy joint moves ≤ 1,
  depth += 1.
- **MCTS fallback:** if the minimax score says "shallow loss", play the UCT move instead (`src/uct.rs`)
  so it doesn't give up.
- **Eval** (`src/minimax/eval.rs`): me vs. the union of all enemies. Weights are blended between an
  early-game and late-game set by turn ("turn progression", Standard: early until turn 0, late by turn
  632). The weights were trained (`src/bin/trainer.rs`). Standard terms (early, late):
  health (1, 0), lowest enemy health (−2, 0), log-scaled "being longer" (9, 0), controlled food diff
  (0, 3), **checkerboard-parity area diff** (1, 7), food distance (7, 0), **controlled tail diff**
  (6, 20): whose Voronoi region contains snake tails. Constrictor = parity area diff only.
- **Duel endgame solver** (`endgame.rs`, turn ≥ 50, 2 snakes): when regions are separated, compares
  fill sizes and tail timing to declare a proven win or loss.

### 2.3 coreyja/battlesnake-rs: Hovering Hobbs (#21 Standard), Devious Devin, Improbable Irene
- Repo: https://github.com/coreyja/battlesnake-rs, blog post https://coreyja.com/posts/BattlesnakeMinimax/Minimax%20in%20Battlesnake/
- Hobbs = **paranoid minimax** (sequential per-snake layers), Lazy SMP (shared `DashMap` score cache
  plus a background thread), flood-fill leaf score (food 20, empty 5, hazard 1 per cell; ratio of the
  board controlled). Irene = MCTS.
- Self-play constants worth stealing (documented in `hovering_hobbs.rs`):
  - Tail-aware fill with 12 cycles beats 5 cycles **90%** (z = +22) even after paying for a lost ply.
  - Health threshold below which the snake goes for food: in 4-player, **85 beats 60 at 72%**
    (z = +10.5). Head-to-head deaths fall from 213 to 84 and final length rises from 15 to 20. In duels,
    raising it to 85 *loses* (43%). 90+ gets worse quickly, and 100 loses every decisive game.
  - Length term capped at **3** (cap 3 beats cap 1 at 71.5%), weighted so one square of length is
    worth more than a typical sibling-move territory difference: 66-79% in 4-player, 63% in duel.
- The blog notes that paranoid search makes the snake "overly cautious" and that MaxN loses
  alpha-beta pruning.

### 2.4 brensch/snek3: "Return of the Greg" (#12, 52% wins after 92 games), AlphaZero in Rust
- Repo: https://github.com/brensch/snek3. Rules engine plus observation encoding (`snek-core`),
  **simultaneous-move decoupled-PUCT MCTS** (`snek-search/mcts.rs`), a tch policy/value net, a self-play
  trainer, and a server. It also has an "Albatross-faithful" fixed-depth joint-move search with a
  **logit-equilibrium backup** at each node (`eqsearch.rs`, `le.rs`). The checkpoint is in the repo
  (`checkpoints/serving.safetensors`, about 340 KB, so a small net).
- Tensor Terror Zero (misha, Python, 50% wins, #1 in Standard, #7 in Duels) is not public. The name
  and the Python plus self-hosted setup point to the same family (AlphaZero-like net with search).

### 2.5 bene-snake (Nereuxofficial), Rust, MCTS
- Repo: https://github.com/Nereuxofficial/bene-snake. MCTS with 12 workers, short rollouts (depth 8)
  with a leaf eval, priors. A **bounded tactical prover at the root** (`lib/src/tactical.rs`) marks
  each first move ProvenSafe/Exposed/Unknown over the full "reasonable move" set of all snakes, and
  excludes Exposed moves when a safe sibling exists. **Pondering:** after answering, background workers
  keep searching the retained trees for likely opponent replies, and reuse them next turn.

### 2.6 snork (wrenger), Rust, 2021
- Repo: https://github.com/wrenger/snork. Agents: Tree (minimax, 1st/2nd in global, duel and royale
  arenas in 2021), Flood (2nd, Elite Division, Winter Classic 2021), MaxN, MCTS. Eval terms: health,
  food distance, space, space advantage, size advantage with **decay** over time, centrality.
  Hyper-parameters tuned by **Bayesian optimisation** over simulated games (`hpo/`).

### 2.7 WbaN314/battlesnake, Rust
- https://github.com/WbaN314/battlesnake: depth-first simulation with optimistic and pessimistic
  "capture" nodes. Worth copying: **regression tests generated from lost games** (re-search lost
  positions with 10 s, save the moves that differ as tests) and an evolutionary tuner gated by those tests.

### 2.8 Earlier champions / write-ups
- Graeme Hill, 2018 Victoria Expert winner (C++, https://github.com/graeme-hill/snakebot; post-mortem
  link is now dead): minimax plus space control.
- 2019 tournament data analysis (https://medium.com/battlesnake/exploring-battlesnake-game-data-4daa0d9fdd9):
  the expert winner "Undefined Behaviour" deliberately avoided food and stayed small. That worked on
  the old rules and boards. On today's ladder the data says the opposite: top snakes are the longest
  ones at turns 60-100.
- Asymptotic Labs post-mortem (neural net, reached the top of the global arena on a desktop GPU in
  under a week): https://medium.com/asymptoticlabs/battlesnake-post-mortem-a5917f9a3428 (page returned
  403 to us; listed in awesome-battlesnake).
- AWS SageMaker RL snake blogs (https://aws.amazon.com/blogs/machine-learning/tag/battlesnake/).
- Curated list: https://github.com/BattlesnakeOfficial/awesome-battlesnake

### 2.9 Papers (search for simultaneous-move and multiplayer games)
- **Paranoid vs Max-n vs Best-Reply Search:** Schadd & Winands, "Best Reply Search for Multiplayer
  Games" (IEEE TCIAIG 2011), https://dke.maastrichtuniversity.nl/m.winands/documents/BestReplySearch.pdf.
  BRS beats max-n everywhere and paranoid in most games. Paranoid is known to be "too defensive".
  Nijssen & Winands, overview (ICGA J. 2013), https://dke.maastrichtuniversity.nl/m.winands/documents/Multi_Overview.pdf:
  BRS is the best minimax-family method, and MCTS with max-n backups is best overall. BRS+ (Esser et
  al. 2013), https://dke.maastrichtuniversity.nl/m.winands/documents/brsplus.pdf.
  *But* honey_badger measured BRS at −53 Elo in Battlesnake 4-player. Simultaneous moves and
  head-to-heads break BRS's "one opponent moves, the others pass" model. Their focus search keeps the
  spirit (no coalition) without the pass.
- **SM-MCTS / Decoupled UCT:** Tak, Lanctot & Winands, "Monte Carlo Tree Search Variants for
  Simultaneous Move Games" (CIG 2014): decoupled UCT is best across 9 games despite no convergence
  guarantee. Perick, St-Pierre, Lanctot & Winands on Tron (sm-tron-bnaic2013.pdf): decoupled
  UCB1-Tuned best at 62.3%. https://dke.maastrichtuniversity.nl/m.winands/documents/sm-tron-bnaic2013.pdf
- **Albatross** (Mahlau, Schubert, Rosenhahn, ICML 2024), https://arxiv.org/abs/2402.03136:
  AlphaZero for simultaneous games with a smooth-best-response logit-equilibrium opponent model.
  4-player Battlesnake is a benchmark. It exploits weak agents where plain AlphaZero cannot. snek3
  implements it.

### 2.10 The snakes we have to beat for #1: what is known about each
| Snake | Open source? | What it is (evidence) |
|---|---|---|
| **Tensor Terror Zero** (misha, Python, self-hosted) | No repo found (GitHub search for the name, author, code) | Name plus Python plus "Zero" points to an AlphaZero-style policy/value net with search. #1 after only 212 games with 50% wins in 4-player and 61.7% in duels. Median latency 247 ms, so it uses about half the budget, consistent with a fixed simulation count. Its deaths in our sample are mostly head-collisions (10 of 13). Inferred, not confirmed. |
| **AlphaSlinky / AlphaSlinky-256 / AlphaSlinky-Policy** (nathanWolo, AWS) | **The training stack is open:** https://github.com/nathanWolo/slinky (JAX Battlesnake env matched to the official rules, trainers, checkpoints, ladder server, AWS Lambda NumPy port). The ladder build is listed as Rust; the Rust serving port is not public. | AlphaZero. The net is a small CNN: 21×21×13 egocentric input (board, food, hazards, own head/body/body countdown, opponent heads split into longer-or-equal and shorter, opponent bodies/countdown, healths, own length) → conv 16→32→32 → dense 256 → 4-logit policy plus tanh value, **312k parameters**, evaluated once per snake from its own view. Search: **decoupled PUCT** (each snake picks its own move by `q + c·P·√N/(1+n)`), first-play urgency −0.2, exact values at terminal states. Self-play: 64 games × 64 simulations, Dirichlet noise, sampling for the first 16 turns, 8 board symmetries, value target = outcome (mutual kill −0.5). About 39k games / 8.4M env steps in **9.7 h on 4 CPU cores** for the duel net. A multi-mode net trained on a GPU sees mode as an input. Strength vs their heuristic snake, Standard: raw net 0.42 share, 64 sims 0.70, 256 sims 0.80, 1024 sims 0.86. "-256" = 256 simulations (38 ms median on the ladder); "-Policy" = raw net, no search. They also published DQN/Rainbow/PPO baselines (the `slinky-baseline-*` ladder snakes); all are weaker than AlphaZero. |
| **rattler** (Snakes Alive) | No | Long-time top snake (about 4.9k games, also top of the global ranking per honey_badger's notes). Latency 245 ms. Nothing public about its method. |
| **Odiodin** (Rust) | No | #1 in Duels (61.7% wins), #6 in Standard. Latency 361 ms (uses the full budget, so probably iterative-deepening search). Plays short in Standard (−3 length at turn 60 in our sample) and sits on the edge more than the others. honey_badger saw it lead early in duels (+1.8 length) and sit on the edge often. Classic search plus heuristics, inferred from latency. |
| **Bwukinator** (Bwuk, Rust, self-hosted) | No | #2 in Duels, #7 in Standard. Latency 445 ms with a high timeout rate (honey_badger counted 16 per 10k moves). Short in Standard (−2.9 at turn 60, −4.4 at turn 100) yet wins 30%. Deep time-limited search, inferred. |
| NMC² (wiggels, Rust) | No | 319 ms, 0 timeouts in 10k moves. Most central (3.99) and least edge (10-12%). Wins duels without a length lead. |
| Return of the Greg (brensch, Rust) | **Yes:** https://github.com/brensch/snek3 | AlphaZero with decoupled PUCT plus a tch net. About 340 KB checkpoint in the repo. 409 ms median. The longest snake in our sample (+0.1 lead at turn 60). |
| Natrix Portia / Bianca (q3ok, Rust) | No | #4 and #6 in Duels with 60-63% wins after about 400 games. honey_badger went 1-25 against them. The owner's other repos are RL/NN game agents, so likely learned. |

**How the nets fit in 500 ms on CPU:** they are tiny.
- slinky's 312k-parameter CNN costs 0.26 ms per call; az-64 is 7 ms per move and az-256 is 26 ms in
  their batched JAX benchmark. AlphaSlinky-256 answers in a 38 ms median on the ladder.
- A plain Rust MCTS without a net does about 24k simulations per 500 ms on one core (slinky
  benchmark), and az-64 already equals plain MCTS at 2-4k simulations.
- So inference cost is not the obstacle. Training data and a training pipeline are.
- Options in Rust: hand-written conv/dense layers with fixed weights (fast, no dependencies), `tract`
  or `ort` (ONNX), or tch/libtorch as snek3 does.

**Bulk game data:**
- No public bulk download exists today. The arena archives every game to a private GCS bucket
  (`battlesnake-game-backups`, zstd JSON per game; `docs/game-archive.md` in BattlesnakeOfficial/arena).
- coreyja's "Battlesnake in 2026" post (https://coreyja.com/posts/battlesnake-in-2026/) says daily
  bundles of about 20-30k games are *planned*, possibly with extended access for GitHub Sponsors.
- `GET /api/games` (listing) needs an API token. Single games (`/api/games/{id}` plus `/frames`) are
  public, and game ids appear on leaderboard entry pages. honey_badger collected about 6k games this
  way (`tools/arena.py sync`, about 40 games/min).
- For training, **self-play in our own simulator** is the main source (that is how AlphaSlinky and
  snek3 were trained). Arena games of top snakes are for evaluation and for imitation warm-starts.

## 3. Cross-cutting patterns: what the strong snakes share
1. **Voronoi / flood-fill territory that knows about tails** is the universal core. We already have it
   (`eval.rs::territory`).
2. **Don't let the whole table gang up on you in search.** Every documented 4-player snake that moved
   beyond plain paranoid search got stronger: focus search (honey_badger), ≤4 joint enemy moves
   ordered by history (Shapeshifter), MCTS / decoupled UCT (snek3, bene, Irene).
3. **Eat early, get 2-4 longer than the longest rival, then stop caring.** Capped length lead with a
   large weight (Hobbs cap 3, Shapeshifter log-scaled, honey_badger cap 10 with lead 4). In 4-player,
   go for food below about 85 HP (Hobbs). Top snakes eat about 20 food per game.
4. **Search engineering:** move ordering (killers/history/TT move), root parallelism, and extensions
   when heads are close (quiescence) or a move is forced.
5. **Weights by game phase:** territory matters little early and decides the late game; length matters
   early. Shapeshifter blends two weight sets by turn. honey_badger found territory only predicts duel
   wins once the board fills (sum of lengths ≥ about 50).
6. **Mode profiles:** separate weight sets for duel, Royale and Constrictor (all three snakes do this).
7. **Latency engineering:** measure network overhead, answer early when a timeout would be fatal.
8. **Testing against real games**, not only self-play (move agreement with top snakes, regression
   tests from lost games).

## 4. Where this contradicts our current design
- **Paranoid coalition of the 2 nearest opponents at every ply** (`search.rs::min_node` enumerates the
  full joint product of `relevant()` opponents). This is the design honey_badger had, measured as too
  passive (edge-hugging, short, last 32%), and replaced. **Keep ply 1 paranoid, drop the coalition
  below it.**
- **Hunger only below 40 HP** (`params.rs` `hunger_health: 40`), plus "or when not longer than the max
  opponent + 1". Hobbs measured 85 as much better than 60 in 4-player. Top snakes eat at turn 2 and
  reach length 8-9 by turn 60.
- **Food distance counts only Voronoi-owned food** (`territory()` sets `food_dist` only for food the
  snake owns) → no gradient toward contested food. honey_badger: +110 from fixing this.
- **"No food" penalty fires when the board is empty in search** (`evaluate`: `w_no_food` when
  `fd == 999` and health < 40). Our search never spawns food, so eating the last food scores like
  starving. honey_badger's identical bug was worth +301 Elo once fixed.
- **Len cap 4 with weight 60** is roughly in line with what works (Hobbs cap 3). Keep it.
- **Unsearched opponents' default move** (`default_move`) only maximises their onward safe moves. It
  ignores head-to-head danger, food and traps. honey_badger's "smart" move is better.
- **Fixed 150 ms latency reserve** (`latency_ms`) and no timeout-aware early return.
- **On a search panic, `main.rs::mv` answers "up"** (possibly into a wall). It should answer the first
  safe move.

## 5. Our own sample of top-snake Standard games
How the sample was taken: 70 recent Standard games, picked from the entry pages of the top 10 snakes.
Fetched read-only from the public `GET /api/games/{id}` and `/api/games/{id}/frames?offset=&limit=100`
at ≤ 1 req/s. The scripts and raw JSON are in the session scratchpad and were not kept. Samples are
small (11-23 games per snake), so treat the per-snake numbers as rough.

- **Game length:** median 379 turns, mean 415, p10 219, p90 641. Standard games between strong snakes
  are long, so territory and end-game play decide them, not openings alone.
- **Death causes (213 deaths):** head-collision 123 (58%), self-collision 43 (mostly being boxed in),
  snake-collision 29, wall 15, starvation 3. Head-to-heads, including the final 1v1 phase, are where
  games end. That argues for head-distance extensions (item 5) and good duel endgames.
- **Per snake** (mean place, 1 = best; "lead" = our length minus the longest other snake; ctr = Manhattan
  distance from the centre; edge = share of moves on the outer ring; hp3 = mean health while ≥ 3 alive;
  lat = median engine-measured latency):

| Snake | games | place | win | len60 | lead60 | len100 | ctr <t30 | edge <t30 | hp3 | lat50 ms |
|---|---|---|---|---|---|---|---|---|---|---|
| Tensor Terror Zero | 22 | **1.73** | 41% | 8.0 | −1.5 | 11.0 | 4.3 | 15% | 86 | 247 |
| Oberon Orange | 23 | 2.04 | 35% | 8.2 | −1.0 | 10.5 | 4.3 | 15% | 87 | 392 |
| rattler | 20 | 2.25 | 30% | 7.2 | −1.9 | 9.3 | 4.6 | 18% | 84 | 245 |
| Shai-Hulud v5 | 11 | 2.36 | 36% | 7.7 | −0.7 | 9.6 | 5.0 | 24% | 84 | 343 |
| Return of the Greg | 17 | 2.41 | 12% | **9.3** | **+0.1** | **11.7** | 4.2 | 15% | 89 | 409 |
| honey_badger | 22 | 2.45 | 27% | 7.7 | −2.1 | 10.8 | 4.0 | 11% | 88 | 381 |
| AlphaSlinky-256 | 20 | 2.60 | 5% | 8.2 | −1.4 | 10.7 | 4.5 | 18% | 87 | **38** |
| AlphaSlinky | 22 | 2.64 | 14% | 8.1 | −1.0 | 10.7 | 4.6 | 20% | 88 | 226 |
| Bwukinator | 23 | 2.83 | 30% | 6.4 | −2.9 | 8.1 | 4.3 | 13% | 82 | 445 |
| NMC² | 20 | 2.85 | 25% | 7.3 | −1.6 | 9.6 | 4.0 | 10% | 84 | 319 |
| Odiodin | 20 | 2.85 | 25% | 6.9 | −3.1 | 9.3 | 4.8 | 19% | 81 | 361 |

What it suggests:
- Every top snake keeps **health in the mid-80s while 3-4 are alive**, which means it eats often. Our
  `hunger_health` of 40 would leave us far hungrier and shorter. This matches Hobbs's 85 threshold.
- They stay central: 4.0-4.8 from the centre and 10-20% on the edge in the first 30 turns.
  honey_badger before its focus search: 6.3 / 38%.
- **Length is not everything.** Bwukinator and Odiodin are the shortest and still win 25-30%. The
  common factor is avoiding being last: territory and safe head-to-head play.
- AlphaSlinky-256 answers in a median 38 ms. A small net plus 256 simulations is cheap on CPU.
- Our own entry "Cache Me Outside" was registered with 0 of 10 placement games played at the time of
  reading.

## 6. What we should do next (ranked)

Impact estimates use honey_badger's and Hobbs's measured numbers where the change is the same.
Effort: S = under half a day, M = 1-2 days, L = a week, XL = weeks.

1. **Focus search instead of the coalition (4-player).** `search.rs`: add `focus: Option<usize>` and
   `focus_reach` to `Searcher`. In `relevant()` (or a new `free_opponents(st, ply)`): at ply 0 keep
   today's set. At ply ≥ 1 only the focus opponent plus any opponent with head distance ≤ 1 (= ≤ 2 for
   head-to-head threats; honey_badger found 1 better than 2) chooses freely. Everyone else plays
   `default_move`. In `choose_move`, when ≥ 2 opponents are alive, run one search per opponent (each
   iterative-deepening iteration over all (root move, focus) pairs). Root value = min over focus
   searches, with alpha shared across them. Params: `SNAKE_FOCUS=1`, `SNAKE_FOCUS_REACH=1`.
   *Impact: high* (+50 to +100 Elo self-play for them; fewer last places, which is what the
   placement-based rating rewards). *Effort: M.*
2. **Food fixes in `eval.rs::evaluate` / `territory`.** *Impact: high* (+150 to +300 Elo combined for
   honey_badger; 72% for Hobbs from the threshold alone). *Effort: S.* Four parts:
   - (a) If `st.food` is empty, don't apply `w_no_food` / `w_starve`. Use health only.
   - (b) Also give a distance to the nearest *contested or any* food, not just owned food. For example,
     `food_dist_any` from the BFS `dist[]` for cells we reach first or tie, at about a third of the
     weight of owned food.
   - (c) An eat-early bonus: track `ate_at_ply` for snake 0 in `State::advance`/search and add
     `w_eat * 0.85^ply`, so eating now beats hovering next to food at the horizon.
   - (d) 4-player: `hunger_health` 40 → about 85 (only when ≥ 2 opponents are alive; keep about 40-60
     in duels). Test 70/85.
3. **Search speed and ordering.** *Impact: high* (about +1-2 ply. Half the time cost honey_badger
   24 Elo in Standard and 65 in duels, so the reverse should gain about that much). *Effort: M.* Parts:
   - (a) Killer moves for our move and for the opponents' joint move per ply, plus the PV move first.
     Today `min_node` enumerates opponent moves in fixed odometer order and `max_node` in `DIRS` order.
   - (b) **Root parallelism:** one thread per root move (or per (root, focus) pair after item 1) with a
     shared atomic alpha. We have 18 cores locally and 4 on Oracle; today we use one.
   - (c) Remove the per-leaf heap allocation in `territory()` (`Vec::with_capacity` twice per call):
     use fixed arrays or a `u128` bitboard BFS (11×11 = 121 bits). Also make `cell_blocked_next`
     (linear scan of every body per call) an occupancy bitmask built once per node.
   - Optional: Shapeshifter-style "each enemy move appears at least once" joint-move generation for
     nodes with 3 free opponents.
4. **Timeout safety and latency budget (`main.rs::mv`).** *Impact: medium* (timeouts decided about 9%
   of honey_badger's duel losses). *Effort: S.* Parts:
   - Read `you.latency` (the engine's measured round trip for our previous move, already in
     `api.rs`). Network overhead = latency − our compute time last turn. Budget = timeout − overhead −
     safety.
   - If the straight-ahead move (what the engine plays on a timeout) is unsafe, cap the budget about
     100 ms lower.
   - On a panic, return the first safe move, not "up".
5. **Quiescence / extensions at the horizon (`search.rs::max_node`).** If depth hits 0 while any
   opponent head is within Manhattan distance 2 of ours, extend up to 2-4 plies (Shapeshifter extends 5).
   If we have only one safe move and the opponents' product is 1, don't count the ply. *Impact: medium*
   (fewer horizon blunders in head-to-heads and corridor traps; head-collision is the top death cause
   in top games). *Effort: S.*
6. **Better default move for unsearched opponents (`search.rs::default_move`).** Avoid cells adjacent to
   equal-or-longer heads, avoid tiny regions, pull to food when hungry or not the longest, slight
   centre pull (honey_badger `smart_move_p`). This matters more once item 1 makes more opponents
   "unsearched". *Impact: medium. Effort: S.*
7. **Eval terms (`eval.rs`), each behind a param:**
   - Checkerboard parity bound on our area at weight 0.5 (honey_badger +25 in all modes). Area
     `A = min(black, white)·2 + (black ≠ white)`; blend `0.5·A + 0.5·raw`.
   - Tail-control diff (Shapeshifter: whose Voronoi region holds each tail; weights 6 early / 20 late).
   - Edge penalty in multiplayer (honey_badger edge 3 plus trap 12: +26).
   - Phase blending: scale the territory weight up with total snake length / turn and length terms
     down. Shapeshifter blends by turn. honey_badger found territory predicts duel outcomes only when
     the sum of lengths is ≥ about 50.
   *Impact: medium. Effort: S each.*
8. **Mode profiles (`params.rs` + pick by `ctx.mode` / alive count):**
   - Duel: hunger about 60, larger length lead early, territory heavier late, endgame solver when
     separated (Shapeshifter `endgame.rs`).
   - Royale: hunger_health about 90, health weight up (+58 for honey_badger).
   - Constrictor: no food or length terms (we already skip them), opponent-area weight about equal to
     ours plus a small sum-of-opponents term (+68), draw = 0 not loss.
   *Impact: medium on the side ladders. Effort: S-M.*
9. **Test harness against reality.** Build a small fetcher for the public arena API
   (`/api/games/{id}`, `/api/games/{id}/frames?offset=&limit=100`; game ids come from leaderboard entry
   pages). Keep the 1 req/s rate. Then a **move-agreement test**: run our search on positions from
   games that top snakes won and score % agreement, as in honey_badger's `agree.rs`. Add
   **regression tests from our lost games** (WbaN314). Self-play alone hides shared flaws (late
   eating). *Impact: high leverage on every later change. Effort: M.*
10. **Tree reuse / pondering** (bene-snake): keep searching between requests and reuse the subtree that
    matches the opponents' actual moves. *Impact: low-medium for alpha-beta (a TT would make reuse
    automatic). Effort: M.*
11. **Long-term: learned value net plus decoupled-PUCT MCTS (AlphaZero / Albatross).** The two snakes
    winning about 50% of 4-player games (Tensor Terror Zero, Return of the Greg) are in this family.
    snek3 is a working open-source Rust reference (rules, encoding, DUCT, trainer, server). A cheaper
    first step: a small value net or a gradient-boosted model as a leaf eval inside our alpha-beta,
    trained on outcomes of arena games plus self-play. honey_badger found a GBM beats their hand eval
    at predicting late-duel winners (AUC 0.70 vs 0.63). *Impact: potentially the largest. Effort: XL.*

Things to *not* do (measured negative elsewhere): Best-Reply Search in 4-player (−53). Limiting opponent
reach to ≤ 7 (−61 to −133; our `opp_radius` 8 is fine, don't lower it). Uncapped length terms or
always-hungry (100 HP threshold loses every decisive game for Hobbs). Fitting weights by logistic
regression on 4-player games.

## 7. Path to #1: from search plus heuristics to a learned-eval snake

The top of Standard is split. Two AlphaZero-style snakes win about 50% (Tensor Terror Zero, Return of
the Greg) and AlphaSlinky sits at #3. The classic search snakes (Odiodin, Bwukinator, NMC², honey_badger)
cluster just below. **Heuristic search alone gets us to roughly #5-#10. #1 almost certainly needs a
learned evaluation.** The plan is staged so every stage ships something stronger:

**Stage A (days): catch up with the best hand-written snakes.** Items 1-6 above: focus search, food
fixes, speed and ordering, timeouts, extensions, smart default move. Target: honey_badger level, about
60 rating, in the top 10.

**Stage B (about 1 week): infrastructure a learned eval needs anyway.**
1. *Fast simulator:* our `bin/arena` already ports the exact rules. Add a bitboard state (u128 for
   11×11) so self-play runs at 10^5-10^6 steps/s on 18 cores.
2. *Encoder:* a feature planes function with the same 13 channels slinky uses (egocentric 21×21:
   board mask, food, hazards, own head/body/countdown, opponent heads ≥/<, opponent bodies/countdown,
   healths, length). Use it for both training and serving so they cannot diverge.
3. *Data:* self-play games from our Stage-A bot (search moves plus final placement), and top-snake
   arena games (public per-game API, ≤ 1 req/s) as an evaluation set and imitation targets.
4. *Evaluation harness:* move agreement on top-snake wins (section 6 item 9) plus SPRT-style matches
   in `bin/arena`.

**Stage C (1-2 weeks): learned value as the leaf eval inside our alpha-beta ("NNUE-style").**
- **Net:** small (2-3 conv layers or an MLP over hand features, ≤ 300k parameters). Inference in
  plain Rust with fixed weights, no runtime dependency, ≤ 5-10 µs per leaf with SIMD. Blend it with
  the Voronoi eval at first.
- **Training:**
  - Target = final placement reward (+1, +⅓, −⅓, −1 as in slinky's `placement_reward`), or win/loss
    for duels.
  - Positions come from self-play of the Stage-A bot with some move noise, then iterate: new net →
    new self-play.
  - Train in PyTorch/JAX on the Mac, export weights to a `.bin` the Rust server loads.
  - Bonus: a policy head can order moves at max nodes.
- **Why first:** this keeps our depth and tactical safety (alpha-beta proves short losses) and only
  replaces the weakest part, the hand eval. honey_badger found eval weights stuck: a GBM already beats
  their hand eval at predicting late-duel winners (AUC 0.70 vs 0.63). Expected: a clear step in
  duels and late Standard, where territory and parity dominate.

**Stage D (2-4 weeks, the real #1 attempt): AlphaZero with decoupled PUCT, keeping alpha-beta as a
safety net.**
- **Search:** simultaneous-move MCTS where each snake selects its own move with PUCT using the net's
  priors (slinky/snek3 recipe). Batch leaf evaluations, use multiple threads with virtual loss, and
  reuse the tree between turns (bene-snake pondering).
- **Training:**
  - Self-play with 64-128 simulations per move, Dirichlet noise at the root, temperature sampling
    for the first 16 turns, 8 board symmetries.
  - Value = final placement, policy = root visit shares. One net with a mode input for
    Standard/Duel/Royale/Constrictor.
  - Budget: slinky reached strong duel play in about 10 h on 4 CPU cores with a 312k-parameter net. A
    GPU (or the 18-core Mac running overnight) plus more steps is what separates AlphaSlinky from
    Tensor Terror Zero.
  - Warm-start the policy by imitating the Stage-C bot and top-snake arena games to skip the random
    phase.
- **Safety layer:** keep a short paranoid/focus alpha-beta (or bene-snake's tactical prover) at the
  root. Veto any move that loses by force within 2-4 turns. Use the alpha-beta move whenever MCTS
  visit counts are too low (Shapeshifter's MCTS-fallback idea, in reverse).
- **Exploiting weaker snakes:** Albatross's logit-equilibrium opponent model (snek3 `eqsearch.rs`)
  can exploit weaker opponents. Most of a 4-player lobby is weaker than us, so this is free rating
  once the net is good.
- **Gate:** ship only when the MCTS snake beats the Stage-C snake in local 4-player and duel matches
  (≥ 400 games, SPRT) *and* move agreement with top-snake wins doesn't drop.

**Serving budget:** a 312k-parameter conv net costs about 0.1-0.3 ms per call on one core, so
1-2k simulations per move fit in 300 ms on 4 Oracle ARM cores. Weights are a few hundred KB, shipped
next to the binary.
