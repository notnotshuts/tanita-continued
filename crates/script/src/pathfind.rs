use pyo3::prelude::*;
use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap, HashSet, VecDeque},
};

type Edge = (f64, f64, f64, f64, f64, f64, f64, f64);

struct Poly {
    edges: Vec<Edge>,
    minx: f64,
    maxx: f64,
    miny: f64,
    maxy: f64,
}

impl Poly {
    fn from_pts(pts: &[(f64, f64)]) -> Option<Self> {
        let n = pts.len();
        if n < 3 {
            return None;
        }
        let mut minx = f64::INFINITY;
        let mut maxx = f64::NEG_INFINITY;
        let mut miny = f64::INFINITY;
        let mut maxy = f64::NEG_INFINITY;
        let mut edges = Vec::with_capacity(n);
        for i in 0..n {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % n];
            minx = minx.min(x1);
            maxx = maxx.max(x1);
            miny = miny.min(y1);
            maxy = maxy.max(y1);
            edges.push((
                x1,
                y1,
                x2,
                y2,
                x1.min(x2),
                x1.max(x2),
                y1.min(y2),
                y1.max(y2),
            ));
        }
        Some(Self {
            edges,
            minx,
            maxx,
            miny,
            maxy,
        })
    }

    #[inline]
    fn contains(&self, px: f64, py: f64) -> bool {
        if px < self.minx || px > self.maxx || py < self.miny || py > self.maxy {
            return false;
        }
        let mut inside = false;
        for &(ax, ay, bx, by, _, _, _, _) in &self.edges {
            if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax {
                inside = !inside;
            }
        }
        inside
    }
}

#[inline]
fn point_ok(px: f64, py: f64, outer: &Poly, blocks: &[Poly]) -> bool {
    outer.contains(px, py) && !blocks.iter().any(|b| b.contains(px, py))
}

