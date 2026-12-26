use std::time::Duration;

use plico_tree::prelude::*;

pub struct Motion;

impl Motion {
    pub fn roll(now: Duration, period: Duration, distance: f32, reduced: bool) -> LivePose {
        let mut x = Animated::new(0.);

        if !reduced {
            x.retarget(
                now,
                -f64::from(distance),
                period.mul_f64(0.98),
                Easing::Linear,
            );
        }

        LivePose {
            x,
            ..Default::default()
        }
    }

    pub fn control() -> Animation {
        Animation::tween(Duration::from_millis(180), Easing::EaseOut)
    }
}
