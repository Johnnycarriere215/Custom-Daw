# SoundCraft manual

This is the manual for the desktop app: how to start a session, play a keyboard, record, edit and
mix. It is meant to be read in order the first time and dipped into afterwards.

> **Keep this file current.** It is part of the repository, and every change that adds, moves,
> renames or removes a control, shortcut, default or workflow updates the matching section here in
> the same commit. If a step below does not match the app, that is a bug in the manual.

## 1. First start

Install from the releases page (Windows setup `.exe`, `.msi` or portable `.zip`, macOS `.dmg`, Linux
AppImage, `.deb`, `.rpm` or Flatpak). Builds are unsigned: Windows SmartScreen and macOS Gatekeeper
will ask you to confirm the first launch.

On Windows, the **setup `.exe`** is the easiest way: run it, press **Install SoundCraft**, and it
installs for the current account without administrator rights. It adds Start menu and desktop
shortcuts, registers SoundCraft for `.scraft` sessions and under **Open with** for audio and MIDI
files, and adds an **Uninstall** entry in Windows Settings. Leave **Open SoundCraft when the install
finishes** ticked to start the app right away. To remove SoundCraft, use that Uninstall entry (or
run `uninstall.ps1` in the install folder). The installed copy updates itself through the Update
button below.

On Linux the main window is resizable and the menus and Edit toolbar scroll when the window is
narrower, so every button stays reachable. A Wayland session starts on native Wayland, where resizing
and tiling work best and clicks stay under the pointer when the display uses fractional scaling;
set `SOUNDCRAFT_WAYLAND=0` to force XWayland instead.

**Updates.** The **Update** button in the sidebar (expand it with the arrow at the top) or
**DAW › Check for Updates…** looks for a newer release on this project's GitHub releases page. When there is one, the window shows its
version; press **Update and Restart** and the app downloads it, checks its checksum, installs it in
place and starts again as the new version. Save or close your work first: the update restarts the
app. On Windows it updates the setup `.exe` install, a portable `.zip` copy and an MSI install; on Linux it updates an
AppImage and a standalone copy such as `~/.local/bin/soundcraft`. If the app cannot write to its
folder, the window still shows the error or that a new version exists; install that one from the
release page. The same action is the `app.checkForUpdates` command.

The app reopens the screen you left it on. One shared **sidebar** switches screens and opens the
Studio panels. It starts **collapsed** in Studio as a narrow icon rail, so the arrangement gets the
room; click the arrow at the top to open it and drag its right edge to set its width. Home and
Live open with the sidebar expanded, and you can collapse it there too. Three screens sit in it:

| Screen | What it is for |
|---|---|
| **Home** | Start or reopen a session, add a track in one tap, see the session you have open. |
| **Studio** | The arrangement, the transport, the mixer and the editors. This is where you make music. |
| **Live** | Play samples from MIDI pads, song by song, with no session needed. |

The menu bar above everything holds the full command set (`File`, `Edit`, `Track`, `Clip`,
`Event`, `AudioSuite`, `Options`, `Setup`, `Window`). Nothing in the friendly screens is the only
way to do something: every button is also a menu item, a shortcut and a scriptable command.

**Guided tutorial.** The **Tutorial** button (the `?` icon in the sidebar) opens a
short guided tour. It dims the window, outlines the control each step talks about and shows a
card with **Back**, **Next**, **Close** and **Skip tour**; the arrow keys also move between steps
and `Esc` closes it. There is an **Open it** button on steps that open a screen, and the last
step has **Replay**. Open the tour again any time from the same button, or with the
`window.tutorial` command. It is not shown automatically on first start.

## 2. Start a session

On **Home**:

- **New Project** starts an empty session at 48 kHz, 24-bit, 120 BPM, 4/4.
- **Open Project…** loads a session from disk.
- **Import Audio…** brings audio or MIDI into the session already open.
- **Add a track** in the sidebar (expand it with the arrow if it is collapsed) adds an Audio, Instrument, Drums or Voice track and jumps to Studio.

If you close with unsaved changes the app asks first. Autosave runs while you work, and after a
crash the app offers to recover the last autosave on the next start.

**Save Session** (`⌘S` / `Ctrl+S`) writes back to the session's own file, and the status bar
confirms it with the file it wrote. The first save, and **Save Session As…** (`⌘⇧S`), ask where:
the dialog starts at the file the session already has or, for a session saved for the first time,
in the folder the last session was saved to, rather than in your home folder.
**Save Session Copy In…** puts a copy in a folder of its own beside the session.

## 3. Studio at a glance

From the top down and left to right:

1. **Sidebar** — the one shared navigation column. On every screen it switches **Home**, **Studio**
   and **Live**. Expanded, it has the Studio panel buttons (**Playlist**, **Piano Roll**, **Channel
   Rack**, **Mixer**, **Keyboard**, **Browser**, **Collaborate**, **Tutorial** and **Update**), the
   **Add effect** list for the selected track, the MIDI sound picker and **Open keys and pads**. On
   Studio it starts collapsed to an icon rail (the icons open the same panels); click the arrow at
   the top to open it, drag its right edge to resize it, or set **Sidebar width** in the **Layout**
   menu. Only the current screen and Studio panels are highlighted in it.
2. **Edit toolbar** — edit modes and tools, zoom, transport, the main counter and
   start/end/length, tempo, meter, grid and nudge, the output meter, undo/redo and **Save Session**
   (lit while there are unsaved changes).
