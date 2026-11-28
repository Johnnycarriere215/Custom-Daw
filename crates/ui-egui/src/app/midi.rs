//! MIDI input devices: opening them, following hotplug, and turning what is played during a
//! record pass into MIDI clips.

use super::{Range, Samples, SoundApp, json};
use soundcraft_engine::io::{MidiPass, MidiTakeEvent};
use soundcraft_playback::midi::MidiInputs;

impl SoundApp {
    /// Whether a MIDI input port is open.
    pub(crate) fn midi_connected(&self) -> bool {
        self.midi_inputs.as_ref().is_some_and(|m| m.feed().connected() > 0)
    }

    /// Hand the MIDI inputs to a (new) audio engine.
    pub(crate) fn attach_midi(&self, player: &soundcraft_playback::Player) {
        if let Some(m) = &self.midi_inputs {
            // A pass the old engine never confirmed is not this one's to answer: it starts idle.
            m.feed().forgive_passes();
            player.set_midi(std::sync::Arc::clone(m.feed()));
        }
    }

    /// Whether the audio engine still owes the confirmation of an earlier record pass
    /// ([`Self::await_midi_capture`] gave up on it): a pass that records MIDI waits for it
    /// (`MidiFeed::pass_owed` says why).
    pub(crate) fn midi_pass_pending(&self) -> bool {
        self.midi_inputs.as_ref().is_some_and(|m| m.feed().pass_owed())
    }

    /// A record pass starts: whatever was played before is not part of it.
    pub(crate) fn begin_midi_take(&mut self) {
        if let Some(m) = &self.midi_inputs {
            m.feed().take_recorded(&mut self.midi_take);
            m.feed().take_recorded_lost();
        }
        self.midi_take.clear();
        self.midi_take_lost = 0;
        self.midi_take_inputs = soundcraft_engine::io::midi_record_inputs(&self.engine);
        // From here on what is played belongs to the pass (punching in while playing: also what
        // the audio engine takes in before it hears of the pass).
        if let Some(m) = &self.midi_inputs {
            m.feed().begin_pass();
        }
    }

    /// A record pass is about to be stopped: its number on the MIDI feed, when there is MIDI to
    /// wait for. The audio engine is told to stop recording with it
    /// (`Player::end_recording`) and answers for that pass alone ([`Self::await_midi_capture`]).
    ///
    /// That is decided by what the pass set out to record, not by the devices connected now: a
    /// pass whose last device was unplugged before Stop still has its notes on the way to the
    /// take, and the engine still has to say it is done with it before another pass starts.
    pub(crate) fn end_midi_pass(&self) -> Option<u64> {
        let feed = self.midi_inputs.as_ref()?.feed();
        midi_pass_waits(self.player.is_some(), self.midi_take_inputs.len()).then(|| feed.end_pass())
    }

