//! The built-in Sampler's sample: `mix.sampler_load` decodes an audio file (WAV, AIFF, FLAC, MP3,
//! OGG, anything `file.import_audio` reads) into a session source, resampled to the session rate,
//! and makes it the sample an instrument track's Sampler plays; `mix.sampler_clear` removes it.
//! The source is saved in `Audio Files/` with the session like any other audio, so a session that
//! uses a sample reopens with it. Sampler parameters (root note, key range, ADSR, loop…) are set
//! with `mix.instrument_param`, or all at once with `params` here.
use super::{CommandSpec, bad, bool_or, has_selection, str_param, tracks_required};

use crate::{Engine, EngineError, Result, cmd};
use craft_audio::AudioBuffer;
use serde_json::{Value, json};
use soundcraft_midi::Sequence;
use soundcraft_model::{Clip, ClipContent, ClipId, Insert, TrackId, TrackKind};
use soundcraft_time::{GridValue, NoteValue};
use std::path::Path;

const SAMPLER: &str = "sampler";

/// Largest sample accepted (frames × channels): ten minutes of 192 kHz stereo.
const MAX_SAMPLE_VALUES: usize = 192_000 * 600 * 2;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "mix.sampler_load",
            "Load Sampler Sample",
            [],
            None,
            "{track?, path, params?: {root_note, key_low, key_high, attack, loop_mode, …}, clip?: true}: an instrument track plays the file through the built-in Sampler (made its instrument if it is not already); `clip` gives a track with no MIDI clip a bar to program → {track, source, name, frames, channels, sample_rate, clip?}",
            has_selection,
            load
        ),
        cmd!("mix.sampler_clear", "Clear Sampler Sample", [], None, "{track?}: the track's Sampler stops playing its sample", has_selection, clear),
        cmd!(
            "mix.kit_load",
            "Load Sample Kit",
            [],
            None,
            "{track?, files: [a path, or \"\" for an empty pad, in pad order: Kick, Snare, Clap, Closed Hat, Open Hat, Floor Tom, Low Tom, Mid Tom, High Tom, Crash, Ride, Cowbell], name?}: the track's instrument becomes a Sample Kit playing those recordings on the drum grid's notes → {track, source, frames, pads}",
            has_selection,
            load_kit
        ),
    ]
}

/// The instrument track a sampler command acts on.
fn instrument_track(e: &Engine, id: &str, p: &Value) -> Result<TrackId> {
    let t = tracks_required(e, id, p)?.first().copied().ok_or_else(|| bad(id, "no track"))?;
    if !e.session().track(t).is_some_and(|tr| matches!(tr.kind, TrackKind::Instrument | TrackKind::Midi)) {
        return Err(bad(id, "only instrument and MIDI tracks have a sampler"));
    }
    Ok(t)
}

fn load(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.sampler_load";
    let path = str_param(p, "path").ok_or_else(|| bad(id, "`path` required"))?.to_string();
    let t = instrument_track(e, id, p)?;
    let info = soundcraft_dsp::plugin_info(SAMPLER).ok_or_else(|| bad(id, "the sampler is not available"))?;
    // Validate the parameters before touching the session.
    let mut values = Vec::new();
    if let Some(v) = p.get("params") {
        let obj = v.as_object().ok_or_else(|| bad(id, "`params` must be an object"))?;
        for (k, v) in obj {
            let pi = info.param(k).ok_or_else(|| bad(id, format!("the sampler has no parameter `{k}`")))?;
            let x = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(id, format!("`{k}` must be a number")))?;
            values.push((k.clone(), pi.clamp(x as f32)));
        }
    }
    let bytes = crate::io::read_file(&path)?;
    let name = Path::new(&path).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("Sample").to_string();
    let mut out = attach(e, t, &name, &bytes, Some(&path), values)?;
    // A pitched sound with nothing to play would open a blank editor, so a caller that is making a
    // track to play it can have a bar to program, which is what the piano roll draws.
    if bool_or(p, "clip", false) {
        out["clip"] = json!(ensure_midi_clip(e, t, &name).map(|c| c.0));
    }
    Ok(out)
}

