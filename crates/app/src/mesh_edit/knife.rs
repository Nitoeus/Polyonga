use polyonga_core::geometry::CutPoint;

/// A cut that is being drawn.
#[derive(Default)]
pub struct Knife {
    pub points: Vec<CutPoint>,
    /// Number of points after each click, to take clicks back.
    clicks: Vec<usize>,
    /// Project revision that the points belong to.
    pub(super) revision: u64,
}

impl Knife {
    pub fn new(revision: u64) -> Self {
        Self { revision, ..Self::default() }
    }

    /// Adds what the line to a clicked place crosses, with that place at the end.
    pub fn add(&mut self, points: Vec<CutPoint>) {
        self.points.extend(points);
        self.clicks.push(self.points.len());
    }

    pub fn take_back(&mut self) {
        self.clicks.pop();
        self.points.truncate(self.clicks.last().copied().unwrap_or(0));
    }

    pub fn is_ready(&self) -> bool {
        self.points.len() > 1
    }
}
