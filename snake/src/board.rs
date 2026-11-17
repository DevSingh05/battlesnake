//! Fast internal game state and an exact port of the official rules
//! (reference/rules/standard.go, constrictor.go). Hazards are static inside search,
//! except for the optional Royale "next shrink ring" (see `Ctx::ring_damage`).
//! Rule tests ported from the Go engine live in tests/rules.rs.

use crate::api::{Coord, GameState};

pub const MAX_CELLS: usize = 25 * 25;
pub const MAX_HEALTH: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

pub const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

impl Dir {
    pub fn name(self) -> &'static str {
        match self {
            Dir::Up => "up",
            Dir::Down => "down",
            Dir::Left => "left",
            Dir::Right => "right",
        }
    }
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, 1),
            Dir::Down => (0, -1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
    pub fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Standard,
    Constrictor,
    Royale,
}

/// Static per-game context shared by every search node.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub w: i32,
    pub h: i32,
    pub mode: Mode,
    pub hazard_damage: i32,
    /// Number of hazard entries stacked on each cell (damage applies per entry).
    pub hazard: Vec<u8>,
    /// Royale: turns between shrinks (0 = no shrinking known).
    pub shrink_every: i32,
    /// Royale shrink look-ahead (off when ring_damage == 0): from turn `ring_turn` on, cells with
    /// ring[c] = 1 (the border of the current safe zone) take `ring_damage` extra damage per turn.
    /// The real shrink hits one random side for full damage; this spreads the expected damage.
    pub ring: Vec<u8>,
    pub ring_damage: i32,
    pub ring_turn: i32,
    /// Search acceleration tables, valid only after `prepare()` (search calls it on its own copy;
    /// anything that edits `hazard` afterwards must call it again).
    pub prepared: bool,
    /// nb[c][d] = neighbour of cell c in direction d (Dir order), or NONE.
    pub nb: Vec<[u16; 4]>,
    /// u128 bitboards (boards up to 128 cells): all cells, column 0, column w-1, hazards.
    pub bb_full: u128,
    pub bb_col0: u128,
    pub bb_coll: u128,
    pub bb_hazard: u128,
    /// Cells with (x + y) even.
    pub bb_even: u128,
    /// Next-shrink ring cells (Royale, see `ring`).
    pub bb_ring: u128,
}

/// Off-board marker in `Ctx::nb`.
pub const NONE: u16 = u16::MAX;

impl Ctx {
    pub fn new(w: i32, h: i32, mode: Mode) -> Ctx {
        Ctx {
            w,
            h,
            mode,
            hazard_damage: 0,
            hazard: vec![0; (w * h) as usize],
            shrink_every: 0,
            ring: vec![0; (w * h) as usize],
            ring_damage: 0,
            ring_turn: i32::MAX,
            prepared: false,
            nb: Vec::new(),
            bb_full: 0,
            bb_col0: 0,
            bb_coll: 0,
            bb_hazard: 0,
            bb_even: 0,
            bb_ring: 0,
        }
    }

