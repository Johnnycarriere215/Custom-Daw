//! MIDI note editing (MIDI Editor, pencil on MIDI tracks).
use super::{CommandSpec, always, bad, clip_id, has_tracks, i64_or, range_param, tracks_required};

use crate::{Engine, Result, cmd};
use serde_json::{Value, json};
use soundcraft_midi::{CtrlEvent, CtrlKind, Note, Sequence, XorShift};
use soundcraft_model::{Clip, ClipContent, ClipId};
use soundcraft_time::TICKS_PER_QUARTER;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "midi.notes", "List MIDI Notes", [], None, "{clip}", always, notes),
        cmd!(
            "midi.new_clip",
            "New MIDI Clip",
            ["Clip"],
            None,
            "{track, start?, end?|length?} (default: the edit selection, or 1 bar)",
            has_tracks,
            new_clip
        ),
        cmd!("midi.note_add", "Add Note", [], None, "{clip, pitch, start_ticks, length_ticks?: 480, velocity?: 100, channel?: 0}", always, note_add),
        cmd!("midi.note_edit", "Edit Note", [], None, "{clip, index, pitch?, start_ticks?, length_ticks?, velocity?}", always, note_edit),
        cmd!("midi.note_delete", "Delete Notes", [], None, "{clip, indices: [n]}", always, note_delete),
        cmd!("midi.notes_move", "Move Notes", [], None, "{clip, indices: [n], ticks?: 0, semitones?: 0}", always, notes_move),
        cmd!(
            "midi.notes_stretch",
            "Stretch Notes",
            [],
            None,
            "{clip, indices: [n], ticks} — change the length of each note by `ticks` (shortest 1)",
            always,
            notes_stretch
        ),
        cmd!(query "midi.ctrls", "List MIDI Controllers", [], None, "{clip, cc?}", always, ctrls),
        cmd!("midi.cc_set", "Set Controller", [], None, "{clip, cc, tick, value, channel?: 0}", always, cc_set),
        cmd!("midi.cc_delete", "Delete Controller", [], None, "{clip, cc, tick, channel?: 0}", always, cc_delete),
        cmd!("midi.velocity_ramp", "Velocity Ramp", [], None, "{clip, indices?: [n], from?, to?}", always, velocity_ramp),
        cmd!("midi.humanize", "Humanize", [], None, "{clip, indices?: [n], timing?: 120, velocity?: 12, seed?}", always, humanize),
    ]
}

fn seq_mut<'a>(e: &'a mut Engine, id: ClipId, cmd: &str) -> Result<&'a mut Sequence> {
    match e.session_mut().find_clip_mut(id).map(|c| &mut c.content) {
        Some(ClipContent::Midi { sequence }) => Ok(sequence),
        Some(_) => Err(bad(cmd, "not a MIDI clip")),
        None => Err(bad(cmd, "no such clip")),
    }
}

fn notes(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.notes")?;
    match e.session().find_clip(id).map(|(_, c)| &c.content) {
        Some(ClipContent::Midi { sequence }) => Ok(json!({"notes": sequence.notes})),
        _ => Err(bad("midi.notes", "not a MIDI clip")),
    }
}

fn new_clip(e: &mut Engine, p: &Value) -> Result<Value> {
    let t = tracks_required(e, "midi.new_clip", p)?.first().copied().ok_or_else(|| bad("midi.new_clip", "no track"))?;
    if !e.session().track(t).is_some_and(|x| x.kind.is_midi()) {
        return Err(bad("midi.new_clip", "not a MIDI or instrument track"));
    }
    let mut r = range_param(e, "midi.new_clip", p)?;
    if r.is_empty() {
        let s = e.session();
        let bar = soundcraft_time::GridValue::Note { value: soundcraft_time::NoteValue::Bar, dotted: false, triplet: false };
        let start = bar.line_at_or_before(r.start, s.sample_rate, &s.tempo, s.frame_rate);
        r = soundcraft_time::Range::new(start, bar.next_line(start, s.sample_rate, &s.tempo, s.frame_rate));
    }
    let s = e.session_mut();
    let id = s.new_clip_id();
    let name = s.track(t).map(|x| x.name.clone()).unwrap_or_default();
    crate::edit::place_clip(s, t, Clip::midi(id, name, r.start, r.len(), Sequence::default()));
    Ok(json!({"clip": id, "start": r.start, "end": r.end}))
}