    /// After the audio engine was told to stop recording: wait until it has written down the MIDI
    /// played up to the stop of `pass`, so that a note pressed just before Stop is in the clip.
    /// That takes one audio callback (milliseconds). An audio device that has stopped calling
    /// back never answers; the wait gives up after a tenth of a second and the take is built
    /// from what is there. False when it gave up: the take may lack its last notes. The answer
    /// to an earlier pass that comes in late does not count for this one.
    pub(crate) fn await_midi_capture(&self, pass: Option<u64>) -> bool {
        let (Some(pass), Some(m)) = (pass, &self.midi_inputs) else { return true };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let start = std::time::Instant::now();
            while !m.feed().captured(pass) && start.elapsed() < std::time::Duration::from_millis(100) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            m.feed().captured(pass)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (pass, m);
            true
        }
    }

    /// Where the audio engine's playhead stood when it confirmed the end of `pass`
    /// ([`Self::await_midi_capture`]): the stop position that goes with the take it wrote.
    /// `None` when it did not confirm, or there was no MIDI to wait for.
    pub(crate) fn midi_pass_stopped_at(&self, pass: Option<u64>) -> Option<Samples> {
        self.midi_inputs.as_ref()?.feed().stopped_at(pass?)
    }

    /// Turn the MIDI played during the pass into clips on the MIDI and instrument tracks that
    /// were record-enabled when it started, and on those only: the same tracks the end of the
    /// pass waited for ([`Self::end_midi_pass`]). `with_audio`: audio takes of this pass already
    /// made its undo step. `confirmed`: the audio engine said it had written down everything
    /// played up to the stop ([`Self::await_midi_capture`]). `pass`: whether it was a loop pass,
    /// and where that stopped inside the loop; keys still down end there. Returns how many
    /// clips, how many of them went on a playlist of their own to keep an earlier take, and what to
    /// tell the user when the take is not complete.
    pub(crate) fn finish_midi_take(&mut self, range: Range, with_audio: bool, confirmed: bool, pass: MidiPass) -> (usize, usize, Option<String>) {
        let Some(m) = &self.midi_inputs else { return (0, 0, None) };
        let feed = m.feed();
        feed.take_recorded(&mut self.midi_take);
        // Events the audio thread could not hand over (this thread fell behind).
        let uncollected = self.midi_take_lost.saturating_add(u64::from(feed.take_recorded_lost()));
        self.midi_take_lost = 0;
        let events: Vec<MidiTakeEvent> = self
            .midi_take
            .drain(..)
            .map(|e| MidiTakeEvent {
                at: e.at,
                device: e.port,
                status: if e.is_lost() {
                    MidiTakeEvent::LOST
                } else if e.is_wrap() {
                    MidiTakeEvent::WRAP
                } else {
                    e.status
                },
                data1: e.data1,
                data2: e.data2,
            })
            .collect();
        let devices: Vec<String> = (0..soundcraft_mix::MAX_MIDI_PORTS)
            .map(|i| u8::try_from(i).ok().and_then(|i| feed.ports().name(i)).unwrap_or_default().to_string())
            .collect();
        let pass = pass_with_known_stop(pass, uncollected);
        let inputs = std::mem::take(&mut self.midi_take_inputs);
        let take = soundcraft_engine::io::add_midi_recording_from(&mut self.engine, range, pass, &events, &devices, &inputs, with_audio);
        (take.clips.len(), take.playlists, midi_take_problem(take.gaps, uncollected, confirmed))
    }

    /// Open the MIDI inputs once, hand them to the audio engine, and keep following devices that
    /// are plugged in or removed. Collects what is played while recording.
    pub(crate) fn service_midi(&mut self, now: f64) {
        let Some(p) = &self.player else { return };
        match &mut self.midi_inputs {
            None => {
                let m = MidiInputs::open(self.ui.midi_inputs_off.clone());
                p.set_midi(std::sync::Arc::clone(m.feed()));
                self.midi_inputs = Some(m);
                self.midi_scan_at = now;
            }
            Some(m) => {
                if (now - self.midi_scan_at).abs() >= 2.0 {
                    self.midi_scan_at = now;
                    m.rescan();
                }
                if self.engine.transport.recording {
                    m.feed().take_recorded(&mut self.midi_take);
                    self.midi_take_lost = self.midi_take_lost.saturating_add(u64::from(m.feed().take_recorded_lost()));
                    // A take longer than the engine keeps: say so instead of growing without end.
                    let most = soundcraft_engine::io::MAX_MIDI_TAKE_EVENTS;
                    if self.midi_take.len() > most {
                        self.midi_take_lost = self.midi_take_lost.saturating_add((self.midi_take.len() - most) as u64);
                        self.midi_take.truncate(most);
                    }
                }
            }
        }
    }

    /// Use or ignore a MIDI input port. Remembered in the UI prefs.
    pub fn set_midi_input_enabled(&mut self, name: &str, on: bool) {
        if let Some(m) = &mut self.midi_inputs {
            m.set_enabled(name, on);
            self.ui.midi_inputs_off = m.disabled().to_vec();
        }
        // The session's own record of the devices in use follows the switch.
        let _ = self.run("setup.midi_input_devices", json!({ if on { "enable" } else { "disable" }: [name] }));
    }

    /// Point the MIDI keyboard at what is selected. Every selected MIDI or instrument track is
    /// input-monitored, so clicking a track or a clip on it makes its instrument the one the keys
    /// play; the tracks selected before stop being monitored again, so one track is heard at a
    /// time unless several are selected, which layers them. A track that has never had a MIDI
    /// device bound gets the first connected one, so a new track is never silent for want of a
    /// device.
    ///
    /// Only monitoring this app switched on is switched off again, so a track the player armed by
    /// hand keeps its input monitor when the selection moves on.
    pub(crate) fn follow_midi_selection(&mut self) {
        let want: Vec<soundcraft_model::TrackId> = {
            let s = self.engine.session();
            let mut ids: Vec<soundcraft_model::TrackId> =
                s.edit.selected_tracks.iter().copied().filter(|id| s.track(*id).is_some_and(|t| t.kind.is_midi() && !t.inactive)).collect();
            ids.sort_unstable_by_key(|id| id.0);
            ids.dedup();
            ids
        };
        let released: Vec<u64> = self.midi_monitored.iter().filter(|id| !want.contains(id)).map(|id| id.0).collect();
        if !released.is_empty() {
            let _ = self.engine.execute("mix.input_monitor", &json!({"tracks": released, "value": false}));
            self.midi_monitored.retain(|id| want.contains(id));
        }
        let first = self.midi_inputs.as_ref().and_then(|m| m.ports().iter().find(|p| p.enabled && p.open).map(|p| p.name.clone()));
        for id in &want {
            let unbound = self.engine.session().track(*id).is_some_and(|t| t.mixer.input == soundcraft_model::Route::None);
            if unbound && let Some(device) = &first {
                let input = soundcraft_model::MidiInput { device: Some(device.as_str()), channel: None }.route();
                let _ = self.engine.execute("track.input", &json!({"tracks": [id.0], "input": input}));
            }
            let monitored = self.engine.session().track(*id).is_some_and(|t| t.mixer.input_monitor);
            if !monitored {
                let _ = self.engine.execute("mix.input_monitor", &json!({"tracks": [id.0], "value": true}));
                if !self.midi_monitored.contains(id) {
                    self.midi_monitored.push(*id);
                }
            }
        }
    }

    /// Select clips, and point the MIDI keyboard at the tracks they are on, exactly as clicking a
    /// track header does: a clip click is the other way to choose what the keys play.
    pub(crate) fn select_clips(&mut self, clips: Vec<u64>) {
        if self.run("edit.select", json!({"clips": clips})).is_ok() {
            self.follow_midi_selection();
        }
    }

    /// Open the MIDI Editor on `track`, or its Drum Editor when the track plays a kit. The track
    /// and the clip under the insertion point (else its first clip) are selected first, so the
    /// editor opens on that track's notes rather than on whatever was selected before.
    pub(crate) fn open_note_editor(&mut self, track: soundcraft_model::TrackId) {
        let Some(t) = self.engine.session().track(track) else { return };
        if !t.kind.is_midi() {
            return;
        }
        let at = self.engine.session().edit.selection.start;
        let clip = t.clips().iter().find(|c| c.range().contains(at)).or_else(|| t.clips().first()).map(|c| c.id.0);
        let mut select = json!({"tracks": [track.0]});
        if let Some(clip) = clip {
            select["clips"] = json!([clip]);
        }
        if self.run("edit.select", select).is_ok() {
            self.follow_midi_selection();
        }
        let _ = self.run("window.midi_editor", json!({"value": true}));
    }
}