    /// Build the neighbour table and bitboards used by the search fast paths.
    pub fn prepare(&mut self) {
        let (w, h) = (self.w, self.h);
        self.nb = vec![[NONE; 4]; (w * h) as usize];
        let (mut full, mut c0, mut cl, mut hz, mut ev, mut rg) = (0u128, 0u128, 0u128, 0u128, 0u128, 0u128);
        let small = self.bitboard_ok();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                for d in DIRS {
                    if let Some(n) = self.step(i as u16, d) {
                        self.nb[i][d.idx()] = n;
                    }
                }
                if small {
                    let b = 1u128 << i;
                    full |= b;
                    if x == 0 {
                        c0 |= b;
                    }
                    if x == w - 1 {
                        cl |= b;
                    }
                    if self.hazard[i] > 0 {
                        hz |= b;
                    }
                    if (x + y) & 1 == 0 {
                        ev |= b;
                    }
                    if self.ring[i] > 0 {
                        rg |= b;
                    }
                }
            }
        }
        self.bb_full = full;
        self.bb_col0 = c0;
        self.bb_coll = cl;
        self.bb_hazard = hz;
        self.bb_even = ev;
        self.bb_ring = rg;
        self.prepared = true;
    }

    /// True when the board fits a u128 bitboard.
    #[inline]
    pub fn bitboard_ok(&self) -> bool {
        self.cells() <= 128
    }

    /// All cells adjacent to a cell in `f` (needs `prepare()` and a bitboard-sized board).
    #[inline]
    pub fn expand(&self, f: u128) -> u128 {
        let w = self.w as u32;
        ((f << w) & self.bb_full) | (f >> w) | ((f & !self.bb_coll) << 1) | ((f & !self.bb_col0) >> 1)
    }

    /// Mark the border of the current non-hazard rectangle as the next-shrink ring and enable
    /// ring damage from the next shrink turn after `turn`. No-op unless shrink_every > 0.
    pub fn set_shrink_ring(&mut self, turn: i32, damage: i32) {
        if self.shrink_every <= 0 {
            return;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (self.w, -1, self.h, -1);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.hazard[self.idx(x, y) as usize] == 0 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        if x1 < 0 {
            return;
        }
        for v in self.ring.iter_mut() {
            *v = 0;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                if x == x0 || x == x1 || y == y0 || y == y1 {
                    let i = self.idx(x, y) as usize;
                    if self.hazard[i] == 0 {
                        self.ring[i] = 1;
                    }
                }
            }
        }
        self.ring_damage = damage;
        self.ring_turn = (turn / self.shrink_every + 1) * self.shrink_every;
    }

    #[inline]
    pub fn cells(&self) -> usize {
        (self.w * self.h) as usize
    }
    #[inline]
    pub fn idx(&self, x: i32, y: i32) -> u16 {
        (y * self.w + x) as u16
    }
    #[inline]
    pub fn xy(&self, i: u16) -> (i32, i32) {
        let i = i as i32;
        (i % self.w, i / self.w)
    }
    /// Neighbour of cell `i` in direction `d`, or None if off-board.
    #[inline]
    pub fn step(&self, i: u16, d: Dir) -> Option<u16> {
        let (x, y) = self.xy(i);
        let (dx, dy) = d.delta();
        let (nx, ny) = (x + dx, y + dy);
        if nx < 0 || ny < 0 || nx >= self.w || ny >= self.h {
            None
        } else {
            Some(self.idx(nx, ny))
        }
    }
    #[inline]
    pub fn dist(&self, a: u16, b: u16) -> i32 {
        let (ax, ay) = self.xy(a);
        let (bx, by) = self.xy(b);
        (ax - bx).abs() + (ay - by).abs()
    }
}

#[derive(Clone, Debug)]
pub struct Snake {
    /// Head first.
    pub body: Vec<u16>,
    pub health: i32,
    pub alive: bool,
}

impl Snake {
    #[inline]
    pub fn head(&self) -> u16 {
        self.body[0]
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.body.len()
    }
    /// Direction from neck to head (None when coiled at the start).
    pub fn facing(&self, ctx: &Ctx) -> Option<Dir> {
        if self.body.len() < 2 || self.body[0] == self.body[1] {
            return None;
        }
        DIRS.iter().copied().find(|&d| ctx.step(self.body[1], d) == Some(self.body[0]))
    }
}

pub const MAX_SNAKES: usize = 16;
const UNDO_FOOD: usize = 24;

/// What `State::undo` needs to revert one `advance_undo`.
#[derive(Clone, Debug)]
pub struct Undo {
    turn: i32,
    len: [u16; MAX_SNAKES],
    tail: [u16; MAX_SNAKES],
    health: [i32; MAX_SNAKES],
    alive: u32,
    moved: u32,
    food: [u16; UNDO_FOOD],
    nfood: u8,
    food_heap: Option<Vec<u16>>,
}

