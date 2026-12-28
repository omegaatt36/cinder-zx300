// dsdnative_selftest — what the native DSD switch sends, checked on the host (src/dsd_native.h).
#include "../src/dsd_native.h"
#include <cstdio>

static int fails = 0;
static void check(bool ok, const char* what)
{
    std::printf("  %s %s\n", ok ? "PASS" : "FAIL", what);
    if (!ok) fails++;
}

int main()
{
    std::printf("native DSD switch self-test\n");
    CinderDsdNative d;
    check(!d.due(0), "off from the start sends nothing: the player keeps its own setting");
    check(d.due(1), "on is sent");
    check(d.ask_start(), "the starting mode is read before the first send");

    d.start = 2;   // an NW-A50
    check(d.mode(1) == 1, "A50: on is native");
    check(d.mode(0) == 2, "A50: off converts, as before");

    d.start = 1;   // a ZX300 set to native
    check(d.mode(1) == 1, "ZX300: on is native");
    check(d.mode(0) == 1, "ZX300: off leaves the 4.4 mm jack native, as the player started");

    d.start = -1;   // the read failed
    check(d.mode(1) == 1, "not read: on is native");
    check(d.mode(0) == 2, "not read: off converts");
    d.start = 0;
    check(d.mode(0) == 2, "an odd value is never sent back");

    d.sent = 1;
    check(!d.due(1), "sent once, not every 2 s");
    check(d.due(0), "off after on is sent");
    check(!d.ask_start(), "after a send the mode is Cinder's own, so it is not read again");
    d.sent = 0;
    check(!d.due(0) && d.due(1), "and the switch can go on again");

    if (fails) { std::printf("%d FAILED\n", fails); return 1; }
    std::printf("all passed\n");
    return 0;
}