/// Whether the end of a record pass waits for the audio engine's answer: there is an engine
/// (without one nothing takes MIDI in), and `tracks` MIDI or instrument tracks were
/// record-enabled when the pass started. How many devices are connected at Stop does not count.
fn midi_pass_waits(engine: bool, tracks: usize) -> bool {
    engine && tracks > 0
}

/// `pass` without the stop position of a loop pass when `uncollected` recorded entries never
/// reached the take. One of them may be the mark of the loop going round: the stop position
/// would then be read in the wrong round, and a key held to the stop would end early. Without
/// it the keys still down are held to the end of the loop.
fn pass_with_known_stop(pass: MidiPass, uncollected: u64) -> MidiPass {
    match pass {
        MidiPass::Loop { marked, .. } if uncollected > 0 => MidiPass::Loop { stopped: None, marked },
        pass => pass,
    }
}

/// Where the MIDI of a record pass goes and how the pass ran over that range. `looped` is the
/// loop the pass recorded over: the loop of loop recording, or the loop that was playing when
/// recording was punched in (the playhead goes on round it, so the take is a loop take though
/// the audio is laid out in a line). `stopped` is where the audio engine said a loop pass
/// stopped. Otherwise the pass ran in a line, over the punch range or from where it started to
/// where it stopped.
pub(crate) fn midi_take_span(
    looped: Option<Range>,
    punch: Option<Range>,
    started: Samples,
    stopped_at: Samples,
    stopped: Option<Samples>,
) -> (Range, MidiPass) {
    match looped {
        Some(l) => (l, MidiPass::Loop { stopped, marked: true }),
        None => (punch.unwrap_or(Range::new(started, stopped_at)), MidiPass::Linear),
    }
}

