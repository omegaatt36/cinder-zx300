// dsd_native.h — what Settings ▸ Play DSD natively sends to Sony's sound service, and when.
//
// Two of the service's settings decide it (analysis/RE_walkmanone_tunings.md section 10):
//   builtin_dsd_process_mode   1 = native, 2 = convert. For every built-in jack.
//   se_hp_dsd_native_enabled   the 3.5 mm jack needs this one as well.
//
// The mode is not always 2 when the service starts. An NW-A50 fixes it there. A ZX300 loads a stored
// setting instead: one with Walkman One read 1 (2026-12-28), and Sony's player sent DSD_U8 to its
// 4.4 mm jack. So "off" has to give back the mode this player started with. Sending 2 there would
// convert DSD on the 4.4 mm jack until the next restart, which Sony's own player would not have done.
// The 3.5 mm jack converts either way, because its own setting goes back to 0.
//
// `start` is read just before the first send. After a crash it can be Cinder's own 1 from before; on
// an A50 that still converts, because the only jack there needs the second setting too (measured,
// DEVICE_CHECKLIST 44.3).
#pragma once

struct CinderDsdNative {
    int sent = -1;    // the switch as last sent, -1 = nothing sent since this process started
    int start = -1;   // the mode the service had before the first send, -1 = not read

    // Is there anything to send? Nothing goes out until the switch has been on once.
    bool due(int want) const { return want != sent && !(sent < 0 && !want); }
    // Is the starting mode still to be read? Only before the first send: after it, the answer is ours.
    bool ask_start() const { return sent < 0; }
    // The mode to send. An unread or odd starting value counts as an A50's: convert.
    int mode(int want) const { return want || start == 1 ? 1 : 2; }
};
