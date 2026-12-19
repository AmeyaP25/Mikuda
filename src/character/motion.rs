//! How Mikuda moves: bouncing, floating, swelling with the voice, and turning.
use super::{face::Mood, fun::Fun};

/// How the head moves: it bounces when the mood changes, floats and swells with
/// your voice. Also how big the whole character is while it first pops up.
pub fn motion(mood: Mood, millis: u64, since: u64, over: bool, voice: u8) -> (i16, i8, i16) {
    let time = millis as f32;
    // Shoots past, then settles.
    let spring = |t: f32| 1. + 2.7 * (t - 1.).powi(3) + 1.7 * (t - 1.).powi(2);
    let mut grow = if over { 30. } else { 0. };
    let mut appear = 0.;
    if millis < 450 {
        appear = -400. * (1. - spring(time / 450.));
    } else if since < 320 && mood != Mood::Idle {
        grow += 45. * (since as f32 / 320. * std::f32::consts::PI).sin();
    }
    if mood == Mood::Listening {
        grow += f32::from(voice) * 0.4 + 10. * (time / 210.).sin();
    }
    let bob = if mood == Mood::Stopped {
        0.
    } else {
        3. * (time / 750.).sin()
    };
    (
        grow.min(48.) as i16,
        bob.round() as i8,
        appear.min(48.) as i16,
    )
}

/// How a fun face moves at `millis`: the head's bob and sway in half points,
/// and where the floating notes or Z's are, in thousandths of their round.
pub fn fun_motion(fun: Fun, millis: u64) -> (i8, i8, u16) {
    let time = millis as f32;
    let round = |length: u64| (millis % length * 1000 / length) as u16;
    let beat = |length: f32| (time / length * std::f32::consts::PI).sin();
    let (bob, sway, round) = match fun {
        // A little dance: a nod on each beat of a song at 100 a minute, and
        // a slow swing.
        Fun::Music => (4. * beat(600.).abs(), 5. * beat(1200.), round(2400)),
        // Side to side, with a hop at each end.
        Fun::Dance => (-6. * beat(500.).abs(), 9. * beat(1000.), round(2000)),
        // Slow breathing.
        Fun::Sleepy => (2. * (time / 1500.).sin(), 0., round(3000)),
        // Little jumps of joy.
        Fun::Happy => (-4. * beat(350.).abs(), 0., 0),
        Fun::Cool => (3. * (time / 750.).sin(), 0., 0),
    };
    (bob.round() as i8, sway.round() as i8, round)
}

/// The cloud's angle in degrees, `elapsed` seconds on. It turns slowly while
/// there is work, and afterwards settles back by the shorter way.
pub fn turned(angle: f32, mood: Mood, elapsed: f32) -> f32 {
    if matches!(mood, Mood::Thinking | Mood::Working) {
        // Once round in twenty seconds.
        return (angle + 18. * elapsed) % 360.;
    }
    let left = if angle > 180. { angle - 360. } else { angle };
    let left = left * (-5. * elapsed).exp();
    if left.abs() < 0.3 {
        0.
    } else {
        left.rem_euclid(360.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloud_turns_while_working_and_then_settles() {
        let working = turned(0., Mood::Working, 0.1);
        assert!((working - 1.8).abs() < 0.001);
        for start in [40., 320.] {
            let mut angle = start;
            for _ in 0..60 {
                angle = turned(angle, Mood::Idle, 0.033);
            }
            assert_eq!(angle, 0., "{start}");
        }
    }
}