/// Where a record pass that plays on in a line stopped, from the audio engine's position
/// (`None`: no engine) and the UI's copy of it, which is a frame behind: the later of the two.
/// (A loop pass gets its stop position from the audio engine's confirmation instead:
/// `SoundApp::midi_pass_stopped_at`.)
pub(crate) fn pass_stop(engine: Option<Samples>, ui: Samples) -> Samples {
    engine.map_or(ui, |at| at.max(ui))
}

/// What to tell the user about a MIDI take that is not complete: input was dropped at `gaps`
/// places, `uncollected` recorded events never reached this thread, or the audio engine did not
/// confirm the end of the pass (`confirmed` false). `None` for a complete take.
fn midi_take_problem(gaps: usize, uncollected: u64, confirmed: bool) -> Option<String> {
    let mut problems = Vec::new();
    if gaps > 0 || uncollected > 0 {
        log::warn!("MIDI recording: input was dropped at {gaps} place(s); {uncollected} recorded event(s) were not collected");
        problems.push(crate::localization::text("MIDI input was dropped during the take: it is incomplete, and notes held at that point end there"));
    }
    if !confirmed {
        log::warn!("MIDI recording: the audio engine did not confirm the end of the pass; the last notes may be missing");
        problems.push(crate::localization::text(
            "The audio engine did not answer when the pass ended: the last MIDI notes played may be missing from the take",
        ));
    }
    (!problems.is_empty()).then(|| problems.join("; "))
}

#[cfg(test)]
mod tests {
    use super::{MidiPass, Range, midi_pass_waits, midi_take_problem, midi_take_span, pass_stop, pass_with_known_stop};

    /// Opening the editor from a track's menu selects the track and its clip and shows the pane,
    /// so it opens on that track rather than on whatever was picked before.
    #[test]
    fn opening_the_editor_from_a_track_selects_its_clip_and_shows_the_pane() {
        let mut app = crate::SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        app.run("track.new", serde_json::json!({"kind": "instrument", "name": "Keys"})).unwrap();
        app.run("track.new", serde_json::json!({"kind": "instrument", "name": "Pad"})).unwrap();
        let keys = app.engine.session().tracks[0].id;
        let clip = app.run("midi.new_clip", serde_json::json!({"track": keys.0, "start": 0, "end": 96_000})).unwrap()["clip"].as_u64().unwrap();
        // The other track is selected, as if the user had just clicked it.
        app.run("edit.select", serde_json::json!({"tracks": [app.engine.session().tracks[1].id.0]})).unwrap();

        app.ui.show_midi_editor = false;
        app.open_note_editor(keys);

        assert!(app.ui.show_midi_editor, "the MIDI editor is shown");
        let ed = &app.engine.session().edit;
        assert_eq!(ed.selected_tracks, vec![keys]);
        assert_eq!(ed.selected_clips, vec![soundcraft_model::ClipId(clip)], "the track's clip is the one edited");
        assert_eq!(crate::panels::midi_editor::target_clip(&app), Some(soundcraft_model::ClipId(clip)));
    }

    /// An audio track has no notes: its menu never opens the editor, and neither does this.
    #[test]
    fn opening_the_editor_from_a_track_ignores_a_track_without_notes() {
        let mut app = crate::SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        app.run("track.new", serde_json::json!({"kind": "audio"})).unwrap();
        let audio = app.engine.session().tracks[0].id;
        app.ui.show_midi_editor = false;
        app.open_note_editor(audio);
        assert!(!app.ui.show_midi_editor);
    }

    #[test]
    fn the_stop_of_a_loop_pass_is_not_used_when_entries_of_the_take_went_missing() {
        let pass = MidiPass::Loop { stopped: Some(24_000), marked: true };
        assert_eq!(pass_with_known_stop(pass, 0), pass, "a whole take keeps its stop");
        // One entry never arrived: it may be the mark of a round, so the round of the stop is
        // not known.
        assert_eq!(pass_with_known_stop(pass, 1), MidiPass::Loop { stopped: None, marked: true });
        assert_eq!(pass_with_known_stop(MidiPass::Linear, 3), MidiPass::Linear);
    }

