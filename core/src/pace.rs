//! How often to look. Every look wakes the processor, so there are only as many as somebody has something from.

/// From here on it is more than the chatter any computer has with the network.
pub const MOVES: f64 = 20.0 * 1024.0;

/// What there is to measure for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Need {
    /// There are no two readings yet, and a speed needs two.
    pub fresh: bool,
    /// Somebody has the details open.
    pub open: bool,
    /// The network speed is on the bar.
    pub net: bool,
    /// Bytes a second, in and out, at the last look.
    pub speed: f64,
    /// To save power.
    pub eco: bool,
    /// Nobody has touched the computer for some minutes.
    pub away: bool,
}
/// Milliseconds until the next measurement for the bar.
pub fn measure(n: Need) -> u64 {
    match n {
        _ if n.fresh => 250,
        _ if n.away => 10_000,
        _ if n.open => 1000,
        // A speed is only worth following while something moves.
        _ if n.net && n.speed >= MOVES => 1000 << n.eco as u32,
        _ => 3000 + 2000 * n.eco as u64,
    }
}
/// Whether a line through these values would look the same if it moved on by one.
pub fn flat(v: impl Iterator<Item = f32>) -> bool {
    let (low, high) = v.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    high - low < 0.04
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_only_hurries_for_somebody() {
        let still = Need { net: true, speed: 900.0, ..Default::default() };
        let busy = Need { speed: 5e6, ..still };
        assert_eq!([measure(still), measure(busy)], [3000, 1000]);
        assert_eq!([measure(Need { eco: true, ..still }), measure(Need { eco: true, ..busy })], [5000, 2000]);
        // Without the speed on the bar a download is no reason.
        assert_eq!(measure(Need { net: false, ..busy }), 3000);
        assert_eq!(measure(Need { away: true, ..busy }), 10_000);
        assert_eq!(measure(Need { open: true, ..still }), 1000);
        assert_eq!(measure(Need { fresh: true, away: true, ..still }), 250);
    }
    #[test]
    fn a_line_that_does_not_move() {
        assert!(flat([0.01, 0.02, 0.0, 0.03].into_iter()));
        assert!(!flat([0.01, 0.02, 0.4].into_iter()));
    }
}