3. **Track headers** and the **timeline**.
4. **Clips** list on the right, and the **MIDI editor**, **Memory Locations** and **Undo History**
   tabs at the bottom. The **Layout** menu at the end of that bar hides or shows each of these
   parts, sets every track's height (**Micro** to **Large**, or **Fit all tracks** to fit the whole
   list at once), scales the interface from 75 % to 200 %, sets the track header width, mixer strip
   width and sidebar width, and resets the panel layout. The MIDI editor can also be dragged down
   to a thin strip, or shut with **Window › MIDI Editor**.

### Track headers

Each header carries, top to bottom:

- A band and strip in the **track's colour**. Double-click the strip to change it.
- The **name** (double-click to rename, drag to reorder).
- **R**, **I**, **S**, **M**: record-enable, input monitoring, solo, mute.
- The **instrument** (instrument tracks) or elastic-audio algorithm (audio tracks).
- The **track view** (waveform, notes, volume automation…) and the **automation mode**.
- On a **tall** header, a **volume slider** and a **pan knob** you can drag right there. Drag the
  bottom edge of a header to make it taller or shorter. Double-click the slider for 0 dB, the knob
  for centre.

The narrow columns to the right of the header (Inserts, Sends, I/O, Comments) are optional: turn
them on in **View › Edit Window Views**. With them off you get the simple layout; with them on you
get the full Pro Tools-style surface. The **I/O** column also shows volume and pan as numbers you
can click for a fader.

## 4. Plug in a MIDI keyboard

This is the shortest path from "keyboard on the desk" to "sound coming out":

1. Plug the keyboard in over USB and switch it on.
2. SoundCraft opens every MIDI input it finds and rescans every two seconds, so there is nothing
   to configure. The connected devices are listed in the **MIDI sound** section of the sidebar when
   it is expanded.
3. Click the **MIDI sound** picker in the sidebar (expand the sidebar with the arrow at the top if
   Studio is collapsed) and choose a keyboard sound: Soft Piano, Bright Piano, E-Piano, Clav, Drawbar
   Organ, Music Box, Warm Pad, Synth Brass, Butter Strings, Butter Strings Wide, Analog Strings,
   Glass Keys, Warm Bass or Pluck Synth.
4. The app makes an instrument track named after the sound (or reuses the instrument track you
   have selected), loads the sound, switches **input monitoring** on, and opens the **MIDI
   Keyboard** window.
5. Play. Your keyboard is heard through the track, and the on-screen keys play too: click and hold
   a key, and use **− / +** for the octave.
6. Change sound from the keyboard itself: the MIDI Keyboard window's **Sound** row has **◀ ▶** to
   step through every sound and then every kit, wrapping round, and clicking the name opens the full
   list. The sidebar's **MIDI sound** picker opens the same list, and **Open keys and pads** opens
   the window.
7. **Edit sound** on that row opens the sound's own controls — tone, cutoff, envelope, tuning for a
   synth; kick, snare and hat settings or the **Kit** choice for drums — in a floating window. It
   stays open beside the keys, so you can play while you turn knobs, and every change is one undo
   step.

**Pads and drum kits.** A pad controller is set up the same way. The same picker has **Drum kits
for the pads**: Standard Kit (a plain acoustic kit to start with), Studio Kit, Big Room, Dusty
Break, Sub Boom, Electro Kit, Room Kit, Tabla and Tabla Room. Choosing one makes a drum track (or reuses the drum track you have selected or already
have), loads the kit, switches input monitoring on, and adds a row of **pads** under the keys. The
two tabla kits keep the pads where they are and rename them to hand-drum strokes: the left hand's
basses **Ge, Ke, Tun, Dha, Dhin** and the right hand's **Na, Tin, Te, Ta, Ti, Kat**. Tap a pad in the window,
or hit the pads on your controller: they send the usual drum notes (kick on the first pad, snare,
closed hat, open hat, then the toms, crash and ride), so nothing needs mapping. Because the kit
goes on its own track, a keyboard sound on another track keeps playing at the same time; the
picker shows the kit's name whenever the selected track's settings match it.

**Size the keys and pads.** The MIDI Keyboard window is resizable. At the bottom of the window,
**Key height** sets how tall the on-screen keys are and **Pad height** sets how tall each drum pad
is; both are saved in your preferences, so the next time you open the window it keeps the size you
chose.

To record what you play, record-enable the track (**R**) and press record. The take lands as a
MIDI clip on that track.

**The keyboard plays the track you selected.** Click a track header, a clip on it or a Mix
strip, and the keyboard sounds through that track's own instrument: its **input monitoring** comes on
and the track you had selected before goes back off, so only one sound is heard unless you say
otherwise. Select two or more MIDI or instrument tracks and every one of them plays from the same
keys, each through its own instrument and its own inserts: a bass on one track and Butter Strings
with a phaser on another sound together, layer into one part, and record as separate clips that
move independently afterwards. Record-enable is untouched, so arming is still yours to set, and a
track you switch on by hand keeps its monitor when the selection moves on.

**Two keyboards, one track.** A track can listen to more than one MIDI device: open its input
selector and tick every device it should hear. Both controllers then play the same instrument —
the selector names them together (*Keys, Pad*) — and unticking them all goes back to every device.
The channel choice below applies to all of them, so two keyboards can also be split by channel.

**More sounds.** The picker's **More instruments…** opens the track's full instrument list,
including hosted CLAP, VST3 and Audio Unit instruments. **My own sample…** switches the track to
the built-in **Sampler** and opens it: click **Load Sample…** there, and that WAV, AIFF, FLAC, MP3
or OGG file plays across the keys and pads. It is one file pitched across the range, not a whole
kit of samples.