fn segment_clear(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    outer: &Poly,
    blocks: &[Poly],
    trapped: &[usize],
) -> bool {
    if ax == bx && ay == by {
        return point_ok(ax, ay, outer, blocks);
    }
    let sminx = ax.min(bx);
    let smaxx = ax.max(bx);
    let sminy = ay.min(by);
    let smaxy = ay.max(by);
    let dx = bx - ax;
    let dy = by - ay;
    let mut ts = Vec::with_capacity(8);
    ts.push(0.0f64);
    ts.push(1.0f64);
    let has_trapped = !trapped.is_empty();
    for poly in std::iter::once(outer).chain(blocks.iter()) {
        if smaxx < poly.minx - 1e-9
            || sminx > poly.maxx + 1e-9
            || smaxy < poly.miny - 1e-9
            || sminy > poly.maxy + 1e-9
        {
            continue;
        }
        for &(x1, y1, x2, y2, exmin, exmax, eymin, eymax) in &poly.edges {
            if smaxx < exmin - 1e-9
                || sminx > exmax + 1e-9
                || smaxy < eymin - 1e-9
                || sminy > eymax + 1e-9
            {
                continue;
            }
            let ex = x2 - x1;
            let ey = y2 - y1;
            let denom = dx * ey - dy * ex;
            let qx = x1 - ax;
            let qy = y1 - ay;
            if denom.abs() > 1e-12 {
                let t = (qx * ey - qy * ex) / denom;
                let u = (qx * dy - qy * dx) / denom;
                if !has_trapped && t > 1e-9 && t < 1.0 - 1e-9 && u > 1e-9 && u < 1.0 - 1e-9 {
                    return false;
                }
                if (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
                    ts.push(t.clamp(0.0, 1.0));
                }
            } else if (qx * dy - qy * dx).abs() <= 1e-9 * (1.0f64).max(dx.abs() + dy.abs()) {
                let (t1, t2) = if dx.abs() >= dy.abs() {
                    ((x1 - ax) / dx, (x2 - ax) / dx)
                } else {
                    ((y1 - ay) / dy, (y2 - ay) / dy)
                };
                if t1 > 0.0 && t1 < 1.0 {
                    ts.push(t1);
                }
                if t2 > 0.0 && t2 < 1.0 {
                    ts.push(t2);
                }
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    if !has_trapped {
        for w in ts.windows(2) {
            if w[1] - w[0] > 1e-9 {
                let tm = 0.5 * (w[0] + w[1]);
                if !point_ok(ax + dx * tm, ay + dy * tm, outer, blocks) {
                    return false;
                }
            }
        }
        return true;
    }
    let mut allowed: Vec<usize> = trapped.to_vec();
    for w in ts.windows(2) {
        if w[1] - w[0] > 1e-9 {
            let tm = 0.5 * (w[0] + w[1]);
            let x = ax + dx * tm;
            let y = ay + dy * tm;
            if !outer.contains(x, y) {
                return false;
            }
            let mut inside = Vec::new();
            for (bi, blk) in blocks.iter().enumerate() {
                if blk.contains(x, y) {
                    if !allowed.contains(&bi) {
                        return false;
                    }
                    inside.push(bi);
                }
            }
            allowed = inside;
        }
    }
    true
}

fn project_goal(a: (f64, f64), b: (f64, f64), outer: &Poly, blocks: &[Poly]) -> Option<(f64, f64)> {
    let passes = [
        (true, b.0, b.1, a.1),
        (false, b.1, b.0, a.0),
        (false, a.1, b.0, a.0),
    ];
    let mut distances = Vec::new();
    for (vertical, fixed, origin, target) in passes {
        let direction = if target > origin { 1.0 } else { -1.0 };
        distances.clear();
        for poly in std::iter::once(outer).chain(blocks.iter()) {
            for &(mut x1, mut y1, mut x2, mut y2, _, _, _, _) in &poly.edges {
                if !vertical {
                    std::mem::swap(&mut x1, &mut y1);
                    std::mem::swap(&mut x2, &mut y2);
                }
                if x1 != x2 && x1.min(x2) <= fixed && fixed <= x1.max(x2) {
                    let crossing = y1 + (fixed - x1) * (y2 - y1) / (x2 - x1);
                    let distance = direction * (crossing - origin);
                    if distance >= 0.0 {
                        distances.push(distance);
                    }
                }
            }
        }
        distances.sort_by(f64::total_cmp);
        for &distance in &distances {
            let value = origin + direction * (distance + 0.25);
            let (x, y) = if vertical {
                (fixed, value)
            } else {
                (value, fixed)
            };
            if point_ok(x, y, outer, blocks) {
                return Some((x, y));
            }
        }
    }
    None
}

fn escape_block(
    a: (f64, f64),
    b: (f64, f64),
    outer: &Poly,
    blocks: &[Poly],
    trapped: &[usize],
) -> Option<(f64, f64)> {
    let mut candidates = Vec::new();
    for &ti in trapped {
        for &(x, y, x2, y2, _, _, _, _) in &blocks[ti].edges {
            let dx = x2 - x;
            let dy = y2 - y;
            let length = dx.hypot(dy);
            if length == 0.0 {
                continue;
            }
            let t = (((a.0 - x) * dx + (a.1 - y) * dy) / (length * length)).clamp(0.0, 1.0);
            for u in [t, 0.0] {
                let px = x + u * dx;
                let py = y + u * dy;
                for sign in [-1.0f64, 1.0f64] {
                    let cx = px - sign * dy / length * 0.01;
                    let cy = py + sign * dx / length * 0.01;
                    candidates.push((
                        (cx - a.0).hypot(cy - a.1),
                        (cx - b.0).hypot(cy - b.1),
                        cx,
                        cy,
                    ));
                }
            }
        }
    }
    candidates.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    for (_, _, cx, cy) in candidates {
        if point_ok(cx, cy, outer, blocks)
            && segment_clear(a.0, a.1, cx, cy, outer, blocks, trapped)
        {
            return Some((cx, cy));
        }
    }
    None
}

fn escape_outside(a: (f64, f64), outer: &Poly, blocks: &[Poly]) -> Option<(f64, f64)> {
    let mut candidates = Vec::new();
    for &(x, y, x2, y2, _, _, _, _) in &outer.edges {
        let dx = x2 - x;
        let dy = y2 - y;
        let length = dx.hypot(dy);
        if length == 0.0 {
            continue;
        }
        let t = (((a.0 - x) * dx + (a.1 - y) * dy) / (length * length)).clamp(0.0, 1.0);
        for u in [t, 0.0, 1.0] {
            let px = x + u * dx;
            let py = y + u * dy;
            for sign in [-1.0f64, 1.0f64] {
                let cx = px - sign * dy / length * 0.25;
                let cy = py + sign * dx / length * 0.25;
                candidates.push(((cx - a.0).hypot(cy - a.1), cx, cy));
            }
        }
    }
    candidates.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (_, cx, cy) in candidates {
        if point_ok(cx, cy, outer, blocks) {
            return Some((cx, cy));
        }
    }
    None
}

fn straighten(pts: Vec<(f64, f64)>, outer: &Poly, blocks: &[Poly]) -> Vec<(f64, f64)> {
    if pts.len() <= 2 {
        return pts;
    }
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);
    let mut cur = 0;
    while cur < pts.len() - 1 {
        let mut nxt = pts.len() - 1;
        while nxt > cur + 1
            && !segment_clear(
                pts[cur].0,
                pts[cur].1,
                pts[nxt].0,
                pts[nxt].1,
                outer,
                blocks,
                &[],
            )
        {
            nxt -= 1;
        }
        out.push(pts[nxt]);
        cur = nxt;
    }
    out
}

fn corner_route(a: (f64, f64), b: (f64, f64), outer: &Poly, blocks: &[Poly]) -> Vec<(f64, f64)> {
    let mut nodes = vec![a];
    let mut seen: HashSet<(u64, u64)> = HashSet::new();
    for poly in std::iter::once(outer).chain(blocks.iter()) {
        for &(x, y, _, _, _, _, _, _) in &poly.edges {
            for (dx, dy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let px = x + dx * 0.01;
                let py = y + dy * 0.01;
                let key = (px.to_bits(), py.to_bits());
                if seen.contains(&key) || !point_ok(px, py, outer, blocks) {
                    continue;
                }
                seen.insert(key);
                nodes.push((px, py));
                if nodes.len() > 512 {
                    return Vec::new();
                }
            }
        }
    }
    let mut todo = VecDeque::new();
    todo.push_back(0usize);
    let mut prev: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut visited = vec![false; nodes.len()];
    visited[0] = true;
    while let Some(i) = todo.pop_front() {
        if segment_clear(nodes[i].0, nodes[i].1, b.0, b.1, outer, blocks, &[]) {
            let mut chain = vec![b];
            let mut cur = Some(i);
            while let Some(idx) = cur {
                chain.push(nodes[idx]);
                cur = prev[idx];
            }
            chain.reverse();
            return chain;
        }
        for j in 1..nodes.len() {
            if !visited[j]
                && segment_clear(
                    nodes[i].0,
                    nodes[i].1,
                    nodes[j].0,
                    nodes[j].1,
                    outer,
                    blocks,
                    &[],
                )
            {
                visited[j] = true;
                prev[j] = Some(i);
                todo.push_back(j);
            }
        }
    }
    Vec::new()
}

#[derive(Clone, Copy)]
struct HeapItem {
    f: f64,
    g: f64,
    cell: (i32, i32),
}
impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.f == other.f && self.g == other.g && self.cell == other.cell
    }
}
impl Eq for HeapItem {}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.g.total_cmp(&self.g))
            .then_with(|| other.cell.cmp(&self.cell))
    }
}