    #[test]
    fn a_pass_punched_in_while_a_loop_plays_is_a_loop_take_over_that_loop() {
        // The loop 0..96 000 plays; Record at 72 000, Stop at 24 000 in the next round. In a
        // line from 72 000 to 24 000 nothing played would be inside the range.
        let l = Range::new(0, 96_000);
        assert_eq!(midi_take_span(Some(l), None, 72_000, 24_000, Some(24_000)), (l, MidiPass::Loop { stopped: Some(24_000), marked: true }));
        // The audio engine did not say where it stopped: still that loop.
        assert_eq!(midi_take_span(Some(l), None, 72_000, 24_000, None), (l, MidiPass::Loop { stopped: None, marked: true }));
        // No loop: the punch range, or from the start of the pass to its stop.
        let punch = Range::new(10, 20);
        assert_eq!(midi_take_span(None, Some(punch), 0, 50, None), (punch, MidiPass::Linear));
        assert_eq!(midi_take_span(None, None, 5, 50, Some(7)), (Range::new(5, 50), MidiPass::Linear));
    }

    #[test]
    fn a_pass_in_a_line_ends_at_the_later_of_the_engines_position_and_the_uis() {
        assert_eq!(pass_stop(Some(1_000), 95_000), 95_000);
        assert_eq!(pass_stop(Some(96_000), 95_000), 96_000);
        assert_eq!(pass_stop(None, 7), 7, "without an engine the UI's is all there is");
    }

    #[test]
    fn a_pass_waits_for_the_engine_whatever_is_connected_when_it_stops() {
        // The last device was unplugged before Stop: the pass still recorded MIDI tracks.
        assert!(midi_pass_waits(true, 1));
        assert!(!midi_pass_waits(true, 0), "no MIDI track was recorded");
        assert!(!midi_pass_waits(false, 2), "no engine takes MIDI in");
    }

    /// The selected MIDI and instrument tracks are the ones the keyboard plays: selecting one
    /// monitors it, selecting another moves that, selecting both layers them, and deselecting
    /// everything leaves neither switched on by the focus.
    #[test]
    fn the_selected_midi_tracks_are_the_ones_the_keyboard_plays() {
        use soundcraft_model::TrackId;
        let mut app = crate::SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        let id = |app: &crate::SoundApp, name: &str| app.engine.session().tracks.iter().find(|t| t.name == name).map(|t| t.id).unwrap();
        app.run("track.new", serde_json::json!({"kind": "instrument", "name": "Keys"})).unwrap();
        app.run("track.new", serde_json::json!({"kind": "instrument", "name": "Pad"})).unwrap();
        let (keys, pad) = (id(&app, "Keys"), id(&app, "Pad"));
        let monitored = |app: &crate::SoundApp, t: TrackId| app.engine.session().track(t).unwrap().mixer.input_monitor;

        app.follow_midi_selection();
        assert!(!monitored(&app, keys) && monitored(&app, pad), "the track just made sounds");

        app.engine.session_mut().edit.selected_tracks = vec![keys];
        app.follow_midi_selection();
        assert!(monitored(&app, keys) && !monitored(&app, pad), "the keyboard moved to the selected track");

        app.engine.session_mut().edit.selected_tracks = vec![keys, pad];
        app.follow_midi_selection();
        assert!(monitored(&app, keys) && monitored(&app, pad), "selecting both layers them");

        app.engine.session_mut().edit.selected_tracks.clear();
        app.follow_midi_selection();
        assert!(!monitored(&app, keys) && !monitored(&app, pad), "the focus does not leave monitors behind");
    }

    #[test]
    fn a_take_whose_end_was_not_confirmed_is_reported_as_incomplete() {
        assert_eq!(midi_take_problem(0, 0, true), None, "a complete take has nothing to report");
        // The audio engine never answered: no loss was counted, but the last notes may be missing.
        let unconfirmed = midi_take_problem(0, 0, false).unwrap();
        assert!(unconfirmed.contains("did not answer") && unconfirmed.contains("may be missing"), "{unconfirmed}");
        let dropped = midi_take_problem(1, 0, true).unwrap();
        assert!(dropped.contains("was dropped") && !dropped.contains("did not answer"), "{dropped}");
        assert!(midi_take_problem(0, 3, true).is_some());
        let both = midi_take_problem(2, 0, false).unwrap();
        assert!(both.contains("was dropped") && both.contains("did not answer"), "{both}");
    }
}
