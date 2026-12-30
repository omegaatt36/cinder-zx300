//! USB-DAC (`docs/PLAN_v0.5.md` feature map: USB-DAC), from the PlayIt board's `usbdac` page. The
//! gadget, UAC and the LDAC bridge are the shell's (`cinder-home/src/main.cpp`); this keeps what it
//! reports, the rows the screen shows, and answers v0.4's calls and action codes unchanged.
//!
//! While it runs the page is a readout ([`cinder_ui::dac5`]) over two lines that only say how it is
//! set; the switches are there while it is off, the one time they can change.
//!
//! The output is not a choice, as in v0.4: with headphones connected the capture is bridged to
//! them, otherwise (or with low latency loaded, which is jack only) it plays on the jack.

use cinder_ui::dac5::{Cell, Readout};
use cinder_ui::i18n::text;
use cinder_ui::parts5::Chip;
use cinder_ui::set5::{Kind, Row};
use cinder_ui::usbdac::LlStats;
use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// v0.4's `Action::UsbDacToggle`: the shell reads `cinder_get_usb_dac()` and starts or stops.
pub const ACT_TOGGLE: i32 = 18;

#[derive(Default)]
struct Live {
    on: bool,
    /// When the first sound came, for the running time.
    since: Option<Instant>,
    /// The host's stream: rate, bits, channels.
    fmt: Option<(u32, u32, u32)>,
    /// What Sony's service calls that stream: 1 PCM, 2 DSD, 3 DSD in PCM frames.
    kind: u32,
    /// llusbdac is installed, and asked for.
    ll_avail: bool,
    ll: bool,
    ll_loaded: bool,
    stats: Option<LlStats>,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);
static REV: AtomicU64 = AtomicU64::new(0);
/// Which jack has a plug in: 0 neither, 1 the 3.5 mm one, 2 the balanced one; -1 not said yet.
static JACK: AtomicI32 = AtomicI32::new(-1);

/// Bumped when something the screen shows changed.
pub fn rev() -> u64 {
    REV.load(Ordering::SeqCst)
}

/// Seconds since the first sound, for the running time: the screen repaints when it moves.
pub fn secs() -> u64 {
    with(|s| s.since.map_or(0, |t| t.elapsed().as_secs()))
}

fn with<R>(f: impl FnOnce(&mut Live) -> R) -> R {
    f(LIVE.lock().unwrap().get_or_insert_with(Live::default))
}

fn change(f: impl FnOnce(&mut Live)) {
    with(|s| {
        f(s);
        if s.on && s.since.is_none() && stream_format(s).is_some() {
            s.since = Some(Instant::now());
        }
    });
    REV.fetch_add(1, Ordering::SeqCst);
}

pub fn title() -> &'static str {
    text("USB-DAC")
}

fn set_on(s: &mut Live, on: bool) {
    s.on = on;
    if !on {
        s.fmt = None;
        s.stats = None;
        s.since = None;
    }
}

/// What a tap on a row does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Nothing,
    /// Output's options; the one tapped is 0 the jack, 1 Bluetooth.
    Output,
    /// Output while it runs: connecting or disconnecting headphones is what changes it.
    Bluetooth,
    LowLatency,
    Start,
}

/// What the screen does about a tap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    Act(i32),
    Say(&'static str),
    OpenBluetooth,
}

fn llusb(s: &Live) -> bool {
    s.ll_avail && s.ll
}

/// Bluetooth carries it: headphones are connected and low latency (jack only) is not loaded.
fn to_bt(s: &Live) -> bool {
    !crate::bt::connected().is_empty() && !llusb(s)
}

pub fn low_latency_active() -> bool {
    with(|s| s.on && s.ll_loaded)
}

fn stream_format(s: &Live) -> Option<(u32, u32, u32)> {
    if !s.ll_loaded {
        return s.fmt;
    }
    let stats = s.stats.as_ref()?;
    (stats.state == "streaming" && stats.rate > 0 && stats.bits > 0)
        .then_some((stats.rate, stats.bits, 2))
}

/// What the PC sends, or nothing while it sends nothing.
pub fn format_now() -> String {
    with(|s| stream_format(s).map(format_line).unwrap_or_default())
}