**Its waveform zooms.** Scroll the wheel over the sample strip to zoom into it around the
pointer, all the way down to individual samples however long the recording is — double-click fits
it again — and Shift-wheel or a middle-button drag moves along it, with the scale in the corner. A clip's waveform in the timeline scales with **⌘⌥[ / ]** (`Ctrl+Alt+[ / ]`),
the toolbar's wave key, or Alt+wheel over the tracks.

**Starter Sounds, built in.** **Browser** in the sidebar opens the sound library. The
**Starter Sounds** pack is written into the library folder on first start, so sounds are ready at
once and work offline: a 12-piece **808 Drum Kit** (kick, snare, clap, closed and open hat,
cowbell, low and high tom, rim, crash, ride and conga — **New drum kit** loads them all onto the
step grid), **Butter Strings** and **Butter Strings Staccato**, and synths (**Neon Lead**, **Warm
Pad**, **Glass Pluck**, **Future Bass Chord**, **Analog Brass**, **Choir Aah** and **Deep Bass**).
They are synthesised by SoundCraft itself, with no third-party samples. Type in the **Filter
sounds** box to narrow the list, and use **Preview** and **New track** as for any other sound.

**Sounds from the internet.** The same window lists free packs, each with its licence,
downloaded with one click into a single folder (`…/SoundCraft/Sound Library`) that every session
shares and every later run reads again. **Stargate Drum Kit** brings
16 one-shot drums — kicks, snares, claps, closed and open hats, crash, ride, toms, rim and
percussion — and **Studio Colours** brings 10 recorded instruments for keys and bass: two pianos,
harpsichord, church organ, FM piano, synth bass, marimba, glockenspiel, vibraphone and kalimba.
Every downloaded sound has a **Preview** key that plays it through the outputs on its own — no
track, no transport, nothing added to the session — so you can hear it before deciding. **New
track** makes an instrument track named after the sound whose **Sampler** plays that recording:
drums load as one-shots, so a hit sounds the same however long the key is held, and pitched sounds
are set to their recorded note so they play in tune across the keys. The new track comes with a
bar-long clip, so the MIDI editor and the step grid open on something to play instead of a blank
"add a clip" state; **Clip › New MIDI Clip** makes more when one bar is not enough.

**Your own folders.** **Add a folder…** at the top of **In your library** indexes a folder of
your own sounds — WAV, AIFF, FLAC, MP3 or OGG, up to six folders deep — as a pack named after it,
and every sound in it gets the same **Preview** and **New track** keys. Nothing is copied or moved:
the files stay where they are, **Scan again** picks up sounds added since, and **Remove** only
forgets the folder — it never deletes your files.

A drum pack also has **New drum kit**: one instrument track playing the whole pack as a **Sample
Kit**, so its drums open in the **step grid** exactly like the built-in kits. Each drum fills its
pad (list order from kick and snare down to ride), the grid's rows are the twelve pads, and pads
the pack leaves empty stay silent. The track comes with a bar-long clip, so the step grid opens
ready to program instead of asking for a clip; make more clips with **Clip › New MIDI Clip** when
one bar is not enough. In the kit's instrument window the pad start sliders say where
each drum begins in the packed recording, so a pad's part can be trimmed there. The recording is copied into the session when you use it, so a session still plays its
sounds on another machine; the library folder is only the source. Its `CREDITS.txt` names each
pack's licence and homepage, and `index.json` is the list the window shows. Pack files are WAV,
and downloading needs the desktop app (the web build has no folder to keep them in). **File ›
Save** keeps the kit — the recordings travel inside the session file — so it is there next time
the app opens.

The sixteen keyboard sounds are **settings for the built-in Subtractive Synth** and the eleven drum
kits are **settings for the built-in Drum Synth** (its **Kit** setting chooses Studio, Tabla, 808 or
Phonk), not recordings: they are synthesised, as every built-in instrument in SoundCraft is. They
are honest starting points, not a sampled grand piano, a sampled kit or a recorded tabla.

**Butter Strings** and **Velvet Strings** use triangle waves with a low corner and almost no
resonance, which is what makes them glide rather than buzz: hold a chord and nothing in it
crackles, and the slower **filter attack** opens them like a section rather than a switch. The 808
and Phonk kits give the kick a long tuned sub that glides into its note, and put the 808 cowbell on
pad **Cowbell** (note 56).

**If the strip does not appear, or a key makes no sound:**

- **Set up…** on the strip (or **Setup › Playback Engine…**) lists every MIDI input with a
  checkbox, its state (*connected*, *off*, *could not be opened*) and a **Test** button that shows
  the last message received. Press a key: if nothing appears, the device is not reaching the app.
- On Windows many drivers allow one program at a time. Close other music software, or untick the
  device here to release it.
- Check the track's **I** (input monitoring) is lit, and that the track is not muted.
- A track's input selector (I/O column or Mix window) can restrict it to one device or channel;
  *All MIDI* listens to everything.
- There is no MIDI input on FreeBSD or in the web build. Details: [midi-input.md](midi-input.md).

## 5. Add and arrange tracks

- **Track › New Tracks…** (`⌘⇧N` / `Ctrl+Shift+N`) opens the multi-row dialog: each row has its
  own count, format (mono/stereo/…), type, **sound**, timebase (samples or ticks) and name.
- The **Sound** column is there for instrument rows: choose a drum kit (**808 Kit**, **Phonk Kit**,
  Standard Kit, Tabla…) and the new track is a **drum track** whose clips open on the drum grid, or
  choose a keyboard sound (**Warm Bass**, **Butter Strings**, Soft Piano…) and the track starts
  playing it. There is nothing to load afterwards.
- **MIDI In** sits beside it: the MIDI device the new track listens to, by name. It starts on the
  first connected keyboard, so an instrument track is never made with nothing bound to it, and
  the option **All devices** in that list hears every input at once. Fine-tuning by channel is one
  change away in the track's I/O selector or the Mix window, where **All MIDI**, a channel and any
  number of devices can be ticked, so one track can hear two keyboards at once.