fn filter_emit(a: (f64, f64), start_a: (f64, f64), points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut seq = if start_a != a {
        let mut v = Vec::with_capacity(points.len() + 1);
        v.push(a);
        v.extend(points);
        v
    } else {
        points
    };
    if seq.is_empty() {
        return seq;
    }
    let mut filtered = Vec::with_capacity(seq.len());
    filtered.push(seq[0]);
    if seq.len() >= 2 {
        for &p in &seq[1..seq.len() - 1] {
            let prev = *filtered.last().unwrap();
            if ((p.0 - prev.0) as i64) != 0 || ((p.1 - prev.1) as i64) != 0 {
                filtered.push(p);
            }
        }
        let end_p = *seq.last().unwrap();
        let prev = *filtered.last().unwrap();
        if filtered.len() >= 2
            && ((end_p.0 - prev.0) as i64) == 0
            && ((end_p.1 - prev.1) as i64) == 0
        {
            *filtered.last_mut().unwrap() = end_p;
        } else {
            filtered.push(end_p);
        }
    }
    seq.clear();
    filtered
}

#[pyfunction]
pub fn _find_path_native(
    outer_pts: Vec<(f64, f64)>,
    block_pts: Vec<Vec<(f64, f64)>>,
    trapped_mask: Vec<bool>,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
) -> Vec<(f64, f64)> {
    if !ax.is_finite() || !ay.is_finite() || !bx.is_finite() || !by.is_finite() {
        return Vec::new();
    }
    let Some(outer) = Poly::from_pts(&outer_pts) else {
        return Vec::new();
    };
    let mut blocks = Vec::with_capacity(block_pts.len());
    let mut trapped = Vec::new();
    for (i, pts) in block_pts.into_iter().enumerate() {
        if let Some(poly) = Poly::from_pts(&pts) {
            if trapped_mask.get(i).copied().unwrap_or(false) {
                trapped.push(blocks.len());
            }
            blocks.push(poly);
        }
    }
    let a = (ax, ay);
    let mut b = (bx, by);
    let mut start_a = a;
    if !outer.contains(a.0, a.1) {
        let Some(exit) = escape_outside(a, &outer, &blocks) else {
            return Vec::new();
        };
        start_a = exit;
    } else if !trapped.is_empty() {
        let Some(exit) = escape_block(a, b, &outer, &blocks, &trapped) else {
            return Vec::new();
        };
        start_a = exit;
    }
    if !point_ok(b.0, b.1, &outer, &blocks) {
        match project_goal(start_a, b, &outer, &blocks) {
            Some(proj) => b = proj,
            None => {
                return if start_a != a {
                    vec![a, start_a]
                } else {
                    Vec::new()
                };
            }
        }
    }
    if segment_clear(start_a.0, start_a.1, b.0, b.1, &outer, &blocks, &[]) {
        return filter_emit(a, start_a, vec![start_a, b]);
    }
    let step = 4.0f64;
    let gx = ((b.0 - start_a.0) / step).round() as i32;
    let gy = ((b.1 - start_a.1) / step).round() as i32;
    const MOVES: [(i32, i32, f64); 8] = [
        (1, 0, 1.0),
        (-1, 0, 1.0),
        (0, 1, 2.0),
        (0, -1, 2.0),
        (1, 1, 1.4),
        (-1, 1, 1.4),
        (1, -1, 1.4),
        (-1, -1, 1.4),
    ];
    let start = (0i32, 0i32);
    let mut g_cost: HashMap<(i32, i32), f64> = HashMap::new();
    let mut prev: HashMap<(i32, i32), Option<(i32, i32)>> = HashMap::new();
    let mut pts: HashMap<(i32, i32), (f64, f64)> = HashMap::new();
    let mut closed: HashSet<(i32, i32)> = HashSet::new();
    let mut open_heap: BinaryHeap<HeapItem> = BinaryHeap::new();
    g_cost.insert(start, 0.0);
    prev.insert(start, None);
    pts.insert(start, start_a);
    open_heap.push(HeapItem {
        f: gx.abs().max(gy.abs()) as f64,
        g: 0.0,
        cell: start,
    });
    while let Some(item) = open_heap.pop() {
        if prev.len() > 65536 {
            break;
        }
        let cell = item.cell;
        if !closed.insert(cell) {
            continue;
        }
        let cp = pts[&cell];
        let (cx, cy) = cell;
        if (cx - gx).abs() <= 1
            && (cy - gy).abs() <= 1
            && segment_clear(cp.0, cp.1, b.0, b.1, &outer, &blocks, &[])
        {
            let mut chain = Vec::new();
            let mut cur = Some(cell);
            while let Some(c) = cur {
                chain.push(pts[&c]);
                cur = prev[&c];
            }
            chain.reverse();
            if *chain.last().unwrap() != b {
                chain.push(b);
            }
            return filter_emit(a, start_a, straighten(chain, &outer, &blocks));
        }
        for (dx, dy, cost) in MOVES {
            let nxt = (cx + dx, cy + dy);
            if closed.contains(&nxt) {
                continue;
            }
            let ng = item.g + cost;
            if g_cost.get(&nxt).is_some_and(|&old| ng >= old) {
                continue;
            }
            let np = match pts.get(&nxt) {
                Some(&p) => p,
                None => {
                    let p = (
                        start_a.0 + nxt.0 as f64 * step,
                        start_a.1 + nxt.1 as f64 * step,
                    );
                    if !point_ok(p.0, p.1, &outer, &blocks) {
                        continue;
                    }
                    pts.insert(nxt, p);
                    p
                }
            };
            if !segment_clear(cp.0, cp.1, np.0, np.1, &outer, &blocks, &[]) {
                continue;
            }
            g_cost.insert(nxt, ng);
            prev.insert(nxt, Some(cell));
            let h = (nxt.0 - gx).abs().max((nxt.1 - gy).abs()) as f64;
            open_heap.push(HeapItem {
                f: ng + h,
                g: ng,
                cell: nxt,
            });
        }
    }
    let corner = corner_route(start_a, b, &outer, &blocks);
    if !corner.is_empty() {
        filter_emit(a, start_a, corner)
    } else if start_a != a {
        vec![a, start_a]
    } else {
        Vec::new()
    }
}