fn note_add(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.note_add")?;
    let n = Note {
        pitch: i64_or(p, "pitch", 60).clamp(0, 127) as u8,
        velocity: i64_or(p, "velocity", 100).clamp(1, 127) as u8,
        release_velocity: 64,
        channel: i64_or(p, "channel", 0).clamp(0, 15) as u8,
        start: i64_or(p, "start_ticks", 0).max(0),
        length: i64_or(p, "length_ticks", TICKS_PER_QUARTER / 2).max(1),
    };
    let seq = seq_mut(e, id, "midi.note_add")?;
    seq.notes.push(n);
    seq.sort();
    let index = seq.notes.iter().position(|x| *x == n).unwrap_or(0);
    Ok(json!({"index": index, "notes": seq.notes.len()}))
}

fn note_edit(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.note_edit")?;
    let idx = p.get("index").and_then(Value::as_u64).ok_or_else(|| bad("midi.note_edit", "`index` required"))? as usize;
    let seq = seq_mut(e, id, "midi.note_edit")?;
    let n = seq.notes.get_mut(idx).ok_or_else(|| bad("midi.note_edit", "index out of range"))?;
    if let Some(v) = p.get("pitch").and_then(Value::as_i64) {
        n.pitch = v.clamp(0, 127) as u8;
    }
    if let Some(v) = p.get("start_ticks").and_then(Value::as_i64) {
        n.start = v.max(0);
    }
    if let Some(v) = p.get("length_ticks").and_then(Value::as_i64) {
        n.length = v.max(1);
    }
    if let Some(v) = p.get("velocity").and_then(Value::as_i64) {
        n.velocity = v.clamp(1, 127) as u8;
    }
    let edited = *n;
    seq.sort();
    Ok(json!({"note": edited, "index": seq.notes.iter().position(|x| *x == edited)}))
}

fn notes_stretch(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.notes_stretch")?;
    let idx = indices(p);
    let dt = i64_or(p, "ticks", 0);
    let seq = seq_mut(e, id, "midi.notes_stretch")?;
    let mut changed = 0usize;
    for (i, n) in seq.notes.iter_mut().enumerate() {
        if idx.contains(&i) {
            let len = n.length.saturating_add(dt).max(1);
            if len != n.length {
                n.length = len;
                changed += 1;
            }
        }
    }
    Ok(json!({"changed": changed, "notes": seq.notes.len()}))
}

fn indices(p: &Value) -> Vec<usize> {
    p.get("indices").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect()).unwrap_or_default()
}

fn note_delete(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.note_delete")?;
    let idx = indices(p);
    let seq = seq_mut(e, id, "midi.note_delete")?;
    let before = seq.notes.len();
    let mut i = 0;
    seq.notes.retain(|_| {
        let keep = !idx.contains(&i);
        i += 1;
        keep
    });
    Ok(json!({"deleted": before - seq.notes.len()}))
}

fn notes_move(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.notes_move")?;
    let idx = indices(p);
    let dt = i64_or(p, "ticks", 0);
    let ds = i64_or(p, "semitones", 0);
    let seq = seq_mut(e, id, "midi.notes_move")?;
    // Clamp the shared delta so the earliest selected note stops at tick 0 and the selection keeps its spacing.
    let earliest = seq.notes.iter().enumerate().filter(|(i, _)| idx.contains(i)).map(|(_, n)| n.start).min();
    let dt = match earliest {
        Some(m) => dt.max(0i64.saturating_sub(m).min(0)),
        None => dt,
    };
    for (i, n) in seq.notes.iter_mut().enumerate() {
        if idx.contains(&i) {
            n.start = n.start.saturating_add(dt).max(0);
            n.pitch = i64::from(n.pitch).saturating_add(ds).clamp(0, 127) as u8;
        }
    }
    let moved: Vec<Note> = seq.notes.iter().enumerate().filter(|(i, _)| idx.contains(i)).map(|(_, n)| *n).collect();
    seq.sort();
    // Where the moved notes ended up after sorting, so the editor can keep them selected.
    let mut taken = vec![false; seq.notes.len()];
    let mut indices = Vec::with_capacity(moved.len());
    for m in &moved {
        if let Some(j) = seq.notes.iter().enumerate().position(|(j, n)| !taken[j] && n == m) {
            taken[j] = true;
            indices.push(j);
        }
    }
    indices.sort_unstable();
    Ok(json!({"moved": idx.len(), "indices": indices}))
}