#[derive(Clone, Debug)]
pub struct State {
    pub turn: i32,
    pub snakes: Vec<Snake>,
    pub food: Vec<u16>,
}

impl State {
    /// Build (ctx, state, our index) from an API request. Our snake is index 0.
    pub fn from_api(gs: &GameState) -> (Ctx, State) {
        let w = gs.board.width;
        let h = gs.board.height;
        let name = gs.game.ruleset.name.to_lowercase();
        let map = gs.game.map.to_lowercase();
        // The arena sends Royale as ruleset "standard" + map "royale" (checked on live games).
        let mode = if name.contains("constrictor") {
            Mode::Constrictor
        } else if name.contains("royale") || map == "royale" {
            Mode::Royale
        } else {
            Mode::Standard
        };
        let mut ctx = Ctx::new(w, h, mode);
        ctx.hazard_damage = gs.game.ruleset.settings.hazard_damage_per_turn;
        if mode == Mode::Royale {
            let n = gs.game.ruleset.settings.royale.shrink_every_n_turns;
            ctx.shrink_every = if n > 0 { n } else { 25 };
        }
        if ctx.hazard_damage == 0 && !gs.board.hazards.is_empty() {
            ctx.hazard_damage = 14;
        }
        let ci = |c: &Coord| -> u16 { (c.y * w + c.x) as u16 };
        for c in &gs.board.hazards {
            if c.x >= 0 && c.y >= 0 && c.x < w && c.y < h {
                let i = ci(c) as usize;
                ctx.hazard[i] = ctx.hazard[i].saturating_add(1);
            }
        }
        let mut snakes = Vec::with_capacity(gs.board.snakes.len());
        let conv = |s: &crate::api::ApiSnake| Snake {
            body: s.body.iter().map(ci).collect(),
            health: s.health,
            alive: true,
        };
        snakes.push(conv(&gs.you));
        for s in &gs.board.snakes {
            if s.id != gs.you.id {
                snakes.push(conv(s));
            }
        }
        let food = gs.board.food.iter().map(ci).collect();
        (ctx, State { turn: gs.turn, snakes, food })
    }

    pub fn alive_count(&self) -> usize {
        self.snakes.iter().filter(|s| s.alive).count()
    }

    /// Apply one simultaneous turn. `moves[i]` is the move for snake i (ignored if dead).
    /// Mirrors the official pipeline: move, starvation, hazard damage, feed, [constrictor grow],
    /// eliminate. Constrictor growth runs before elimination as on the arena (its stages are
    /// feed_snakes -> modify_snakes.always_grow -> elimination); the Go repo runs it after, which
    /// gives the same survivors. No random food spawning (search is deterministic).
    pub fn advance(&mut self, ctx: &Ctx, moves: &[Dir]) {
        let oob = self.move_stage(ctx, moves);
        self.damage_stage(ctx, &oob);
        self.feed_stage(&oob);
        let mut dead = [false; 16];
        for i in 0..self.snakes.len() {
            let s = &self.snakes[i];
            if s.alive && (oob[i] || s.health <= 0) {
                dead[i] = true;
            }
        }
        if ctx.mode == Mode::Constrictor {
            self.grow_stage(&dead);
        }
        self.eliminate_stage(&mut dead);
        self.turn += 1;
    }

    /// Movement. Off-board heads are flagged (we cannot encode them); that body is left as is.
    pub fn move_stage(&mut self, ctx: &Ctx, moves: &[Dir]) -> [bool; 16] {
        let mut oob = [false; 16];
        for i in 0..self.snakes.len() {
            let s = &mut self.snakes[i];
            if !s.alive {
                continue;
            }
            match ctx.step(s.body[0], moves[i]) {
                Some(nh) => {
                    s.body.pop();
                    s.body.insert(0, nh);
                }
                None => oob[i] = true,
            }
        }
        oob
    }