/// A bar-long MIDI clip for a track that has no MIDI clip yet, so the editor opens on something to
/// play; a track that already has one keeps it, and gets nothing back.
fn ensure_midi_clip(e: &mut Engine, t: TrackId, name: &str) -> Option<ClipId> {
    if e.session().track(t).is_none_or(|tr| tr.clips().iter().any(|c| matches!(c.content, ClipContent::Midi { .. }))) {
        return None;
    }
    let s = e.session_mut();
    let bar = GridValue::Note { value: NoteValue::Bar, dotted: false, triplet: false };
    let start = bar.line_at_or_before(0, s.sample_rate, &s.tempo, s.frame_rate);
    let end = bar.next_line(start, s.sample_rate, &s.tempo, s.frame_rate);
    let cid = s.new_clip_id();
    crate::edit::place_clip(s, t, Clip::midi(cid, name.to_string(), start, (end - start).max(1), Sequence::default()));
    Some(cid)
}

/// Decodes `bytes` (a file called `name`, for the format hint) into a new session source and
/// makes it the sample of track `t`'s Sampler, which becomes its instrument if it is not
/// already; `values` are sampler parameters to set. Fails before touching the session.
pub(crate) fn attach(e: &mut Engine, t: TrackId, name: &str, bytes: &[u8], path: Option<&str>, values: Vec<(String, f32)>) -> Result<Value> {
    let id = "mix.sampler_load";
    if !e.session().track(t).is_some_and(|tr| matches!(tr.kind, TrackKind::Instrument | TrackKind::Midi)) {
        return Err(bad(id, "only instrument and MIDI tracks have a sampler"));
    }
    let info = soundcraft_dsp::plugin_info(SAMPLER).ok_or_else(|| bad(id, "the sampler is not available"))?;
    let ext = Path::new(name).extension().and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
    let (file, buf) = craft_audio::decode(bytes, ext.as_deref()).map_err(|err| EngineError::Io(format!("{name}: {err}")))?;
    if buf.frames() == 0 || buf.num_channels() == 0 {
        return Err(EngineError::Io(format!("{name}: no audio")));
    }
    let buf = crate::io::at_rate(buf, e.session().sample_rate.hz(), MAX_SAMPLE_VALUES)
        .map_err(|r| EngineError::Io(format!("{name}: {}", r.message("too long for a sample (ten minutes of 192 kHz stereo at most)"))))?;
    let channels = buf.num_channels();
    let s = e.session_mut();
    let src = crate::io::add_source(s, name, buf, path, soundcraft_model::FileFormat::of(&file));
    let (frames, rate, stem) = s.source(src).map_or((0, 0, String::new()), |x| (x.frames, x.sample_rate, x.name.clone()));
    let tr = s.track_mut(t).ok_or_else(|| bad(id, "no track"))?;
    let keep = tr.instrument.as_ref().is_some_and(|i| i.plugin == SAMPLER);
    if !keep {
        let mut ins = Insert::new(SAMPLER);
        for pi in info.params {
            ins.params.insert(pi.id.to_string(), pi.default);
        }
        tr.instrument = Some(ins);
    }
    if let Some(ins) = tr.instrument.as_mut() {
        ins.sample = Some(src);
        for (k, v) in values {
            ins.params.insert(k, v);
        }
    }
    Ok(json!({"track": t, "source": src, "name": stem, "frames": frames, "channels": channels, "sample_rate": rate}))
}

/// The Sample Kit instrument and the parameter each pad's start is written to, in pad order.
const KIT: &str = "sample_kit";
const PAD_STARTS: [&str; 12] = [
    "Kick Start",
    "Snare Start",
    "Clap Start",
    "Closed Hat Start",
    "Open Hat Start",
    "Floor Tom Start",
    "Low Tom Start",
    "Mid Tom Start",
    "High Tom Start",
    "Crash Start",
    "Ride Start",
    "Cowbell Start",
];