/// The controller events of a clip, optionally only controller `cc`.
fn ctrls(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.ctrls")?;
    let only = p.get("cc").and_then(Value::as_u64).map(|cc| CtrlKind::Cc(cc.min(127) as u8));
    let seq = match e.session().find_clip(id).map(|(_, c)| &c.content) {
        Some(ClipContent::Midi { sequence }) => sequence,
        _ => return Err(bad("midi.ctrls", "not a MIDI clip")),
    };
    let events: Vec<&CtrlEvent> = seq.ctrls.iter().filter(|c| only.is_none_or(|k| c.kind == k)).collect();
    Ok(json!({"ctrls": events}))
}

/// Adds or replaces the controller value at `tick`, so drawing a lane holds one point per tick.
fn cc_set(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.cc_set")?;
    let cc = i64_or(p, "cc", 1).clamp(0, 127) as u8;
    let tick = i64_or(p, "tick", 0).max(0);
    let value = i64_or(p, "value", 0).clamp(0, 127) as i32;
    let channel = i64_or(p, "channel", 0).clamp(0, 15) as u8;
    let kind = CtrlKind::Cc(cc);
    let seq = seq_mut(e, id, "midi.cc_set")?;
    seq.ctrls.retain(|c| !(c.channel == channel && c.kind == kind && c.tick == tick));
    seq.ctrls.push(CtrlEvent { tick, channel, kind, value });
    seq.sort();
    Ok(json!({"events": seq.ctrls.iter().filter(|c| c.kind == kind && c.channel == channel).count()}))
}

fn cc_delete(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.cc_delete")?;
    let cc = i64_or(p, "cc", 1).clamp(0, 127) as u8;
    let tick = i64_or(p, "tick", 0);
    let channel = i64_or(p, "channel", 0).clamp(0, 15) as u8;
    let kind = CtrlKind::Cc(cc);
    let seq = seq_mut(e, id, "midi.cc_delete")?;
    let before = seq.ctrls.len();
    seq.ctrls.retain(|c| !(c.channel == channel && c.kind == kind && c.tick == tick));
    Ok(json!({"deleted": before - seq.ctrls.len()}))
}

/// The selected notes (all of them when `indices` is empty), in time order.
fn picked(seq: &Sequence, idx: &[usize]) -> Vec<usize> {
    let mut sel: Vec<usize> =
        if idx.is_empty() { (0..seq.notes.len()).collect() } else { idx.iter().copied().filter(|i| *i < seq.notes.len()).collect() };
    sel.sort_by_key(|i| (seq.notes[*i].start, seq.notes[*i].pitch));
    sel.dedup();
    sel
}

fn velocity_ramp(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.velocity_ramp")?;
    let idx = indices(p);
    let seq = seq_mut(e, id, "midi.velocity_ramp")?;
    let sel = picked(seq, &idx);
    let (Some(first), Some(last)) = (sel.first(), sel.last()) else {
        return Ok(json!({"notes": 0}));
    };
    if sel.len() < 2 {
        return Ok(json!({"notes": sel.len()}));
    }
    let from = p.get("from").and_then(Value::as_i64).unwrap_or(i64::from(seq.notes[*first].velocity)).clamp(1, 127) as u8;
    let to = p.get("to").and_then(Value::as_i64).unwrap_or(i64::from(seq.notes[*last].velocity)).clamp(1, 127) as u8;
    let mut slice: Vec<Note> = sel.iter().map(|i| seq.notes[*i]).collect();
    soundcraft_midi::ops::change_velocity(&mut slice, soundcraft_midi::ops::VelocityOp::Ramp { from, to });
    for (k, i) in sel.iter().enumerate() {
        seq.notes[*i].velocity = slice[k].velocity;
    }
    Ok(json!({"notes": sel.len(), "from": from, "to": to}))
}

