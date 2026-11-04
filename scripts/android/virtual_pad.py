#!/usr/bin/env python3
"""Creates a virtual game controller on an Android device, with no hardware.

Android's stock `hid` command (API 23 and up; it needs `/dev/uhid`, so nothing
below that) feeds this stream to the kernel, so the pad is a real input device:
it goes through Android's own classification and key layouts. Closing the stream
unplugs it. Run a game that logs `ctx.input.controllers()`, then:

    scripts/android/virtual_pad.py tour | adb shell hid -

Run two at once for two pads. API 22 can't create devices, so there only injected
events are possible (ADR 0054). Scenarios:

    tour    buttons, hat, sticks and L2, on one pad
    gas     triggers on BRAKE/GAS
    z-stick unlisted pad, right stick on Z/RZ, triggers on RX/RY: the host must
            start wrong and correct itself about two seconds after a trigger
    rx-stick unlisted pad, right stick on RX/RY, triggers on Z/RZ
    ps4     the same axes as z-stick with a PS4's ids, so listed: right at once
    no-z    right stick on RX/RY, and no Z/RZ at all
    hold    unplugged with a button, the stick and the hat still held
    taps    hat and button taps much shorter than a frame
"""

import json
import sys
import time

# HID report descriptor pieces: 16 buttons, 8-bit axes, then a hat and padding.
BUTTONS = [0x05, 0x09, 0x19, 0x01, 0x29, 0x10, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x10, 0x81, 0x02]
HAT = [0x05, 0x01, 0x09, 0x39, 0x15, 0x00, 0x25, 0x07, 0x35, 0x00, 0x46, 0x3B, 0x01, 0x65, 0x14,
       0x75, 0x04, 0x95, 0x01, 0x81, 0x42, 0x75, 0x04, 0x95, 0x01, 0x81, 0x03]
BRAKE_GAS = [0x05, 0x02, 0x09, 0xC5, 0x09, 0xC4, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x02, 0x81, 0x02]
X, Y, Z, RX, RY, RZ = 0x30, 0x31, 0x32, 0x33, 0x34, 0x35
HAT_UP, HAT_RIGHT, HAT_DOWN, HAT_CENTER = 0, 2, 4, 8
# A kernel gamepad's buttons, by bit: which Android keys `Generic.kl` makes of them.
A, B, L2, START = 1 << 0, 1 << 1, 1 << 8, 1 << 11
PS4_IDS = (0x054C, 0x05C4)
REST = 128


def axes(usages):
    usage_items = [byte for usage in usages for byte in (0x09, usage)]
    return [0x05, 0x01, *usage_items, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x35, 0x00, 0x46, 0xFF, 0x00,
            0x75, 0x08, 0x95, len(usages), 0x81, 0x02]


def send(command):
    print(json.dumps({"id": 1, **command}), flush=True)


class Pad:
    """Registers on creation; `report` takes values for its axes by usage."""

    def __init__(self, name, usages, extra=(), triggers=(), ids=(0x1234, 0x5678)):
        self.usages = usages
        self.extra = extra
        self.triggers = set(triggers)
        pieces = [*BUTTONS, *axes(usages), *(BRAKE_GAS if extra else []), *HAT]
        descriptor = [0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, *pieces, 0xC0]
        send({"command": "register", "name": name, "vid": ids[0], "pid": ids[1], "descriptor": descriptor})
        # `hid` takes a moment to start, and Android to add the device.
        time.sleep(3.0)
        self.report()
        time.sleep(0.3)

    def report(self, buttons=0, values=None, extra=None, hat=HAT_CENTER):
        values = values or {}
        # Axes rest centered, except triggers.
        row = [values.get(usage, 0 if usage in self.triggers else REST) for usage in self.usages]
        row += list(extra or [0] * len(self.extra))
        send({"command": "report", "report": [buttons & 255, buttons >> 8, *row, hat]})

    def step(self, seconds=0.3, **report):
        self.report(**report)
        time.sleep(seconds)
        self.report()
        time.sleep(seconds)


def tour():
    pad = Pad("Virtual Pad", [X, Y, Z, RZ])
    pad.step(buttons=A)
    pad.step(buttons=B)
    pad.step(hat=HAT_UP)
    pad.step(hat=HAT_RIGHT)
    pad.step(values={X: 255})
    pad.step(values={Y: 0})
    pad.step(values={Z: 0, RZ: 255})
    pad.step(buttons=L2)
    pad.step(buttons=START)


def gas():
    pad = Pad("Virtual Brake/Gas Pad", [X, Y, Z, RZ], extra=("brake", "gas"))
    pad.step(extra=[255, 0])
    pad.step(extra=[0, 255])


def z_stick(name="Virtual Z Stick Pad", ids=(0x1234, 0x5678)):
    pad = Pad(name, [X, Y, Z, RZ, RX, RY], triggers=(RX, RY), ids=ids)
    pad.step(seconds=2.5, values={RX: 255})
    pad.step(values={Z: 0})
    pad.step(values={RY: 255})


def rx_stick():
    pad = Pad("Virtual Rx Stick Pad", [X, Y, Z, RZ, RX, RY], triggers=(Z, RZ))
    pad.step(values={RX: 255, RY: 0})
    pad.step(values={Z: 255})
    pad.step(values={RZ: 255})


def ps4():
    z_stick("Virtual PS4 Pad", PS4_IDS)


def no_z():
    pad = Pad("Virtual Rx/Ry Stick Pad", [X, Y, RX, RY])
    pad.step(values={RX: 255, RY: 0})


def hold():
    pad = Pad("Virtual Held Pad", [X, Y, Z, RZ])
    pad.report(buttons=A, values={X: 255}, hat=HAT_UP)
    time.sleep(1.0)


def taps():
    pad = Pad("Virtual Tap Pad", [X, Y, Z, RZ])
    for report in ({"hat": HAT_DOWN}, {"buttons": B}):
        for _ in range(5):
            pad.report(**report)
            pad.report()
            time.sleep(0.2)


SCENARIOS = {"tour": tour, "gas": gas, "z-stick": z_stick, "rx-stick": rx_stick, "ps4": ps4, "no-z": no_z, "hold": hold, "taps": taps}

if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in SCENARIOS:
        sys.exit(__doc__)
    SCENARIOS[sys.argv[1]]()