    /// Starvation (-1), then hazard damage once per stacked hazard entry unless food is on the
    /// cell, clamped to 0..=100 (negative damage heals, as in the Go engine).
    pub fn damage_stage(&mut self, ctx: &Ctx, oob: &[bool; 16]) {
        for i in 0..self.snakes.len() {
            let s = &mut self.snakes[i];
            if !s.alive || oob[i] {
                continue;
            }
            s.health -= 1;
            let h = s.body[0] as usize;
            let mut dmg = ctx.hazard[h] as i32 * ctx.hazard_damage;
            if ctx.ring_damage != 0 && ctx.ring[h] != 0 && self.turn >= ctx.ring_turn {
                dmg += ctx.ring_damage;
            }
            if dmg != 0 && !self.food.contains(&s.body[0]) {
                s.health = (s.health - dmg).clamp(0, MAX_HEALTH);
            }
        }
    }

    /// Every alive snake whose head is on food eats it (several snakes can share one food):
    /// health 100, tail duplicated. Eaten food is removed (order of the rest kept).
    pub fn feed_stage(&mut self, oob: &[bool; 16]) {
        if self.food.is_empty() {
            return;
        }
        let n = self.snakes.len();
        let mut k = 0;
        while k < self.food.len() {
            let f = self.food[k];
            let mut hit = false;
            for i in 0..n {
                let s = &mut self.snakes[i];
                if s.alive && !oob[i] && s.body[0] == f {
                    s.health = MAX_HEALTH;
                    let t = *s.body.last().unwrap();
                    s.body.push(t);
                    hit = true;
                }
            }
            if hit {
                self.food.remove(k);
            } else {
                k += 1;
            }
        }
    }

    /// Constrictor: health back to 100, grow unless the tail is already stacked; food removed.
    /// Snakes already out this turn (hazard / out of bounds) are skipped.
    pub fn grow_stage(&mut self, dead: &[bool; 16]) {
        for (i, s) in self.snakes.iter_mut().enumerate() {
            if !s.alive || dead[i] {
                continue;
            }
            s.health = MAX_HEALTH;
            let l = s.body.len();
            if l >= 2 && s.body[l - 1] != s.body[l - 2] {
                let t = s.body[l - 1];
                s.body.push(t);
            }
        }
        self.food.clear();
    }

    /// Elimination on the post-move board. `dead` = snakes already out (out of health / bounds);
    /// they block nobody. Then self/body collision (any segment except the head), then
    /// head-to-head (shorter or equal length dies). Collision deaths are applied together.
    pub fn eliminate_stage(&mut self, dead: &mut [bool; 16]) {
        let n = self.snakes.len();
        for i in 0..n {
            let s = &self.snakes[i];
            if s.alive && s.health <= 0 {
                dead[i] = true;
            }
        }
        // Cells holding a non-head segment of a surviving snake (fast pre-check for the scan).
        let mut seg = [0u64; MAX_CELLS / 64 + 1];
        for j in 0..n {
            if self.snakes[j].alive && !dead[j] {
                for &c in &self.snakes[j].body[1..] {
                    seg[c as usize >> 6] |= 1 << (c & 63);
                }
            }
        }
        let mut coll = [false; 16];
        for i in 0..n {
            if !self.snakes[i].alive || dead[i] {
                continue;
            }
            let h = self.snakes[i].body[0];
            let li = self.snakes[i].len();
            let maybe = seg[h as usize >> 6] & (1 << (h & 63)) != 0;
            for j in 0..n {
                if !maybe {
                    break;
                }
                if !self.snakes[j].alive || dead[j] {
                    continue;
                }
                if self.snakes[j].body[1..].contains(&h) {
                    coll[i] = true;
                    break;
                }
            }
            if coll[i] {
                continue;
            }
            for j in 0..n {
                if j == i || !self.snakes[j].alive || dead[j] {
                    continue;
                }
                if self.snakes[j].body[0] == h && li <= self.snakes[j].len() {
                    coll[i] = true;
                    break;
                }
            }
        }
        for i in 0..n {
            if dead[i] || coll[i] {
                self.snakes[i].alive = false;
            }
        }
    }