/// `mix.kit_load`: lay the given recordings end to end as one session source and make the track a
/// Sample Kit whose pads are the parts of it, so a kit of WAV files plays from the step grid like
/// any other kit. Files that are not given leave their pad silent.
fn load_kit(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.kit_load";
    let t = instrument_track(e, id, p)?;
    let files = p.get("files").and_then(Value::as_array).ok_or_else(|| bad(id, "`files` must be an array of paths"))?;
    if files.is_empty() || files.len() > PAD_STARTS.len() {
        return Err(bad(id, "`files` must hold 1–12 paths"));
    }
    let rate = e.session().sample_rate.hz();
    let limit = 192_000 * 600 * 2;
    let mut pads: Vec<(String, Option<AudioBuffer>)> = Vec::with_capacity(files.len());
    for f in files {
        let path = f.as_str().unwrap_or_default();
        if path.is_empty() {
            pads.push((String::new(), None));
            continue;
        }
        let bytes = crate::io::read_file(path)?;
        let name = Path::new(path).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("Pad").to_string();
        let ext = Path::new(path).extension().and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
        let (_, buf) = craft_audio::decode(&bytes, ext.as_deref()).map_err(|err| EngineError::Io(format!("{name}: {err}")))?;
        if buf.frames() == 0 || buf.num_channels() == 0 {
            return Err(EngineError::Io(format!("{name}: no audio")));
        }
        let buf = crate::io::at_rate(buf, rate, limit)
            .map_err(|r| EngineError::Io(format!("{name}: {}", r.message("too long for a sample (ten minutes of 192 kHz stereo at most)"))))?;
        pads.push((name, Some(buf)));
    }
    let total: usize = pads.iter().filter_map(|(_, b)| b.as_ref()).map(|b| b.frames()).sum();
    if total == 0 {
        return Err(bad(id, "none of the files has audio"));
    }
    // Lay the pads end to end in stereo, remembering where each one begins as a percentage.
    let mut left = Vec::with_capacity(total);
    let mut right = Vec::with_capacity(total);
    // Pads the pack does not fill begin at the end, so they stay silent.
    let mut starts = vec![100.0_f32; PAD_STARTS.len()];
    for (i, (_, buf)) in pads.iter().enumerate() {
        starts[i] = left.len() as f32 / total as f32 * 100.0;
        let Some(buf) = buf else { continue };
        let l = buf.channels.first().map(Vec::as_slice).unwrap_or(&[]);
        let r = buf.channels.get(1).map(Vec::as_slice).unwrap_or(l);
        left.extend_from_slice(l);
        right.extend_from_slice(r);
    }
    let name = str_param(p, "name").map_or_else(|| "Sample Kit".to_string(), str::to_string);
    let before = e.session_arc();
    let info = soundcraft_dsp::plugin_info(KIT).ok_or_else(|| bad(id, "the sample kit is not available"))?;
    let s = e.session_mut();
    let src =
        crate::io::add_source(s, &name, AudioBuffer { sample_rate: rate, channels: vec![left, right] }, None, soundcraft_model::FileFormat::Wav);
    let frames = s.source(src).map_or(0, |x| x.frames);
    let tr = s.track_mut(t).ok_or_else(|| bad(id, "no track"))?;
    let mut ins = Insert::new(KIT);
    for pi in info.params {
        ins.params.insert(pi.id.to_string(), pi.default);
    }
    ins.sample = Some(src);
    for (param, start) in PAD_STARTS.iter().zip(&starts) {
        ins.params.insert((*param).to_string(), *start);
    }
    tr.instrument = Some(ins);
    // A kit with nowhere to play would open a blank editor, so a track with no MIDI clip gets a
    // bar to program, which is what the step grid draws.
    let clip = ensure_midi_clip(e, t, &name);
    e.push_undo("Load Sample Kit", before);
    Ok(json!({"track": t, "source": src, "name": name, "frames": frames, "pads": starts, "clip": clip.map(|c| c.0)}))
}