fn format_line(fmt: (u32, u32, u32)) -> String {
    format!("{}, {}", rate_words(fmt.0), bit_words(fmt.1))
}

fn rate_words(rate: u32) -> String {
    match rate {
        1_000_000.. => format!("{:.1} MHz", rate as f32 / 1e6),
        _ if rate.is_multiple_of(1000) => format!("{} {}", rate / 1000, text("kHz")),
        _ => format!("{:.1} {}", rate as f32 / 1000.0, text("kHz")),
    }
}

fn bit_words(bits: u32) -> String {
    format!("{} {}", bits, text("bit"))
}

fn clock(secs: u64) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// The module's figures. They are counted from the start of each stream. The buffer is only what
/// waits inside the player, a small part of the delay the Low latency line gives.
fn cells(l: &LlStats) -> Vec<Cell> {
    let count = |name: &str, n: u64| Cell {
        name: name.to_string(),
        value: n.to_string(),
        bad: n > 0,
    };
    let buffer = Cell {
        name: text("USB buffer").to_string(),
        value: format!("{:.1} ms", l.buffer_us as f32 / 1000.0),
        bad: false,
    };
    vec![
        buffer,
        count(text("USB errors"), l.usb_errors),
        count(text("Overruns"), l.overrun),
        count(text("Underruns"), l.underrun),
    ]
}

fn readout(s: &Live) -> Readout {
    let say = |state: &str, main: &str, under: &str| Readout {
        state: state.to_string(),
        main: main.to_string(),
        under: under.to_string(),
        ..Readout::default()
    };
    if !s.on {
        let under = text("Plays your computer’s sound");
        return say(text("Off"), text("Ready"), under);
    }
    let Some((rate, bits, _)) = stream_format(s) else {
        let under = text("Pick this player on the computer");
        return say(text("On"), text("Waiting"), under);
    };
    // llusbdac takes PCM alone. Sony's names, not translated.
    let kind = match s.kind {
        _ if s.ll_loaded => "PCM",
        1 => "PCM",
        2 => "DSD",
        3 => "DoP",
        _ => "",
    };
    Readout {
        live: true,
        kind: kind.to_string(),
        time: s
            .since
            .map_or(String::new(), |t| clock(t.elapsed().as_secs())),
        cells: match &s.stats {
            Some(l) if s.ll_loaded => cells(l),
            _ => vec![],
        },
        ..say(text("Streaming"), &rate_words(rate), &bit_words(bits))
    }
}

/// The jack that plays.
fn jack_words() -> &'static str {
    match JACK.load(Ordering::SeqCst) {
        0 => text("Nothing plugged in"),
        1 => text("3.5 mm jack"),
        2 => text("4.4 mm jack"),
        _ => text("Headphone jack"),
    }
}

/// The screen's rows, and what a tap on each does.
pub fn rows() -> (Vec<Row>, Vec<Do>) {
    with(|s| {
        let row = |label: &str, sub: &str, kind| Row {
            label: label.to_string(),
            sub: sub.to_string(),
            kind,
        };
        let mut r = vec![(row("", "", Kind::Readout(readout(s))), Do::Nothing)];
        if s.on {
            let out = match () {
                _ if llusb(s) => (Kind::Info(jack_words().to_string()), Do::Nothing),
                _ if to_bt(s) => (Kind::Nav(crate::bt::connected()), Do::Bluetooth),
                _ => (Kind::Nav(jack_words().to_string()), Do::Bluetooth),
            };
            r.push((row(text("Output"), "", out.0), out.1));
            if s.ll_avail {
                let word = if s.ll_loaded {
                    text("About 50 ms")
                } else {
                    text("Off")
                };
                let kind = Kind::Info(word.to_string());
                r.push((row(text("Low latency"), "", kind), Do::Nothing));
            }
            r.push((row(text("Stop"), "", Kind::Button(Chip::Off)), Do::Start));
            return r.into_iter().unzip();
        }
        let words = vec![
            text("Headphone jack").to_string(),
            text("Bluetooth").to_string(),
        ];
        let k = to_bt(s) as usize;
        r.push((row("", "", Kind::Pick(words, k)), Do::Output));
        if s.ll_avail {
            r.push((
                row(
                    text("Low latency"),
                    text("About 50 ms, jack only."),
                    Kind::Toggle(s.ll),
                ),
                Do::LowLatency,
            ));
        }
        r.push((row(text("Start"), "", Kind::Button(Chip::On)), Do::Start));
        r.into_iter().unzip()
    })
}

