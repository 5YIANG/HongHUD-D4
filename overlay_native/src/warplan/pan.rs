//! Register a translated controller tree from visible passive rims. The
//! randomized route on the left never enters the correspondence search.
use super::{Mouse, WarplanBranch};

impl Mouse<'_> {
    // Search in the same right-relative units as center() and rim_at().
    // Test opposite sides first to discard flat background early.
    fn anchors(&self, gain: i32) -> Vec<(i32, i32)> {
        let mut candidates = Vec::new();
        let rays = [
            (21, 0, 23, 0),
            (-21, 0, -23, 0),
            (0, 21, 0, 23),
            (0, -21, 0, -23),
            (15, 15, 16, 16),
            (-15, -15, -16, -16),
            (15, -15, 16, -16),
            (-15, 15, -16, 16),
            (19, 8, 21, 9),
            (-19, -8, -21, -9),
            (19, -8, 21, -9),
            (-19, 8, -21, 9),
            (8, 19, 9, 21),
            (-8, -19, -9, -21),
            (8, -19, 9, -21),
            (-8, 19, -9, 21),
        ];
        // Map each axis once per frame instead of dividing for every ray.
        let xs: [i32; 704] = std::array::from_fn(|i| self.pos(1340 + i as i32, 0).0);
        let ys: [i32; 680] = std::array::from_fn(|i| self.pos(0, 275 + i as i32).1);
        let light = |x: i32, y: i32| self.0.light(xs[(x - 1340) as usize], ys[(y - 275) as usize]);
        // Stagger adjacent lines so an odd-pixel pan cannot put the entire
        // regular grid of nodes between samples.
        for y in 300..927 {
            for x in (1365 + y % 3..2019).step_by(3) {
                let mut votes = 0;
                let mut strength = 0;
                for (i, (a, b, c, d)) in rays.iter().enumerate() {
                    let contrast = (light(x + c, y + d) - light(x + a, y + b)) * gain;
                    votes += i32::from(contrast >= 12);
                    strength += contrast.clamp(-35, 35);
                    if (i == 3 && votes < 2) || (i == 7 && votes < 4) {
                        break;
                    }
                }
                if votes >= 10 && strength >= 190 {
                    candidates.push((strength, x, y));
                }
            }
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        let mut centers = Vec::new();
        for (_, x, y) in candidates {
            if centers.iter().all(|&(u, v)| x.abs_diff(u) > 8 || y.abs_diff(v) > 8) {
                centers.push((x, y));
                if centers.len() == 64 {
                    break;
                }
            }
        }
        centers
    }

    pub(super) fn panned_nodes(&self, branch: &WarplanBranch) -> Option<Vec<(u32, i32, i32)>> {
        let gain = if self.dimmed() { 2 } else { 1 };
        let anchors = self.anchors(gain);
        let nodes: Vec<_> = branch
            .nodes
            .iter()
            .filter(|n| matches!(n.kind.as_str(), "passive" | "choice"))
            .filter_map(|n| Some((n, Self::center(n)?)))
            .collect();
        // Each observed disc votes once for each possible translation.
        // Group near-identical translations without quantizing across bin edges.
        let mut votes = Vec::new();
        for &(x, y) in &anchors {
            for &(node, (u, v)) in &nodes {
                if node.kind == "passive" {
                    votes.push((x - u, y - v));
                }
            }
        }
        votes.sort_unstable();
        let mut poses = Vec::new();
        let mut start = 0;
        for &(x, y) in &votes {
            while votes[start].0 < x - 4 {
                start += 1;
            }
            let mut count = 0;
            let mut sum = (0, 0);
            for &(u, v) in &votes[start..] {
                if u > x + 4 {
                    break;
                }
                if y.abs_diff(v) <= 4 {
                    count += 1;
                    sum.0 += u;
                    sum.1 += v;
                }
            }
            if count >= 4 {
                poses.push((
                    count,
                    (sum.0 as f32 / count as f32).round() as i32,
                    (sum.1 as f32 / count as f32).round() as i32,
                ));
            }
        }
        let (count, dx, dy) = *poses.iter().max()?;
        if poses
            .iter()
            .any(|&(n, x, y)| n >= count && (dx.abs_diff(x) > 6 || dy.abs_diff(y) > 6))
        {
            return None;
        }
        // A projection is never a mark. Recheck the complete rim at the
        // fitted position, including choices that did not vote for the pose.
        let mut hits = Vec::new();
        for (node, (x, y)) in nodes {
            let (x, y) = (x + dx, y + dy);
            if !(1365..=2018).contains(&x) || !(300..=926).contains(&y) {
                continue;
            }
            if let Some(rim) = self.rim_at(x, y, node.kind == "choice", 3, gain) {
                // Asymmetric lighting can pull the strongest edge to one
                // side. Limit its correction of the multi-node fit.
                let (x, y) = if node.kind == "choice" {
                    // Diamond tips are asymmetric when a choice is active.
                    self.pos(x, y)
                } else {
                    self.pos(rim.x.clamp(x - 1, x + 1), rim.y.clamp(y - 1, y + 1))
                };
                hits.push((node.id, x, y));
            }
        }
        (hits.len() >= 4).then_some(hits)
    }
}
