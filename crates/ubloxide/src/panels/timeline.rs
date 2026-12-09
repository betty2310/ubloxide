//! The replay controls below the panels of a file tab. Owner: the replay
//! slice.
//!
//! Stub: play, pause, speed, and back to the start, with a progress bar. The
//! slice adds the seek by pointer, the event markers, and the sync of
//! several files.

use gnss_link::{Command, ReplayCommand};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;

const SPEEDS: [f64; 3] = [1.0, 10.0, 100.0];

pub struct Timeline {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl Timeline {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }

    fn send(&self, command: ReplayCommand, cx: &App) {
        self.receiver.read(cx).send(Command::Replay(command));
    }
}

/// The part of the progress bar to fill, from 0 to 1. Both arguments are
/// seconds since the start of the file.
fn progress(position: f64, length: f64) -> f32 {
    if length <= 0.0 {
        return 0.0;
    }
    let laps = position / length;
    // A looping replay goes past the end of the file and starts the bar
    // again. The end itself is a full bar, not the start of a loop.
    if laps > 1.0 {
        laps.fract() as f32
    } else {
        laps as f32
    }
}

impl Render for Timeline {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(replay) = self.receiver.read(cx).link().replay else {
            return div();
        };
        let theme = cx.theme();
        let (border, track, done) = (theme.border, theme.muted, theme.primary);
        let length = replay.end.seconds_since(replay.start);
        let position = replay.position.seconds_since(replay.start);
        let fraction = progress(position, length);

        let play_pause = if replay.playing {
            Button::new("pause")
                .small()
                .label("Pause")
                .on_click(cx.listener(|this, _, _, cx| this.send(ReplayCommand::Pause, cx)))
        } else {
            Button::new("play")
                .small()
                .primary()
                .label("Play")
                .on_click(cx.listener(|this, _, _, cx| this.send(ReplayCommand::Play, cx)))
        };
        let to_start = Button::new("to-start").small().label("To start").on_click(
            cx.listener(move |this, _, _, cx| this.send(ReplayCommand::Seek(replay.start), cx)),
        );
        let speeds = SPEEDS.into_iter().enumerate().map(|(ix, speed)| {
            let button = Button::new(("speed", ix))
                .small()
                .label(format!("{speed}×"));
            let button = if replay.speed == speed {
                button.primary()
            } else {
                button.ghost()
            };
            button.on_click(
                cx.listener(move |this, _, _, cx| this.send(ReplayCommand::Speed(speed), cx)),
            )
        });

        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(border)
            .text_sm()
            .child(play_pause)
            .child(to_start)
            .children(speeds)
            .child(
                div()
                    .flex_1()
                    .h(px(6.))
                    .bg(track)
                    .child(div().h_full().w(relative(fraction)).bg(done)),
            )
            .child(format!("{position:.0} s of {length:.0} s"))
    }
}

#[cfg(test)]
mod tests {
    use super::progress;

    #[test]
    fn the_bar_is_full_at_the_end_of_the_file_and_starts_again_in_a_loop() {
        assert_eq!(progress(0.0, 345.0), 0.0);
        assert_eq!(progress(86.25, 345.0), 0.25);
        assert_eq!(progress(345.0, 345.0), 1.0);
        assert_eq!(progress(431.25, 345.0), 0.25);
        assert_eq!(progress(0.0, 0.0), 0.0);
    }
}