- Clicking the tool that is already chosen lets it go and returns to the **Selector**, the plain
  pointer, so a mode is never left on by accident.
- **Undo** and **Redo** are back and forward arrows (lit only when there is something to go back
  or forward to; hovering says what they would do), and **Save Session** is beside them at the
  right end of the Edit toolbar, filled in while there are unsaved changes.
- **Left/Right** move the playhead one second (**Shift**: five seconds) without changing any
  material, like a video player's arrow keys. **Alt+Left/Right** centre the view on the selection.
- Double-clicking empty space past the last channel strip in the **Mixer** also opens it.
- Drag clips to move them; drag their edges to trim; drag the corner handles to fade. The tools
  (Smart, Selector, Grabber, Trim, Pencil, Zoom, Scrubber) change what a drag does.
- **Edit modes** (Shuffle, Spot, Slip, Grid) decide how a moved clip snaps. Grid is the friendly
  default for most work.

**Copy and paste tracks.** Click a track header or a row in the **Tracks** panel
to select tracks, then press **⌘C** / **Ctrl+C** to copy them and **⌘V** / **Ctrl+V** to
paste. The pointer must stay over the track list or the track headers (or only tracks are
selected), so Copy and Paste keep acting on clips elsewhere in the Edit window. Pasted tracks
land below the selected track, with new names (“Kick copy”), their own ids and clips, and stay
selected; Undo removes them. Right-click any track header or row in the Tracks panel for the full
track menu — **Copy Tracks**, **Paste Tracks**, Rename, Duplicate, Delete, Track Height, Track
Color and more.

**Resize the workspace.** Drag the divider at the right edge of the track header block
(before the timeline) to make the header column wider or narrower, drag the bottom edge of a track header to
change its height, and drag the right edge of a mixer strip to resize every strip in wide mode.
The **Layout** menu in the Edit window also has sliders for **Interface scale** (75–200 %),
**Track header width** and **Mixer strip width**, plus track-height presets and **Fit all
tracks**.

## 6. Record

1. Choose the input in the track's I/O column (or **Setup › Playback Engine…** for the device).
2. Click **I** to monitor, **R** to arm.
3. Press **R** on the keyboard (or the record key, or `⌘Space` / F12), play, press it again to stop.
   Each pass with loop recording makes its own playlist take.

**Metronome and count-off.** **Click** in the tempo group is the metronome: a short blip on every
beat, accented on beat one of each bar, at the volume set in **Setup › Click/Countoff…**.
**Count Off** beside it plays that click for a few bars before the music starts, and the number
next to it is the length of the count-in — drag it or click and type, from 1 to 64 bars. A
recording started this way plays the count-in first and begins on the downbeat; the count-in is
heard but never kept in the take.

**Recording follows the track you selected.** With MIDI or instrument tracks selected and none of
them in record, pressing record puts the selected track in record and takes the other MIDI tracks
out of it. The part you are about to play therefore lands on the track you picked, not on the one an
earlier pass left armed; the **R** keys on the headers show the switch, and the status line names
the track.

**Nothing already recorded is replaced.** A pass over a track that already holds material there puts
the new clip on a playlist of its own and switches to it, so the earlier take stays on the playlist
before it (the track's playlist menu reaches it). Loop recording does the same for every pass.

To overlay parts: record the first part, add a track (**Track › New…** or the **+** on the Home
screen), click its header to select it, pick its sound, and record again. The first part keeps
playing while you record the second.

Input monitoring runs through the full channel strip, so you hear the inserts while you play.

## 7. Edit MIDI

Select a MIDI or instrument track and open the **MIDI editor** tab (or **Window › MIDI Editor**).
The **Pencil** button at the left of the MIDI Editor tools row turns note drawing on and off: click
the piano roll to add a note, drag to move it. An empty MIDI Editor shows a clear **Add MIDI Clip**
button; clicking anywhere in the empty pane does the same.

**Change the sound of any MIDI track.** Click the sound field in a MIDI track's header (it reads
**Choose sound** until one is set), the **INSTRUMENT** slot on its Mixer strip, or the sound
picker in the **MIDI Keyboard**; pick a keyboard sound, a drum kit or an instrument. Every MIDI
track can take its own sound, not only tracks made as instrument tracks.
Draw notes with the pencil, drag them, change velocity in the lane below. A note you click or draw
is heard at once through the track's instrument, so notes can be placed by ear without a MIDI
keyboard. **Step input** writes notes from the on-screen keyboard or drum pads at the insertion
point as you click; if the track has no MIDI clip yet, a bar-long clip is made there first.

**Stretch, move and copy notes.** Drag the right edge of a note to make it longer or shorter; the
pointer shows a resize arrow over the edge, and the edge is wide enough to grab with a trackpad.
**Shift+← / Shift+→** shortens or stretches every selected note by one grid step. Arrows move the
selected notes (Shift = octave), and **Cmd/Ctrl+C**, **X** and **V** copy, cut and paste the selected
notes with the piano roll in use, pasting at the insertion point. Delete removes the selected
notes.

**Opening the editor from a track.** Right-click a track's header (or its row in the **Tracks**
panel) and choose **Open MIDI Editor**; on a track that plays a kit the same item reads **Open Drum
Editor**, and the pane is titled **Drum Editor** while that track's clip is open. The track and
the clip under the insertion point (else its first clip) are selected first, so the editor opens on
that track rather than on whatever was selected before.