/// Do what a tap asks; `k` is the Output option tapped.
pub fn choose(d: Do, k: Option<usize>) -> Then {
    with(|s| match d {
        Do::Nothing => Then::Nothing,
        Do::Output => match k {
            Some(1) if crate::bt::connected().is_empty() => Then::OpenBluetooth,
            Some(1) if llusb(s) => Then::Say(text("Low latency plays on the headphone jack")),
            _ => Then::Nothing,
        },
        Do::Bluetooth => Then::OpenBluetooth,
        // Only on the page while it is off: it is chosen before DAC mode starts, never during it.
        Do::LowLatency => {
            s.ll = !s.ll;
            REV.fetch_add(1, Ordering::SeqCst);
            Then::Nothing
        }
        Do::Start => {
            let on = !s.on;
            set_on(s, on);
            REV.fetch_add(1, Ordering::SeqCst);
            Then::Act(ACT_TOGGLE)
        }
    })
}

#[no_mangle]
pub extern "C" fn cinder_get_usb_dac() -> libc::c_int {
    with(|s| s.on) as libc::c_int
}

/// The shell's reconcile: no action comes back, the gadget is already so.
#[no_mangle]
pub extern "C" fn cinder_set_usb_dac(on: libc::c_int) {
    change(|s| set_on(s, on != 0));
}

#[no_mangle]
pub extern "C" fn cinder_set_usb_dac_format(
    rate: libc::c_uint,
    bits: libc::c_uint,
    chans: libc::c_uint,
) {
    change(|s| s.fmt = (rate != 0).then_some((rate, bits, chans)));
}

/// What Sony's service calls the stream (`cinder.h`), beside its format.
#[no_mangle]
pub extern "C" fn cinder_set_usb_dac_kind(kind: libc::c_uint) {
    if with(|s| std::mem::replace(&mut s.kind, kind)) != kind {
        REV.fetch_add(1, Ordering::SeqCst);
    }
}

/// Which jack has a plug in (`cinder.h`).
#[no_mangle]
pub extern "C" fn cinder_set_jack(route: libc::c_int) {
    if JACK.swap(route, Ordering::SeqCst) != route {
        REV.fetch_add(1, Ordering::SeqCst);
    }
}

/// llusbdac as the shell sees it; loaded means low latency is what runs.
#[no_mangle]
pub extern "C" fn cinder_set_usb_dac_low_latency(avail: libc::c_int, loaded: libc::c_int) {
    change(|s| {
        s.ll_avail = avail != 0;
        s.ll_loaded = loaded != 0;
        s.ll |= s.ll_loaded;
    });
}

#[no_mangle]
pub extern "C" fn cinder_get_usb_dac_low_latency() -> libc::c_int {
    with(|s| llusb(s)) as libc::c_int
}

/// `/proc/llusbdac`'s line; an empty or foreign one clears it.
///
/// # Safety
/// `line` is null or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn cinder_set_usb_dac_ll_stats(line: *const c_char) {
    let line = if line.is_null() {
        String::new()
    } else {
        CStr::from_ptr(line).to_string_lossy().into_owned()
    };
    let new = LlStats::parse(&line);
    // The frames count up and the buffer breathes every second: only what the page shows is news.
    let shown = |l: &Option<LlStats>| {
        l.as_ref().map(|l| LlStats {
            frames: 0,
            buffer_us: (l.buffer_us + 50) / 100,
            ..l.clone()
        })
    };
    if with(|s| shown(&s.stats) != shown(&new)) {
        change(|s| s.stats = new);
    }
}

#[cfg(test)]
pub fn reset() {
    JACK.store(-1, Ordering::SeqCst);
    *LIVE.lock().unwrap() = None;
}
