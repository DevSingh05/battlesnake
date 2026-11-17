# Arena, ladder and hosting

## arena.battlesnake.com (checked 17 Nov 2026, 3 AM EST)
- New community platform (the core team rewrote it in Rust in 2026; play.battlesnake.com is the old site).
- Four ranked ladders, all 11x11: **Standard** (74 snakes), **Duels** (76, 1v1), **Royale** (53),
  **Constrictor** (43). One server URL can enter all four (`game.ruleset.name` tells the mode).
- Matchmaker runs about every 14 minutes, so ~100 games/day per ladder. Standard games are 4 snakes.
- Rating: Weng-Lin (OpenSkill), shown = mu - 3*sigma (rattler: mu 65.46, sigma 0.35 -> 64.4).
  So **consistency counts**: an early death costs more than a lucky win gains.
- Standard top (17 Nov): Tensor Terror Zero 66.0 (Python, NN), rattler 64.4, AlphaSlinky 64.0 (Rust),
  Oberon Orange 63.1, AlphaSlinky-256, Odiodin 60.7 (Rust), honey_badger, Bwukinator, NMC2 ...
  #30 is about 50.7; most of the top 20 is Rust.
- Duels top: Odiodin 52.7, Bwukinator 51.9, NMC2 49.3. Win% ~60 at the top.
- Sign-in is GitHub; you register a snake (name + URL) and join a ladder from its page.

## Hosting: what and why
The snake is a web server. The arena calls it every turn, 24/7, whenever the matchmaker puts it in a game.
- It must be **up all the time**: if it doesn't answer, it keeps going straight and usually dies -> rating drops.
- 500 ms per move **includes the network round trip**. Less latency = more search time = stronger snake.
- Engine regions (you pick one per snake): US-WEST (Oregon), US-EAST (Virginia), EUROPE (Netherlands), all GCP.

## Free options, ranked for us
1. **Oracle Cloud Always Free (Ampere A1)**: up to 4 ARM cores + 24 GB RAM, free forever, region
   us-ashburn-1 (Virginia, next to US-EAST). Best free compute by far. Needs a card for sign-up
   verification (not charged). ARM capacity is sometimes "out of stock"; retrying works.
2. **The Mac + Cloudflare quick tunnel** (`cloudflared tunnel --url http://localhost:7400`): free, no
   account, 18 cores. Downsides: dies when the lid closes / Mac sleeps / wifi drops; the trycloudflare URL
   changes on every restart (then the snake URL on the arena must be edited). Fine to start and test.
3. GCP e2-micro free tier (us-east1): free forever but 2 shared vCPU at 25% -> very weak for search.
4. Fly.io / Railway / Render: no real free tier any more, or they sleep when idle (bad).

Plan: start on the Mac (to get on the ladder and collect games), move to Oracle Free once the user creates
the account. The server is one static Rust binary, so moving is a copy + systemd unit.
