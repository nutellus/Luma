"""Check the hit targets exported by Luma's offscreen renderer."""
import argparse
import json
from pathlib import Path


def inside(rect, bounds):
    x, y, w, h = rect
    left, top, width, height = bounds
    return left <= x and top <= y and x + w <= left + width + 0.01 and y + h <= top + height + 0.01


def overlap(rect, bounds):
    x, y, w, h = rect
    left, top, width, height = bounds
    return x + w > left and x < left + width and y + h > top and y < top + height


def hit(spots, x, y):
    # Later controls take precedence over a larger button underneath.
    for spot in reversed(spots):
        if inside([x, y, 0.01, 0.01], spot["at"]):
            return spot["name"]
    return None


def check(layers):
    for key in ["start", "start-all", "start-recent", "start-empty"]:
        page = layers[key]
        buttons = page["spots"][1:4]
        assert [s["name"] for s in buttons] == ["Быстрый доступ", "Все приложения", "Недавние"]
        assert all(inside(s["at"], page["at"]) for s in buttons)
        for i, button in enumerate(buttons):
            assert not any(overlap(button["at"], other["at"]) for other in buttons[i + 1:])
        print(key, "tab targets inside bounds and separate", page["at"][2:])

    assert layers["start-all"]["at"][3] > layers["start"]["at"][3]
    assert layers["bar/keyboard"]["spots"][0]["name"] == "Раскладка клавиатуры"
    assert "bar/desktop" not in layers
    print("Standard bar has layout indicator, Show desktop is opt-in")

    switch = layers["switcher"]
    spots = switch["spots"]
    assert len(spots) == 14  # Seven demo windows, including a minimized one.
    for tile, button in zip(spots[0::2], spots[1::2]):
        x, y, w, h = button["at"]
        assert button["name"] == "Закрыть окно · " + tile["name"]
        assert w >= 24 and h >= 24 and inside(button["at"], tile["at"])
        assert all(not overlap(button["at"], preview["at"]) for preview in switch["windows"])
        assert hit(spots, x + w / 2, y + h / 2) == button["name"]
        assert hit(spots, tile["at"][0] + 20, y + h / 2) == tile["name"]
        print("Alt+Tab", tile["name"], "close button independent of title and preview", int(w), int(h))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("layers", type=Path, help="layers.json created by --render layers DIR start start-empty start-all start-recent switcher bar")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Run this check without -O")
    check(json.loads(args.layers.read_text(encoding="utf-8")))
