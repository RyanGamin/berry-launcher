//! Smooth native GPU animation primitives: damped springs & silk tab transitions.

pub const POINT_SCROLL_MULTIPLIER: f32 = 1.5;

/// Large wheel gestures use a smoothstep curve. Small trackpad deltas stay direct.
#[derive(Default)]
pub struct EasedScroll {
    pub offset: f32,
    start: f32,
    target: f32,
    elapsed: f32,
    duration: f32,
}

impl EasedScroll {
    pub fn snap(&mut self, offset: f32) {
        *self = Self {
            offset,
            start: offset,
            target: offset,
            ..Default::default()
        };
    }

    pub fn advance(&mut self, direct: f32, eased: f32, max: f32, dt: f32) -> bool {
        if direct != 0.0 {
            self.snap((self.offset + direct).clamp(0.0, max));
        }
        if eased != 0.0 {
            let target = (self.target + eased).clamp(0.0, max);
            if target != self.target {
                self.start = self.offset;
                self.target = target;
                self.elapsed = 0.0;
                self.duration = (0.105 + 0.00012 * (target - self.start).abs()).min(0.22);
            }
        }
        self.elapsed = (self.elapsed + dt.max(0.0)).min(self.duration);
        let t = if self.duration == 0.0 {
            1.0
        } else {
            self.elapsed / self.duration
        };
        self.offset = egui::lerp(self.start..=self.target, t * t * (3.0 - 2.0 * t)).clamp(0.0, max);
        t < 1.0
    }
}

/// Frame-rate-independent critically damped spring solver.
#[derive(Debug, Clone, Copy)]
pub struct Spring1D {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring1D {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    pub fn update(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        // Two sub-steps keep stability rock-solid even on 30-60Hz spikes.
        let step = dt * 0.5;
        for _ in 0..2 {
            let acc = (self.target - self.value) * self.stiffness - self.velocity * self.damping;
            self.velocity += acc * step;
            self.value += self.velocity * step;
        }
        let settled = (self.target - self.value).abs() < 0.0015 && self.velocity.abs() < 0.005;
        if settled {
            self.value = self.target;
            self.velocity = 0.0;
        }
        !settled
    }

    pub fn snap(&mut self, v: f32) {
        self.value = v;
        self.target = v;
        self.velocity = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spring2D {
    pub x: Spring1D,
    pub y: Spring1D,
}

impl Spring2D {
    pub fn new(x: f32, y: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            x: Spring1D::new(x, stiffness, damping),
            y: Spring1D::new(y, stiffness, damping),
        }
    }

    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.target = x;
        self.y.target = y;
    }

    pub fn update(&mut self, dt: f32) -> bool {
        let a = self.x.update(dt);
        let b = self.y.update(dt);
        a || b
    }

    pub fn array(&self) -> [f32; 2] {
        [self.x.value, self.y.value]
    }
}

/// A page's opacity and horizontal displacement in points.
#[derive(Clone, Copy)]
pub struct PagePose {
    pub alpha: f32,
    pub x: f32,
}

impl PagePose {
    const REST: Self = Self { alpha: 1.0, x: 0.0 };

    fn lerp(self, target: Self, t: f32) -> Self {
        Self {
            alpha: egui::lerp(self.alpha..=target.alpha, t),
            x: egui::lerp(self.x..=target.x, t),
        }
    }
}

/// Wall-clock crossfade with continuity when a tab switch is interrupted.
pub struct TabTransition<T: Copy + PartialEq> {
    current: T,
    previous: Option<T>,
    started: std::time::Instant,
    incoming_start: PagePose,
    outgoing_start: PagePose,
    outgoing_end: PagePose,
}

impl<T: Copy + PartialEq> TabTransition<T> {
    const DURATION: f32 = 0.30;

    pub fn new(initial: T) -> Self {
        Self {
            current: initial,
            previous: None,
            started: std::time::Instant::now(),
            incoming_start: PagePose::REST,
            outgoing_start: PagePose::REST,
            outgoing_end: PagePose::REST,
        }
    }

    pub fn switch_to(&mut self, next: T, direction: f32) {
        if self.current == next {
            return;
        }
        let now = std::time::Instant::now();
        let (outgoing, current_pose) = self.poses(now);
        self.incoming_start = outgoing
            .filter(|(page, _)| *page == next)
            .map(|(_, pose)| pose)
            .unwrap_or(PagePose {
                alpha: 0.0,
                x: direction * 26.0,
            });
        self.outgoing_start = current_pose;
        self.outgoing_end = PagePose {
            alpha: 0.0,
            x: -direction * 16.0,
        };
        self.started = now;
        self.previous = Some(self.current);
        self.current = next;
    }

    pub fn poses(&self, now: std::time::Instant) -> (Option<(T, PagePose)>, PagePose) {
        let Some(previous) = self.previous else {
            return (None, PagePose::REST);
        };
        let t = now.saturating_duration_since(self.started).as_secs_f32() / Self::DURATION;
        if t >= 1.0 {
            return (None, PagePose::REST);
        }
        let ease = t * t * (3.0 - 2.0 * t);
        (
            Some((previous, self.outgoing_start.lerp(self.outgoing_end, ease))),
            self.incoming_start.lerp(PagePose::REST, ease),
        )
    }
}
