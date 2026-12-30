//! Shapes written the way SVG writes them: `M3 5h4a2 2 0 0 1 2 2Z`. Knows M, L, H, V, C, A and Z, large and small.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(f32, f32),
    Line(f32, f32),
    Curve([f32; 6]),
    Close,
}

struct Scan<'a>(&'a [u8]);
impl Scan<'_> {
    fn skip(&mut self) {
        while self.0.first().is_some_and(|b| b.is_ascii_whitespace() || *b == b',') {
            self.0 = &self.0[1..];
        }
    }
    fn letter(&mut self) -> Option<u8> {
        self.skip();
        let b = *self.0.first().filter(|b| b.is_ascii_alphabetic())?;
        self.0 = &self.0[1..];
        Some(b)
    }
    /// `None` when something else than a number comes.
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let (mut n, mut dot) = (0, false);
        while let Some(b) = self.0.get(n) {
            match b {
                b'-' if n == 0 => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            n += 1;
        }
        let v = std::str::from_utf8(&self.0[..n]).ok()?.parse().ok()?;
        self.0 = &self.0[n..];
        Some(v)
    }
}

/// `None` if it is not written well.
pub fn parse(d: &str) -> Option<Vec<Step>> {
    let mut s = Scan(d.as_bytes());
    let mut out = vec![];
    let ((mut x, mut y), mut start, mut c) = ((0.0, 0.0), (0.0, 0.0), 0u8);
    loop {
        s.skip();
        if s.0.is_empty() {
            break;
        }
        match s.letter() {
            Some(l) => c = l,
            // More numbers after a move are lines.
            None if c == b'M' => c = b'L',
            None if c == b'm' => c = b'l',
            None if c == 0 || c.eq_ignore_ascii_case(&b'z') => return None,
            None => {}
        }
        let (ox, oy) = if c.is_ascii_lowercase() { (x, y) } else { (0.0, 0.0) };
        match c.to_ascii_uppercase() {
            b'M' => {
                (x, y) = (ox + s.number()?, oy + s.number()?);
                start = (x, y);
                out.push(Step::Move(x, y));
            }
            b'L' => {
                (x, y) = (ox + s.number()?, oy + s.number()?);
                out.push(Step::Line(x, y));
            }
            b'H' => {
                x = ox + s.number()?;
                out.push(Step::Line(x, y));
            }
            b'V' => {
                y = oy + s.number()?;
                out.push(Step::Line(x, y));
            }
            b'C' => {
                let mut v = [0.0; 6];
                for (i, v) in v.iter_mut().enumerate() {
                    *v = s.number()? + if i % 2 == 0 { ox } else { oy };
                }
                (x, y) = (v[4], v[5]);
                out.push(Step::Curve(v));
            }
            b'A' => {
                let (rx, ry, turn) = (s.number()?, s.number()?, s.number()?);
                let (large, sweep) = (s.number()? != 0.0, s.number()? != 0.0);
                let to = (ox + s.number()?, oy + s.number()?);
                if turn != 0.0 {
                    return None;
                }
                arc(&mut out, (x, y), (rx, ry), large, sweep, to);
                (x, y) = to;
            }
            b'Z' => {
                (x, y) = start;
                out.push(Step::Close);
            }
            _ => return None,
        }
    }
    matches!(out.first(), Some(Step::Move(..))).then_some(out)
}
/// A piece of an ellipse as curves of at most a quarter each.
fn arc(out: &mut Vec<Step>, from: (f32, f32), (rx, ry): (f32, f32), large: bool, sweep: bool, to: (f32, f32)) {
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-4 || ry < 1e-4 || dx.hypot(dy) < 1e-5 {
        return out.push(Step::Line(to.0, to.1));
    }
    // Too small to reach: as large as it has to be.
    let far = (dx / rx).hypot(dy / ry);
    if far > 1.0 {
        (rx, ry) = (rx * far, ry * far);
    }
    // On a circle of radius one, from here on.
    let (ux, uy) = (dx / rx, dy / ry);
    let d = ux * ux + uy * uy;
    let k = ((1.0 - d).max(0.0) / d).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (k * uy, -k * ux);
    let a = (uy - cy).atan2(ux - cx);
    let mut turn = (-uy - cy).atan2(-ux - cx) - a;
    let tau = std::f32::consts::TAU;
    if sweep && turn < 0.0 {
        turn += tau;
    } else if !sweep && turn > 0.0 {
        turn -= tau;
    }
    let mid = ((from.0 + to.0) / 2.0 + cx * rx, (from.1 + to.1) / 2.0 + cy * ry);
    let n = (turn.abs() / (tau / 4.0) - 1e-3).ceil().max(1.0);
    let part = turn / n;
    let h = 4.0 / 3.0 * (part / 4.0).tan();
    for i in 0..n as usize {
        let ((s0, c0), (s1, c1)) = ((a + part * i as f32).sin_cos(), (a + part * (i + 1) as f32).sin_cos());
        let p = |x: f32, y: f32| (mid.0 + x * rx, mid.1 + y * ry);
        let (p1, p2) = (p(c0 - h * s0, s0 + h * c0), p(c1 + h * s1, s1 - h * c1));
        let end = if i + 1 == n as usize { to } else { p(c1, s1) };
        out.push(Step::Curve([p1.0, p1.1, p2.0, p2.1, end.0, end.1]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_should_and_nothing_else() {
        use Step::*;
        assert_eq!(parse("M1 2h3v-1.5.5l-1-1z").unwrap(), [Move(1.0, 2.0), Line(4.0, 2.0), Line(4.0, 0.5), Line(4.0, 1.0), Line(3.0, 0.0), Close]);
        assert_eq!(parse("M1,2 3,4").unwrap(), [Move(1.0, 2.0), Line(3.0, 4.0)]);
        for bad in ["", "3 4", "L1 2", "M1", "M1 2q1 1 1 1", "M1 2Z3", "M1 2C1 2 3", "M1 2A1 1 30 0 1 3 3"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
    #[test]
    fn arcs_stay_on_their_circle() {
        for (large, sweep) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let v = parse(&format!("M10 0A10 10 0 {large} {sweep} 0 10")).unwrap();
            // The middle is where both ends are ten away.
            let mid = if large == sweep { (10.0f32, 10.0f32) } else { (0.0, 0.0) };
            assert_eq!(v.len() - 1, if large == 1 { 3 } else { 1 }, "{v:?}");
            for s in &v[1..] {
                let Step::Curve(c) = s else { panic!("{s:?}") };
                assert!(((c[4] - mid.0).hypot(c[5] - mid.1) - 10.0).abs() < 1e-3, "{large} {sweep} {v:?}");
            }
        }
        // Two halves make a whole.
        let v = parse("M2 5a3 3 0 1 0 6 0a3 3 0 1 0-6 0Z").unwrap();
        assert!(matches!(v[v.len() - 2], Step::Curve(c) if (c[4] - 2.0).abs() < 1e-4 && (c[5] - 5.0).abs() < 1e-4));
    }
}