    /// `advance` that also returns what `undo` needs to revert it. The rules themselves are
    /// exactly `advance`; this only snapshots the few things a turn can change. No heap
    /// allocation once the body / food vectors have their capacity.
    pub fn advance_undo(&mut self, ctx: &Ctx, moves: &[Dir]) -> Undo {
        let n = self.snakes.len();
        let mut u = Undo {
            turn: self.turn,
            len: [0; MAX_SNAKES],
            tail: [0; MAX_SNAKES],
            health: [0; MAX_SNAKES],
            alive: 0,
            moved: 0,
            food: [0; UNDO_FOOD],
            nfood: 0,
            food_heap: None,
        };
        for i in 0..n {
            let s = &self.snakes[i];
            u.health[i] = s.health;
            if !s.alive {
                continue;
            }
            u.alive |= 1 << i;
            u.len[i] = s.body.len() as u16;
            u.tail[i] = *s.body.last().unwrap();
            if ctx.step(s.body[0], moves[i]).is_some() {
                u.moved |= 1 << i;
            }
        }
        if self.food.len() <= UNDO_FOOD {
            u.food[..self.food.len()].copy_from_slice(&self.food);
            u.nfood = self.food.len() as u8;
        } else {
            u.food_heap = Some(self.food.clone());
        }
        self.advance(ctx, moves);
        u
    }

    /// Revert the turn recorded in `u` (the most recent un-reverted `advance_undo`).
    pub fn undo(&mut self, u: &Undo) {
        self.turn = u.turn;
        self.food.clear();
        match &u.food_heap {
            Some(f) => self.food.extend_from_slice(f),
            None => self.food.extend_from_slice(&u.food[..u.nfood as usize]),
        }
        for i in 0..self.snakes.len() {
            let s = &mut self.snakes[i];
            s.health = u.health[i];
            s.alive = u.alive & (1 << i) != 0;
            if u.moved & (1 << i) != 0 {
                s.body.truncate(u.len[i] as usize);
                s.body.remove(0);
                s.body.push(u.tail[i]);
            }
        }
    }

    /// Moves for snake `i` that don't hit a wall, a neck, or a body segment that will
    /// still be there next turn. Head-to-head risk is NOT filtered here.
    pub fn safe_moves(&self, ctx: &Ctx, i: usize) -> ([Dir; 4], usize) {
        let mut out = [Dir::Up; 4];
        let mut k = 0;
        let s = &self.snakes[i];
        if !s.alive {
            return (out, 0);
        }
        for d in DIRS {
            if let Some(nh) = ctx.step(s.head(), d) {
                if !self.cell_blocked_next(nh) {
                    out[k] = d;
                    k += 1;
                }
            }
        }
        (out, k)
    }

    /// Bitboard of the cells `cell_blocked_next` reports as blocked (boards <= 128 cells).
    pub fn blocked_next_bb(&self) -> u128 {
        let mut bb = 0u128;
        for s in &self.snakes {
            if !s.alive {
                continue;
            }
            let l = s.body.len();
            let stacked = l >= 2 && s.body[l - 1] == s.body[l - 2];
            let upto = if stacked { l } else { l - 1 };
            for &c in &s.body[..upto] {
                bb |= 1u128 << c;
            }
        }
        bb
    }

    /// True if cell will be occupied by a body segment after every snake moves one step
    /// (tails vacate unless the snake just ate, i.e. its tail is stacked).
    pub fn cell_blocked_next(&self, c: u16) -> bool {
        for s in &self.snakes {
            if !s.alive {
                continue;
            }
            let l = s.body.len();
            // Segments 0..l-1 remain (head becomes neck); the last one vacates unless stacked.
            let stacked = l >= 2 && s.body[l - 1] == s.body[l - 2];
            let upto = if stacked { l } else { l - 1 };
            if s.body[..upto].contains(&c) {
                return true;
            }
        }
        false
    }
}
