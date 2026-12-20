//! Synthetic observations shared by the offline policy replays.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub delay: u8,
    pub stall: u8,
    pub skip: u8,
    gap_after: u8,
}

pub fn links() -> impl Iterator<Item = Link> {
    (0u8..=12).flat_map(|delay| {
        [
            (0, 0, 0),
            (7, 0, 0),
            (0, 3, 0),
            (5, 5, 0),
            (4, 2, delay.saturating_sub(1)),
            (3, 4, delay + 1),
        ]
        .map(move |(stall, skip, gap_after)| Link {
            delay,
            stall,
            skip,
            gap_after,
        })
    })
}

impl Link {
    pub fn arrival(self) -> u8 {
        self.delay + 1
    }

    pub fn poll_count(self, frame: u8) -> u8 {
        if frame == self.gap_after {
            1 + self.stall
        } else if frame > self.gap_after && frame <= self.gap_after + self.skip {
            0
        } else {
            1
        }
    }

    /// Distinct controller polls can observe the same pose. Only the fighter
    /// frame advances across the missing interval.
    pub fn polls(self) -> impl Iterator<Item = (i64, u8)> {
        (0..=self.arrival() + 8)
            .flat_map(move |frame| (0..self.poll_count(frame)).map(move |_| frame))
            .enumerate()
            .map(|(tick, frame)| (tick as i64, frame))
    }
}