/// Nudges the selected notes' timing and velocity by up to `timing` ticks and `velocity` steps,
/// using a seeded generator so a humanize can be repeated exactly.
fn humanize(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = clip_id(p, "midi.humanize")?;
    let idx = indices(p);
    let timing = i64_or(p, "timing", TICKS_PER_QUARTER / 8).clamp(0, TICKS_PER_QUARTER * 4);
    let amount = i64_or(p, "velocity", 12).clamp(0, 127);
    let seed = p.get("seed").and_then(Value::as_u64).unwrap_or(0x5EED_C0DE);
    let seq = seq_mut(e, id, "midi.humanize")?;
    let sel = picked(seq, &idx);
    let mut rng = XorShift::new(seed);
    for i in sel.iter() {
        let n = &mut seq.notes[*i];
        let dt = (rng.next_signed() * timing as f64).round() as i64;
        let dv = (rng.next_signed() * amount as f64).round() as i64;
        n.start = n.start.saturating_add(dt).max(0);
        n.velocity = (i64::from(n.velocity) + dv).clamp(1, 127) as u8;
    }
    seq.sort();
    Ok(json!({"notes": sel.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundcraft_model::{ChannelFormat, TrackKind};

    #[test]
    fn create_clip_add_edit_move_delete() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let r = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap();
        let clip = r["clip"].as_u64().unwrap();
        e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": 0})).unwrap();
        e.execute("midi.note_add", &json!({"clip": clip, "pitch": 64, "start_ticks": 480})).unwrap();
        e.execute("midi.note_edit", &json!({"clip": clip, "index": 0, "velocity": 30})).unwrap();
        e.execute("midi.notes_move", &json!({"clip": clip, "indices": [1], "semitones": 3})).unwrap();
        let n = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        assert_eq!(n["notes"][0]["velocity"], 30);
        assert_eq!(n["notes"][1]["pitch"], 67);
        e.execute("midi.note_delete", &json!({"clip": clip, "indices": [0]})).unwrap();
        assert_eq!(e.execute("midi.notes", &json!({"clip": clip})).unwrap()["notes"].as_array().map(Vec::len), Some(1));
        assert!(e.execute("midi.note_edit", &json!({"clip": clip, "index": 99})).is_err());
    }

    #[test]
    fn notes_move_left_past_zero_keeps_spacing() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let r = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap();
        let clip = r["clip"].as_u64().unwrap();
        for s in [100, 200, 300] {
            e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": s})).unwrap();
        }
        e.execute("midi.notes_move", &json!({"clip": clip, "indices": [0, 1], "ticks": -150})).unwrap();
        let n = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        let starts: Vec<i64> = n["notes"].as_array().unwrap().iter().map(|x| x["start"].as_i64().unwrap()).collect();
        assert_eq!(starts, [0, 100, 300]);
    }

    #[test]
    fn notes_move_without_left_overflow_does_not_shift_selection() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let clip = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap()["clip"].as_u64().unwrap();
        for s in [0, 100] {
            e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": s})).unwrap();
        }
        seq_mut(&mut e, ClipId(clip), "test").unwrap().notes[0].start = -50;
        e.execute("midi.notes_move", &json!({"clip": clip, "indices": [0, 1], "ticks": 0})).unwrap();
        let n = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        let starts: Vec<i64> = n["notes"].as_array().unwrap().iter().map(|x| x["start"].as_i64().unwrap()).collect();
        assert_eq!(starts, [0, 100]);
    }

    #[test]
    fn notes_move_huge_params_do_not_overflow() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let r = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap();
        let clip = r["clip"].as_u64().unwrap();
        e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": 480})).unwrap();
        e.execute("midi.notes_move", &json!({"clip": clip, "indices": [0], "ticks": i64::MAX})).unwrap();
        let n = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        assert_eq!(n["notes"][0]["start"], i64::MAX);
        e.execute("midi.notes_move", &json!({"clip": clip, "indices": [0], "semitones": i64::MAX})).unwrap();
        let n = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        assert_eq!(n["notes"][0]["pitch"], 127);
    }

    #[test]
    fn notes_move_reports_where_the_moved_notes_went() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let clip = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap()["clip"].as_u64().unwrap();
        for start in [0, 480, 960] {
            e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": start})).unwrap();
        }
        let r = e.execute("midi.notes_move", &json!({"clip": clip, "indices": [0], "ticks": 720})).unwrap();
        assert_eq!(r["indices"], json!([1]));
        let notes = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        assert_eq!(notes["notes"][1]["start"], 720);
    }

    #[test]
    fn stretching_notes_changes_only_the_selection_and_never_goes_below_one_tick() {
        let (mut e, clip) = clip_with_notes(&[0, 480], &[100, 100]);
        let lengths = |e: &mut Engine| -> Vec<i64> {
            e.execute("midi.notes", &json!({"clip": clip})).unwrap()["notes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n["length"].as_i64().unwrap())
                .collect()
        };
        let before = lengths(&mut e);
        e.execute("midi.notes_stretch", &json!({"clip": clip, "indices": [0], "ticks": 120})).unwrap();
        let after = lengths(&mut e);
        assert_eq!(after[0], before[0] + 120, "the selected note grew by the delta");
        assert_eq!(after[1], before[1], "the other note is untouched");
        e.execute("midi.notes_stretch", &json!({"clip": clip, "indices": [0], "ticks": -10_000})).unwrap();
        assert_eq!(lengths(&mut e)[0], 1, "a note never gets shorter than one tick");
    }

    #[test]
    fn rejects_audio_tracks() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Audio, ChannelFormat::Mono, None);
        assert!(e.execute("midi.new_clip", &json!({"track": t.0})).is_err());
    }

    fn clip_with_notes(starts: &[i64], velocities: &[i64]) -> (Engine, u64) {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let clip = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap()["clip"].as_u64().unwrap();
        for (start, velocity) in starts.iter().zip(velocities) {
            e.execute("midi.note_add", &json!({"clip": clip, "pitch": 60, "start_ticks": start, "velocity": velocity})).unwrap();
        }
        (e, clip)
    }

    fn velocities(e: &mut Engine, clip: u64) -> Vec<i64> {
        e.execute("midi.notes", &json!({"clip": clip})).unwrap()["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["velocity"].as_i64().unwrap())
            .collect()
    }

    #[test]
    fn controller_points_replace_by_tick_and_can_be_deleted() {
        let mut e = Engine::default();
        let t = e.session_mut().add_track(TrackKind::Instrument, ChannelFormat::Stereo, Some("Keys"));
        let clip = e.execute("midi.new_clip", &json!({"track": t.0})).unwrap()["clip"].as_u64().unwrap();
        e.execute("midi.cc_set", &json!({"clip": clip, "cc": 1, "tick": 480, "value": 64})).unwrap();
        e.execute("midi.cc_set", &json!({"clip": clip, "cc": 1, "tick": 0, "value": 10})).unwrap();
        let r = e.execute("midi.cc_set", &json!({"clip": clip, "cc": 1, "tick": 480, "value": 90})).unwrap();
        assert_eq!(r["events"], 2, "the same tick is replaced, not duplicated");
        let all = e.execute("midi.ctrls", &json!({"clip": clip, "cc": 1})).unwrap();
        let evs = all["ctrls"].as_array().unwrap();
        assert_eq!(evs.iter().map(|c| c["tick"].as_i64().unwrap()).collect::<Vec<_>>(), [0, 480], "events stay sorted by tick");
        assert_eq!(evs[1]["value"], 90);
        assert_eq!(e.execute("midi.cc_delete", &json!({"clip": clip, "cc": 1, "tick": 0})).unwrap()["deleted"], 1);
        assert_eq!(e.execute("midi.ctrls", &json!({"clip": clip, "cc": 1})).unwrap()["ctrls"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_velocity_ramp_runs_from_the_first_to_the_last_note() {
        let (mut e, clip) = clip_with_notes(&[0, 480, 960], &[20, 100, 60]);
        let r = e.execute("midi.velocity_ramp", &json!({"clip": clip})).unwrap();
        assert_eq!(r["from"], 20);
        assert_eq!(r["to"], 60);
        assert_eq!(velocities(&mut e, clip), [20, 40, 60]);
    }

    #[test]
    fn a_velocity_ramp_only_touches_the_selection() {
        let (mut e, clip) = clip_with_notes(&[0, 240, 480, 720], &[100, 50, 50, 30]);
        e.execute("midi.velocity_ramp", &json!({"clip": clip, "indices": [1, 2], "to": 90})).unwrap();
        assert_eq!(velocities(&mut e, clip), [100, 50, 90, 30]);
    }

    #[test]
    fn humanize_moves_timing_and_velocity_within_the_amounts() {
        let (mut e, clip) = clip_with_notes(&[960, 1920, 2880], &[100, 100, 100]);
        let r = e.execute("midi.humanize", &json!({"clip": clip, "timing": 30, "velocity": 10, "seed": 7})).unwrap();
        assert_eq!(r["notes"], 3);
        let notes = e.execute("midi.notes", &json!({"clip": clip})).unwrap();
        let notes = notes["notes"].as_array().unwrap();
        assert_eq!(notes.len(), 3);
        assert!(notes.iter().all(|n| (n["velocity"].as_i64().unwrap() - 100).abs() <= 10));
        // Same seed, same performance: repeatable.
        let (mut again, again_clip) = clip_with_notes(&[960, 1920, 2880], &[100, 100, 100]);
        again.execute("midi.humanize", &json!({"clip": again_clip, "timing": 30, "velocity": 10, "seed": 7})).unwrap();
        let other = again.execute("midi.notes", &json!({"clip": again_clip})).unwrap();
        assert_eq!(notes, other["notes"].as_array().unwrap());
    }
}