fn clear(e: &mut Engine, p: &Value) -> Result<Value> {
    let id = "mix.sampler_clear";
    let t = instrument_track(e, id, p)?;
    let ins = e.session_mut().track_mut(t).and_then(|tr| tr.instrument.as_mut()).filter(|i| i.plugin == SAMPLER);
    let ins = ins.ok_or_else(|| bad(id, "the track's instrument is not the sampler"))?;
    let had = ins.sample.take();
    Ok(json!({"track": t, "cleared": had}))
}

#[cfg(test)]
mod tests {
    use crate::Engine;
    use craft_audio::{AudioBuffer, BitDepth, EncodeFormat, EncodeOptions};
    use serde_json::json;
    use soundcraft_midi::{Note, Sequence};
    use soundcraft_model::{Clip, TrackId};
    use soundcraft_time::{Range, TICKS_PER_QUARTER};
    use std::path::PathBuf;

    /// A scratch folder for one test.
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-sampler-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes a generated tone (no recorded or third-party audio) as a 16-bit WAV.
    fn tone_wav(path: &std::path::Path, freq: f32, rate: u32, secs: f32, channels: usize) {
        let n = (rate as f32 * secs) as usize;
        let one: Vec<f32> = (0..n).map(|i| 0.5 * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin()).collect();
        let buf = AudioBuffer { sample_rate: rate, channels: vec![one; channels] };
        let opts = EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(BitDepth::Int16);
        std::fs::write(path, craft_audio::encode(&buf, &opts).unwrap()).unwrap();
    }

    fn instrument_track(e: &mut Engine) -> TrackId {
        e.execute("track.new", &json!({"kind": "instrument", "format": "stereo"})).unwrap();
        e.session().tracks.last().unwrap().id
    }

    /// One MIDI note (pitch, start in quarter notes, length in quarters) on the track at 120 bpm.
    fn add_notes(e: &mut Engine, t: TrackId, notes: &[(u8, i64, i64)]) {
        let q = TICKS_PER_QUARTER;
        let mut seq = Sequence::default();
        for &(pitch, start, len) in notes {
            seq.notes.push(Note { pitch, velocity: 127, release_velocity: 64, channel: 0, start: start * q, length: len * q });
        }
        let s = e.session_mut();
        let cid = s.new_clip_id();
        crate::edit::place_clip(s, t, Clip::midi(cid, "notes", 0, 48_000 * 8, seq));
    }

