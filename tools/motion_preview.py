"""Export a silent reference clip from Luma's own diagnostic renderer.

Run with Python 3 and FFmpeg (libx264). Neither tool is used by Luma itself.
Two passes across the dock, one opening at normal speed and a 4x replay.
The timestamps sample motion curves. They are not frame-rate measurements.
"""
import argparse
from pathlib import Path
import subprocess
import tempfile

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--wine", help="Wine loader for cross-testing")
    args = parser.parse_args()
    render = ([args.wine] if args.wine else []) + [str(args.binary.resolve())]
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        def sample(t, pointer=None):
            name = f"motion-{t:04d}.png" if pointer is None else f"dock-{pointer:04d}.png"
            params = [f"ms={t}", "dock", "prism"]
            if pointer is not None:
                params.extend([f"hover={pointer}", "zoom=0.46"])
            if not (root / name).is_file():
                subprocess.run([*render, "--render", "motion", name, *params],
                               cwd=work, check=True, timeout=60)
                print(name, flush=True)
            return (root / name).read_bytes()

        idle = sample(1100)
        opened = sample(300)
        rise = [sample(round(i*1000/60)) for i in range(16)]
        fall = [sample(900+round(i*1000/60)) for i in range(10)]
        if len(set(rise)) < 12 or len(set(fall)) < 8:
            raise RuntimeError("Too many duplicate frames")
        from math import cos, pi
        # The path eases in/out and sweeps across the entire applications area.
        scan = [sample(1100, round(165-280*cos(pi*i/60))) for i in range(61)]
        if len(set(scan)) < 22:
            raise RuntimeError("The diagnostic dock did not respond")
        frames = [idle]*12 + scan + scan[-2::-1] + [idle]*11
        for factor in (1, 4):
            frames.extend([idle] * 12)
            frames.extend(image for image in rise for _ in range(factor))
            frames.extend([opened] * 25)
            frames.extend(image for image in fall for _ in range(factor))
        frames.extend([idle]*12)
        with subprocess.Popen(["ffmpeg", "-hide_banner", "-loglevel", "error", "-n",
                        "-f", "image2pipe", "-vcodec", "png", "-framerate", "60", "-i", "-",
                        "-an", "-c:v", "libx264", "-threads", "3", "-pix_fmt", "yuv420p",
                        "-crf", "15", "-movflags", "+faststart", str(args.output.resolve())],
                       stdin=subprocess.PIPE) as encoder:
            for image in frames:
                encoder.stdin.write(image)
            encoder.stdin.close()
            if encoder.wait() != 0:
                raise RuntimeError("FFmpeg failed")
        print(f"Encoded {len(frames)} frames at 60 fps")

if __name__ == "__main__":
    main()