**Samples on a track.** Right-click an instrument track's header and choose **Load Sample…** to put
an audio file on that track (its Sampler is loaded for you), or **Open Sample Controls…** to change
its start, loop and tuning. You can also drop an audio file straight onto an instrument track or
its Sampler window.

**Scale highlighting, ramps and controller lanes.** The rows of the session's key are shaded in
the roll, and the **Key** menu in the tools row above it picks the root and **Major** or **Minor**
for the clip (it writes a key change at the clip's start). **Ramp** redraws the selected notes'
velocities as a straight line from the first selected note's velocity to the last one's, so setting
the two ends and ramping what is between them is one click. **Humanize** nudges the selected notes'
timing and velocity, a little differently each time you press it. The lane under the roll shows
velocities by default; pick **Mod (CC 1)**, **Expression (CC 11)**, **Sustain (CC 64)** or
**Volume (CC 7)** in the picker on its left to draw that controller instead. Click or drag in a
controller lane to write points on the grid, and right-click a point to take it out; a whole drag is
one undo step.

**Drum grid.** When the clip's track plays the Drum Synth, the editor shows a step grid instead of
the piano roll: one row per pad of that kit (**Kick**, **Snare**, **Clap**, **Closed Hat**, … and
**Cowbell** on the electronic kits; **Ge**, **Na**, **Tin** … on the tabla) and one column per
sixteenth of a bar, numbered along the top with the bar count where a bar starts. Click a square to
put a hit on that step, click it again to take it off, and each hit is heard as you add it through
the kit on that track. Hold the left button and drag across the steps to paint a whole run at once:
a press on an empty step fills every step the pointer crosses, a press on a filled one clears them,
and the whole drag is one undo step. The hits are ordinary MIDI notes, so the
piano roll, quantize, transpose and undo see them too, and a hit added in the grid plays at exactly
that step.

The grid **scrolls sideways**, so a clip of any length is editable: drag the scrollbar under it. **− / +** at the top left of the grid make the steps narrower or wider
(zoom), and the sound names stay in their own column while the steps move, so a row is always
named.

Quantize, transpose and real-time properties are in the **Event** menu. Standard MIDI Files import
and export from **File**.

## 8. Mix

The **Mixer** button in the sidebar floats the mixer over Studio; **Window › Mix** switches the
main window to it, and **⌘=** / `Ctrl+=` toggles Edit/Mix. Each strip has inserts, sends, I/O,
pan, fader, meter, mute, solo, record and automation mode. Drag the right edge of any strip to
make the strips wider or narrower, or set **Mixer strip width** in the **Layout** menu of the
Edit window.

**Add an effect.** Every track header has an **FX** key beside its **R I S M** keys: it reads
**Add FX** while the track is dry and **FX 2** once it carries two effects. Click it and the panel
shows what is on the track — click an effect's name to open its window, its **×** to remove it —
and the effects to add below, right there beside the header. Adding leaves the panel open so you
see it appear.

Every strip in the Mixer — Master, aux, audio, MIDI and instrument tracks — has inserts (click an
empty slot to add an effect), an **INSTRUMENT** picker on MIDI and instrument strips, and an
**EQ** section. When the strip has no EQ, click **Add EQ** to put a 7-band EQ on it; once it has
one, the curve shows and a click opens its window. Right-click the EQ to change or remove it.

You can also select a track and click **Add effect** in the sidebar (expand it in Studio), or right-click any track
header and choose **Add an Effect…**. The list says what each effect does rather than what
it is called: **Reverb**, **Plate Reverb**, **Delay**, **Chorus**, **Phaser**, **Compressor**,
**EQ**, **Saturation**, **Pitch Shifter**, **Gate**. Pick one and it drops onto the track's next free
insert and opens its window, so you can hear it and adjust it at once; the reverb arrives at a
gentle 25–30% mix, not fully wet. **Pitch Shifter** moves the whole track up or down — an
octave down and an octave up are one drag each, two octaves each way is the limit — with **Mix** to
blend the dry signal back in, so it works on a whole part as well as on a single hit. **Pitch tools.** Beside **Pitch Shifter** the list carries four
more. **Harmonizer** adds two tuned copies at intervals you choose, each with its own level;
**Octaver** adds an octave below and an octave above; **Pitch Glide** bends from one interval to
another as its **Pedal** control moves, so automating the pedal plays a dive or a rise; and
**Microshift** widens a sound with three slowly drifting voices while keeping its pitch. Each says
the latency it adds, so inserts stay lined up with each other. New beside them are **Tremolo**
(Rate, Depth, Shape and a stereo phase offset), **Auto Filter** (an LFO or the sound's own level
sweeps a resonant low, high or band pass), **Stereo Width** (0–200 %, with **Bass Mono Below** to
keep the low end centred) and **Transient Shaper** (independent Attack and Sustain for the front
and the body of every hit). **More effects…** opens the complete plugin list in a window of its own,
including installed CLAP, VST3 and Audio Unit plugins; picking one adds it to the next free slot and
closes the window. To remove or bypass an effect later, click its slot in the Mix window.

**The EQ is a curve, not a row of dials.** An **EQ** window draws the response from 20 Hz to 20 kHz
with a point for every band (**LF**, **LMF**, **MF**, **HMF**, **HF**). Drag a point to move that
band in frequency and gain, **Shift**-drag to change its width (Q), and double-click it to flatten
it; the cut filters are drawn where their frequencies sit. The sliders under the curve set the same
things. Any effect's value can be typed as well as dragged: click the value beside its slider, type
a number (or paste something like `-3.0 dB` or `1.5 kHz`) and press Enter. A whole drag is one undo
step.

- **Sends** feed busses and aux inputs; create one with **Track › New Aux Input** or the send slot.
- **Groups**: select tracks and **Track › Group** to move their faders together.
- **Automation**: pick a mode on the track header or strip (Read, Write, Touch, Latch), play, and
  move a control to write it. The line is drawn on the track in automation view. Right-click a
  segment of that line and choose **Automation Curve › Exponential** or **Logarithmic** (each with
  a strength of 1-8, where 1 is a straight line) to hold the value back before it rushes to the
  next breakpoint or rush it and then settle, or **Linear** to replace whatever lies between two
  breakpoints with the straight line. Re-applying a shape to an already curved segment reshapes the
  whole curve, not just the part under the pointer. A shape is written as breakpoints along the
  curve, so any of them can still be dragged, and the whole segment is one undo step.

## 9. Appearance

**Setup › Preferences… › Display › UI Theme** (or `ui.theme` from the command line) chooses the
palette. The setting applies to the whole app at once:

| Theme | Look |
|---|---|
| **FL Studio** (default) | Dark blue-grey panels with orange highlights, a dark playlist grid and green on-keys, laid out like FL Studio. |
| **Bright** | White panels on a pale desk, teal accent, colourful tracks. The friendly studio. |
| **Dark** | The neutral grey studio palette. |
| **Light** | The industrial light grey studio palette. |
| **QWorkspace** | Dark slate with cyan accents. |
| **Midnight** | Deep violet with a pale-violet accent. |
| **System** | Follows the desktop's light/dark setting. |

Themes are token sets in `crates/ui-egui/src/theme.rs`; every painted surface reads them, so a
palette changes the whole interface, not just some panels. Adding one is a new `Tokens` constant
and a `Palette`/`ThemeMode` arm.

**Window › Appearance** offers the same choice as preview cards, each painted in its own palette.
Click a card, or open the window and use the arrow keys: the focused card is the theme, so the
palette can be changed without a mouse.

## 10. Shortcuts and scripts

- **Setup › Keyboard Shortcuts** lists every shortcut. **Filter shortcuts** narrows the list by
  command name, menu or key, and the window shows how many shortcuts match.
- **Window › Search** (`⌘⌃S` / `Ctrl+Alt+S`) is a command palette over every command. With an empty
  query it lists the commands you last ran from the palette, most recent first, so the handful a
  session keeps using stay one keystroke away. The arrow keys move the highlight, Enter runs it and
  Esc closes the palette.
- **Window › Keyboard Shortcuts** is also where the single-key Commands Focus set lives.
- Everything the UI does is a command: `soundcraft-cli` runs them headlessly, the control channel
  speaks JSON lines, and the MCP server exposes them to agents. See
  [control-protocol.md](control-protocol.md) and [midi-input.md](midi-input.md).

## 11. Live mode

**Live** is a stage, not a session. It plays recordings from MIDI pads: the pads are mixed in the
audio callback itself, so a hit is heard one device buffer after it arrives and the session's
tracks, transport and plugins are not involved at all. No session needs to be open.

If hits feel late, choose a smaller buffer in **Setup › Playback Engine…** (128 is a good start; go
back up if the sound crackles). The song on stage stays there when the device or buffer changes.
Bluetooth headphones add a delay of their own, often a fifth of a second, that no buffer setting can
remove: play through wired headphones or the computer's own output.

On Linux, closing the window does not stop a set. While the desktop shows a tray, closing the window,
**Quit** in the menu and its shortcut only put the window away: the pads keep playing. Click the
tray icon, or start the app again, to bring the window back. **Quit** in the tray icon's menu is
what ends the app, and it still asks about unsaved changes. Without a tray, closing quits as usual.
On Wayland desktops other than Hyprland the window is minimised instead of hidden.

- **Setlist bar** — the top of the Live screen has one strip for the whole show: pick a song or a
  kit from **Setlist**, then use **Open…**, **Save show**, **Add song**, **New kit** or **Session
  setlist…**. Live has no second column of its own; the shared sidebar is the only side column.
  **Open…** loads another show, and the show file path is shown at the end of the bar.
- **Show** — one `.dawlive` file holds the setlist: a list of **songs**. The show is saved in the
  app's `Live` folder and written back whenever you change it; **Save show** writes it again.
- **A song is its own set of pads.** Each pad is a MIDI **note** and the recording it plays, with a
  **Level** trim, a **Loop** switch and its own **Fade in** and **Fade out**. Because every song
  carries its own pads, a sound that only exists to get from one song to the next lives in that
  song, in that setlist, and nowhere else.
- **Loop / Once** on a pad's tile says whether its sound keeps playing, and a click changes it:
  **Loop** goes on until you hit the pad again, **Once** plays it through and lets it end. Changing
  it while the sound plays takes effect at once. It is the same switch as **Loop** on the pad's row.
- **Start/stop** makes any sound behave like the wind's pad: a hit starts it and the next hit fades
  it out, instead of the next hit starting it over. It is the setting for a one-shot you want to
  hold under the song — a drone, a held chord, a texture — and it is on for every **Loop** pad
  already, because a loop is played the same way. A loop can hold just the end of its sound, so a
  swell builds once and then keeps ringing: `live.pad` sets it with `loop_from`, in seconds, and
  pointing at **Loop** shows it. Choosing another sound starts its loop at the beginning again.
- **One at a time** makes pads hand over to each other: starting one fades out every other pad in
  the song that has it on, over that pad's own **Fade out**. It is for long notes that should not
  pile up, such as a run of synth notes. Pads without it play on.
- **Fade in** is how long a pad takes to reach full level after a hit, in seconds; **Fade out** is
  how long it takes to die away once it is stopped — the second hit on a **Loop** pad, the end of a
  one-shot's recording, or **Stop all**. The default 0.002 s and 0.008 s are just enough that a
  hit has no click in it; a wind wants something like 2 s each way, so it creeps in and goes away
  instead of starting and stopping dead.
- **Pads keep the order you put them in**, top to bottom: that is the order **Map pads** walks them
  in, so arrange the rows the way the controller's pads are laid out.
- **Choose a pad's sound** from your sound library (**Sounds**) or with **Choose a file…** for any
  WAV, AIFF, FLAC, MP3 or OGG on disk. **Play** auditions it. A pad you have put on stage takes
  the new recording at once, from the very next hit; the song keeps its level and its fades, and a
  pad that is sounding right now is left alone until it is played again.
- **Controller** — the song remembers the controller it was built on, by name. Notes are mapped by
  note, so any controller plays the pads while the named one is unplugged: build the show at home,
  plug the pad in at the venue, and it answers the same notes.
- **Your pads, by number** — the tiles above the rows are the controller's own pads, numbered, with
  what each one plays in this song. Hit a pad while the song is live and its tile is outlined and
  named (**You hit pad 4: …**). Click a tile to hear it, or an empty one to choose its sound.
  Drag a tile onto another pad to move its sound there; if that pad has a sound, the two trade places.
  Drop it on the trash can beside the last tile to take it off its pad. The recording stays on disk,
  and clicking the trash can puts the last sound back.
  Press **Number pads** once to set them up: hit the pads in order starting with pad 1, then press
  **Done**. Sounds stay with the pad's number.
- **Device** — the controller in use, saved by name in the `Live` folder (`devices.json`) and shared
  by every show. It remembers every note each pad sends, because some controllers change them with
  the preset chosen on them. When a pad sends a note the device does not know, the screen asks
  **Which pad did you hit?**: press its number once and it is remembered. The menu holds your other
  devices, **Add a device…** and **Remove this device** (once it has no kits).
- **My kits** — under the setlist, sets of sounds of your own for that device. **New kit** starts
  with empty pads; click a pad to choose its sound from a file, from any song or kit, or from the
  sound library. A kit plays and is edited like a song, and saves itself. **Save as kit** copies the
  song in front, **Add to setlist** copies a kit into the show, and **Delete kit** asks twice.
- **No.** — the first column of each row: choose which numbered pad plays that sound. If another
  sound is already there, the two trade places. A dash means the row's note is not a numbered pad.
- **Learn** — the quick way to map a pad: arm it with **Learn**, hit the pad on the controller, and
  the note that arrives is written on that pad. **Learn** puts the song on stage first, because
  that is where the player listens, so you are mapping by playing rather than by looking up note
  numbers. The **last note** readout shows what came in either way.
- **Map pads** — the whole set in one press: it arms the first row, and each note that arrives goes
  on the next row down, so hitting the controller's pads left to right maps them top to bottom.
  The counter beside **Pads** shows which row is listening. **Stop mapping** keeps what was
  already written; the last pad takes the set live again, so mapping never cuts off what is
  sounding in between. Use it after a bank change or a transpose, which move every pad to another
  note at once.
- **Add wind loop** puts one long, synthesised wind on the next free note, already looping, already
  set to start and stop on a hit, and already fading in over three and a half seconds and out over four
  and a half. It is made to sit
  under a song rather than to be listened to on its own: a low body with a wide band of moving air
  over it and only a little of the top kept, so it gusts and swells like a storm heard from a
  window rather than whistling — nothing in it rings at a pitch. Under it, quietly, is a whoosh of
  its own: wind right at the ear, fluttering like broken-up air, crossing from the right ear to the
  left and back over the loop. Hit that pad once and the storm rises under the song until you hit
  it again, when it dies away instead of stopping dead. Those seconds are the pad's own **Fade in**
  and **Fade out**: change them and the same pad creeps in over four seconds, or over a quarter of
  one. The recording is made once and then kept; when the built-in wind itself changes, an older one
  is remade on the next launch, so a show built on it hears the new storm.
- **Wind variations** — four more recordings are made in the same `Live` folder, to compare by ear:
  **Calmer** (darker, further away and quieter), **Deeper** (more weight low down), **More air**
  (the same weight with more of the cold moving over it) and **Snowstorm** (bigger and closer than
  the wind, with the air wide open instead of banded, longer gusts, and far more whoosh moving round
  the ears). Press one and it plays over the output on
  its own for eighteen seconds — the pads, their sounds and the show are not touched, and `wind.wav`
  is never overwritten. Each carries a quiet whoosh of its own that crosses from the right ear to
  the left, so the storm moves instead of sitting in the middle; **Snowstorm**'s is the big one, and
  the **Snowstorm** recording is normalised slightly hotter so it sits beside the wind at the same
  level. The files are `wind-calm.wav`,
  `wind-deep.wav`, `wind-air.wav` and `wind-snowstorm.wav`, so any of them can also be given to a pad with **Choose a
  file…** when one of them is the one you want on stage. The same four are also put on the first
  four pads of a song of their own, **Wind tests**, in the setlist: select it and
  hit those four pads to compare them on the controller. Your own song is left exactly as it is.
- **The pads are live whenever the Live screen is open**: the selected song has the output, and
  there is nothing to switch on. **Stop all** releases everything. Leaving **Live**, or opening the
  **Session setlist…**, hands the output back to the session. The **last note** readout shows what the player
  heard last, so you can see a pad arrive before you trust the mapping.
- **Song output** sets the song's level and two tone bands, **Low** and **High**, shelving around
  700 Hz for a boomy or a dull room. **Dynamics** is on for every song to begin with: soft hits
  play softer. Turn it off and every hit in that song plays at full volume, except
  the faintest, which come from a neighbouring pad shaking this one.
- **Session setlist…** opens the older setlist of session files (`.dawshow`) — songs that open a
  whole session, with its tempo and mutes — from the same Live screen.

## 12. Collaborate with friends

One person hosts the session on their own computer and friends join with a code. There is no
account, no server to pay for and no port forwarding: the hosts connect directly when the network
allows it, and fall back to a public relay when it does not.

- **Host**: click **Collaborate** in the sidebar and then **Host Session**. The window shows a join
  code (it starts with `SC1:`). Copy it and send it to your friends any way you like.
- **Join**: click **Collaborate**, paste the code into **Join code**, type your name and click
  **Join Session**. Your app loads the host's session (including its audio files, downloaded into
  your app's `Collab` folder) and shows the people in the session.
- **Work together**: everyone can edit at the same time. Your edits show on screen at once and
  reach the host, who sends the updated session to everyone. Two people editing different tracks
  keep each other's work; if two people change the same value, the last change wins. Each guest
  keeps their own zoom and selection, so moving around does not pull the other person's view.
- **Hear the song**: while the host plays the transport (anyone in the session can start or stop
  it), the host's live mix is sent to every guest and played on their speakers. The guest's local
  player is silenced during the session so the same audio is not heard twice.
- **Hear one track**: the host selects the tracks to stream and presses **Solo my selected tracks
  for everyone** in the Collaboration window. Everyone then hears only those tracks; press **Stop
  soloing my tracks** to bring the rest back. A guest can select any track to edit or play it
  locally while listening to the stream.
- **Mute the session audio**: a guest can tick **Mute the session audio (hear only my own
  playback)** in the Collaboration window to stop hearing the host's stream and work on their own
  playback instead. Untick it to hear the host's mix again. The other person's edits still arrive
  while it is muted.
- **Chat**: the **Chat** box in the same window sends short messages to everyone. The join code
  is also shown in the window while you host.
- **Saving and ending the session**: closing a session opens a pop-up. Click **Save this session**
  to keep it for later, or **End Session** / **Leave without saving** to discard it; **Cancel**
  stays in the session.
  - On the host, **Save this session** stores a copy of the song and the room's access in the
    app's `Collab` folder. The host's **End Session** without saving deletes that saved room: guests
    are disconnected and the join code stops working, so nobody can join that session again. The
    song open on the host's computer is not deleted; only the shared access is gone.
  - On the host, a saved session stays reachable with the same join code while the host computer
    is on. If the host goes offline, guests lose the connection; when SoundCraft starts again the
    saved room resumes automatically, loads the saved song and hosts with the same room identity,
    so guests can reconnect with the same code. A normal **Quit** while hosting also asks to save
    the session first. Demo and file launches do not replace the opened song with a saved room.
  - On a guest, **Save this session** saves a local copy of the song first and then disconnects;
    **Leave without saving** disconnects at once. The host's session stays available for others.
  - **Chat is always deleted**: chat messages are never saved with a session and are cleared on
    every way out of a session, whether you save or not.
- **Scripting**: the same actions are commands: `collab.host`, `collab.join` (`{"code": "SC1:…"}`),
  `collab.leave` (on the host `{"save": true}` saves the room before ending; the default or
  `{"save": false}` deletes the saved room and revokes the code), `collab.status` (`{"role", "code",
  "host", "peers", "status", "audio", "chat"}`), `collab.chat` (`{"text": "…"}`) and
  `collab.audio` (`{"muted": true}` mutes the host stream on a guest; `false` turns it back on). The
  collaboration window is `window.collaboration`. Programmatic `collab.leave` and `app.quit` do not
  open dialogs.

Guests can edit tracks, clips, MIDI, events, automation, markers, the mixer and the transport, but
they cannot run the host's session, file or app commands (saving, opening, quitting and so on).
Collaboration needs the desktop app; the web build cannot host or join.

## 13. Files and logs

Sessions are single files (or bundles with media). Settings, autosaves, presets and logs live in
the platform settings directory; **Help › About** shows the version. When something goes wrong,
the log file named in the README's *Logs* section is what to attach to a report.

## 14. Known limits

- MIDI input has been exercised on Linux, and on Windows with a Donner DMK-25 Pro; on macOS it
  builds and is wired the same way but has not been tried with a device in this repository's test
  runs.
- On Windows 11 25H2 and later, the newer Windows MIDI Services stack can list a controller's ports
  while delivering nothing from them, so every pad stays silent. Unplug the controller and plug it
  back in, then hit a pad: the notes arrive again. If a re-plug does not help, reboot with the
  controller connected. **Live**'s header shows the last note number received, which tells the two
  cases apart (a number that never changes means nothing is arriving).
- There is no MIDI input on FreeBSD or the web build.
- Builds are unsigned.
- A guest cannot yet bring a new audio file from their own computer into the host's session;
  audio already in the session (including takes recorded on the host) is shared and heard.
- Live pads play a whole recording once (or loop, for the wind): a pad released early still rings
  out, which is what a drum sample wants but a sustained pad would not. Live maps notes only, not
  control changes, and its pads have a level and the song's two tone bands rather than their own
  EQ.
- The built-in keyboard sounds and drum kits are synthesised presets, not samples. The tabla kit
  is synthesised strokes too, not the recorded Tabla collection in the roadmap. The Sampler plays
  one file across the whole range.
- Downloaded drums reach the step grid through **Sounds › New drum kit**, which packs the pack's
twelve pads into one sample: per-pad tuning, level and choke are not there yet (the pad start
sliders are). A downloaded pitched sound is one recording stretched across the keys, not a
  multi-sampled instrument with a zone per range.