    fn render(e: &Engine, secs: i64) -> Vec<Vec<f32>> {
        soundcraft_mix::render_range(e.session(), Range::new(0, 48_000 * secs), 512)
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn loads_a_sample_plays_it_and_undoes() {
        let d = dir("play");
        let wav = d.join("tone.wav");
        tone_wav(&wav, 440.0, 44_100, 2.0, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        add_notes(&mut e, t, &[(60, 0, 1), (72, 2, 1)]);
        assert!(peak(&render(&e, 2)[0]) > 0.0, "the default synth plays the notes first");
        let r = e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy()})).unwrap();
        assert_eq!(r["frames"], 96_000, "resampled to the 48 kHz session: {r}");
        assert_eq!(r["sample_rate"], 48_000);
        assert_eq!(r["channels"], 1);
        assert_eq!(r["name"], "tone");
        let ins = e.session().track(t).unwrap().instrument.clone().unwrap();
        assert_eq!(ins.plugin, "sampler");
        assert_eq!(ins.sample.map(|s| s.0), r["source"].as_u64());
        let out = render(&e, 2);
        // Middle C plays the tone at its pitch for the first quarter (0.5 s), key 72 an octave up.
        let first = &out[0][2400..21_600];
        let second = &out[0][50_400..69_600];
        assert!(peak(first) > 0.05, "the sample plays");
        let (a, b) = (crossings(first), crossings(second));
        assert!((a as f32 - 176.0).abs() <= 2.0, "440 Hz over 0.4 s: {a}");
        assert!((b as f32 - 352.0).abs() <= 3.0, "an octave up: {b}");
        assert!(peak(&out[0][36_000..48_000]) < 1e-3, "released between the notes");
        e.execute("edit.undo", &json!({})).unwrap();
        let back = e.session().track(t).unwrap().instrument.clone().unwrap();
        assert_eq!(back.plugin, "subtractive_synth");
        assert!(back.sample.is_none());
        assert!(e.session().sources.is_empty(), "undo removes the source too");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn loads_dropped_bytes_as_one_undo_step() {
        let d = dir("bytes");
        let wav = d.join("tone.wav");
        tone_wav(&wav, 440.0, 48_000, 0.5, 1);
        let bytes = std::fs::read(&wav).unwrap();
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        let steps = e.undo_history().len();
        let r = crate::io::load_sampler_bytes(&mut e, t, "dropped.wav", &bytes).unwrap();
        assert_eq!(r["name"], "dropped");
        assert_eq!(r["frames"], 24_000);
        assert_eq!(e.undo_label(), Some("Load Sampler Sample"));
        assert_eq!(e.undo_history().len(), steps + 1);
        let src = e.session().sources.first().cloned().unwrap();
        assert!(src.unsaved, "written into Audio Files on the next save");
        assert!(e.undo());
        assert!(e.session().sources.is_empty());
        assert_eq!(e.session().track(t).unwrap().instrument.as_ref().map(|i| i.plugin.as_str()), Some("subtractive_synth"));
        assert!(crate::io::load_sampler_bytes(&mut e, t, "junk.wav", b"not audio").is_err());
        e.execute("track.new", &json!({"kind": "audio"})).unwrap();
        let audio = e.session().tracks.last().unwrap().id;
        assert!(crate::io::load_sampler_bytes(&mut e, audio, "tone.wav", &bytes).is_err(), "an audio track");
        assert!(e.session().sources.is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    /// A pitched library sound gets a bar to play, so the editor is never blank, and asking again
    /// leaves the track's own clip alone.
    #[test]
    fn a_sampler_load_can_give_the_track_a_clip() {
        let d = dir("clip");
        let wav = d.join("pluck.wav");
        tone_wav(&wav, 330.0, 48_000, 1.0, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        let r =
            e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": {"root_note": 60}, "clip": true})).unwrap();
        let clip = r["clip"].as_u64().expect("the sound brings a clip: {r}");
        let clips = e.session().track(t).unwrap().clips().to_vec();
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].id.0, clip);
        assert!(matches!(clips[0].content, soundcraft_model::ClipContent::Midi { .. }));
        assert_eq!(clips[0].range().len(), 96_000, "a bar at 120 bpm");
        add_notes(&mut e, t, &[(60, 0, 2)]);
        assert!(peak(&render(&e, 1)[0]) > 0.05, "the notes play through the sampler");
        let again = e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "clip": true})).unwrap();
        assert_eq!(again["clip"], json!(null), "a track that already has a clip keeps it");
        assert_eq!(e.session().track(t).unwrap().clips().len(), 1);
        // Without `clip`, a load stays what it always was: no clip appears.
        let plain = instrument_track(&mut e);
        let r = e.execute("mix.sampler_load", &json!({"track": plain.0, "path": wav.to_string_lossy()})).unwrap();
        assert!(r.get("clip").is_none(), "no clip unless asked: {r}");
        assert!(e.session().track(plain).unwrap().clips().is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn loads_flac_and_aiff_too() {
        let d = dir("formats");
        let n = 4800;
        let tone: Vec<f32> = (0..n).map(|i| 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / 96_000.0).sin()).collect();
        let buf = AudioBuffer { sample_rate: 96_000, channels: vec![tone.clone(), tone] };
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        for format in [EncodeFormat::Flac, EncodeFormat::Aiff] {
            let ext = format.extension();
            let path = d.join(format!("tone.{ext}"));
            let opts = EncodeOptions::new(format);
            std::fs::write(&path, craft_audio::encode(&buf, &opts).unwrap()).unwrap();
            let r = e.execute("mix.sampler_load", &json!({"track": t.0, "path": path.to_string_lossy()})).unwrap();
            assert_eq!(r["channels"], 2, "{ext}");
            assert_eq!(r["frames"], 2400, "{ext}: 96 kHz resampled to the 48 kHz session");
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn instrument_params_reach_the_sampler() {
        let d = dir("params");
        let wav = d.join("tone.wav");
        tone_wav(&wav, 440.0, 48_000, 2.0, 2);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        add_notes(&mut e, t, &[(60, 0, 1)]);
        e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": {"key_low": 61}})).unwrap();
        assert_eq!(peak(&render(&e, 1)[0]), 0.0, "key 60 is below the key range");
        e.execute("mix.instrument_param", &json!({"track": t.0, "param": "key_low", "value": 0})).unwrap();
        e.execute("mix.instrument_param", &json!({"track": t.0, "param": "root_note", "value": 48})).unwrap();
        let out = render(&e, 1);
        assert!((crossings(&out[0][2400..21_600]) as f32 - 352.0).abs() <= 3.0, "root note 48: key 60 plays an octave up");
        assert!(peak(&out[1]) > 0.05, "a stereo sample plays on both sides");
        assert!(e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": {"nope": 1}})).is_err());
        assert!(e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": {"root_note": "C3"}})).is_err());
        assert!(e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": 3})).is_err());
        assert_eq!(e.session().sources.len(), 1, "rejected loads add nothing");
        // Reloading keeps the sampler's settings and swaps the sample.
        let r = e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy()})).unwrap();
        let ins = e.session().track(t).unwrap().instrument.clone().unwrap();
        assert_eq!(ins.params.get("root_note"), Some(&48.0));
        assert_eq!(ins.sample.map(|s| s.0), r["source"].as_u64());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn clear_silences_the_sampler() {
        let d = dir("clear");
        let wav = d.join("tone.wav");
        tone_wav(&wav, 440.0, 48_000, 1.0, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        add_notes(&mut e, t, &[(60, 0, 1)]);
        e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy()})).unwrap();
        assert!(peak(&render(&e, 1)[0]) > 0.05);
        let r = e.execute("mix.sampler_clear", &json!({"track": t.0})).unwrap();
        assert!(r["cleared"].is_u64());
        assert_eq!(peak(&render(&e, 1)[0]), 0.0);
        e.execute("mix.instrument", &json!({"track": t.0, "plugin": "drum_synth"})).unwrap();
        assert!(e.execute("mix.sampler_clear", &json!({"track": t.0})).is_err(), "not a sampler");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_sampled_session_saves_and_reopens_with_its_sample() {
        let d = dir("save");
        let wav = d.join("pluck.wav");
        tone_wav(&wav, 330.0, 22_050, 1.0, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        add_notes(&mut e, t, &[(64, 0, 1)]);
        e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy(), "params": {"root_note": 64, "loop_mode": 1}})).unwrap();
        let before = render(&e, 1);
        let path = d.join("song.scraft");
        e.execute("session.save_as", &json!({"path": path.to_string_lossy()})).unwrap();
        std::fs::remove_file(&wav).unwrap();
        let mut e2 = Engine::default();
        e2.execute("session.open", &json!({"path": path.to_string_lossy()})).unwrap();
        let ins = e2.session().track(t).unwrap().instrument.clone().unwrap();
        assert_eq!(ins.plugin, "sampler");
        assert_eq!(ins.params.get("loop_mode"), Some(&1.0));
        let after = render(&e2, 1);
        assert!(peak(&after[0]) > 0.05, "the saved copy in Audio Files plays");
        let diff = before[0].iter().zip(&after[0]).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(diff < 1e-5, "same audio after reopening: {diff}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn refuses_bad_input() {
        let d = dir("bad");
        let junk = d.join("junk.wav");
        std::fs::write(&junk, b"definitely not audio").unwrap();
        let empty = d.join("empty.wav");
        let opts = EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(BitDepth::Int16);
        std::fs::write(&empty, craft_audio::encode(&AudioBuffer { sample_rate: 48_000, channels: vec![vec![]] }, &opts).unwrap()).unwrap();
        let wav = d.join("ok.wav");
        tone_wav(&wav, 440.0, 48_000, 0.1, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        e.execute("track.new", &json!({"kind": "audio"})).unwrap();
        let audio = e.session().tracks.last().unwrap().id;
        let load = |e: &mut Engine, track: u64, path: &std::path::Path| {
            e.execute("mix.sampler_load", &json!({"track": track, "path": path.to_string_lossy()}))
        };
        assert!(load(&mut e, t.0, &junk).is_err(), "not audio");
        assert!(load(&mut e, t.0, &empty).is_err(), "no frames");
        assert!(load(&mut e, t.0, &d.join("missing.wav")).is_err(), "missing file");
        assert!(load(&mut e, audio.0, &wav).is_err(), "an audio track");
        assert!(load(&mut e, 999_999, &wav).is_err(), "no such track");
        assert!(e.execute("mix.sampler_load", &json!({"track": t.0})).is_err(), "no path");
        assert!(e.execute("mix.sampler_clear", &json!({"track": audio.0})).is_err());
        assert!(e.session().sources.is_empty());
        assert_eq!(e.session().track(t).unwrap().instrument.as_ref().map(|i| i.plugin.as_str()), Some("subtractive_synth"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn missing_media_plays_silence() {
        let d = dir("missing");
        let wav = d.join("tone.wav");
        tone_wav(&wav, 440.0, 48_000, 1.0, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        add_notes(&mut e, t, &[(60, 0, 1)]);
        let r = e.execute("mix.sampler_load", &json!({"track": t.0, "path": wav.to_string_lossy()})).unwrap();
        let src = soundcraft_model::SourceId(r["source"].as_u64().unwrap());
        e.session_mut().pool.remove(src);
        assert_eq!(peak(&render(&e, 1)[0]), 0.0);
        let _ = std::fs::remove_dir_all(d);
    }

    /// A kit is one session source holding the pads end to end, played on the drum notes.
    #[test]
    fn a_kit_of_recordings_plays_from_the_drum_notes() {
        let d = dir("kit");
        let (low, high) = (d.join("kick.wav"), d.join("snare.wav"));
        tone_wav(&low, 110.0, 48_000, 0.2, 1);
        tone_wav(&high, 880.0, 48_000, 0.2, 1);
        let mut e = Engine::default();
        let t = instrument_track(&mut e);
        let r = e.execute("mix.kit_load", &json!({"track": t.0, "files": [low.to_string_lossy(), high.to_string_lossy()], "name": "Kit"})).unwrap();
        assert_eq!(r["pads"].as_array().map(Vec::len), Some(12));
        let ins = e.session().track(t).unwrap().instrument.clone().unwrap();
        assert_eq!(ins.plugin, "sample_kit");
        assert_eq!(ins.params.get("Kick Start"), Some(&0.0));
        let snare = ins.params["Snare Start"];
        assert!((snare - 50.0).abs() < 0.5, "the snare starts halfway: {snare}");
        assert!(ins.sample.is_some(), "the whole kit is the track's sample");
        assert_eq!(e.session().sources.len(), 1, "one source for the kit");
        // The track gets a bar to program, so the step grid has a clip to draw.
        let clip = r["clip"].as_u64().expect("a clip on the kit's track");
        let clips = e.session().track(t).unwrap().clips();
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].id.0, clip);
        assert!(matches!(clips[0].content, soundcraft_model::ClipContent::Midi { .. }));
        assert!(clips[0].range().len() > 0, "the bar is not empty");
        add_notes(&mut e, t, &[(36, 0, 2)]);
        assert!(peak(&render(&e, 1)[0]) > 0.05, "the kick's note plays its recording");
        // A pad left empty is silent, and the pad map is the grid's.
        let empty = e.execute("mix.kit_load", &json!({"track": t.0, "files": [low.to_string_lossy(), ""]})).unwrap();
        assert_eq!(empty["pads"].as_array().unwrap()[1], 100.0);
        assert_eq!(empty["clip"], json!(null), "a track that already has clips keeps them");
        assert_eq!(e.session().track(t).unwrap().clips().len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }
}
