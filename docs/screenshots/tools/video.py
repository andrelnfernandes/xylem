"""Puts the video together: video.py SCENES AUDIOS OUT.mp4

SCENES is the folder where SHOT_VIDEO=1 run.sh left the scenes
(~/.cache/xylem-screenshots/video), AUDIOS the folder with the narration, one
file for each part of the script (file01.m4a ... file09.m4a; a part without
its file is silent), and OUT.mp4 the video. Next to it goes OUT.srt, its
captions in English, timed by the length of each sentence.

Each part shows its scenes one after the other. The narration starts half a
second in; a part whose scenes end before the voice holds its last frame
until the voice ends. The voice of every part is brought to the same loudness.

Needs ffmpeg, Pillow, and SHOT_FONT and SHOT_FONT_BOLD as shot.py does.
The intermediate files go to OUT's folder, in build/."""
import os, re, subprocess, sys
from PIL import Image, ImageDraw, ImageFont

scenes, audios, out = sys.argv[1], sys.argv[2], sys.argv[3]
build = os.path.join(os.path.dirname(os.path.abspath(out)), "build")
os.makedirs(build, exist_ok=True)
WIDTH, HEIGHT, FPS = 1920, 1080, 30
LEAD, TAIL = 0.5, 0.8  # silence before the voice, and after it
FONT, BOLD = os.environ["SHOT_FONT"], os.environ["SHOT_FONT_BOLD"]
BG, FG, DIM, YELLOW, CYAN = "#0c0c0c", "#f2f2f2", "#767676", "#f5c542", "#61d6d6"

# The script: what each part shows, and what is said over it.
PARTS = [
    (["video-hook"],
     "Ten million lines, in one file. I filter it inside my file manager."),
    (["video-join"],
     "Meet Xylem: a file manager for the terminal. It reads your data with SQL. "
     "It opens files you don't trust, and never runs them."),
    (["video-main"],
     "Your disk is one tree, kept in memory. The keys you can use are always on screen."),
    (["video-branch"],
     "Press B: all the files of a branch, in one list. Press F: keep only the PDFs. Tag them all. "
     "Now one key can copy, move or delete them. You don't search first: you always work like this. "
     "It is the XTree way."),
    (["video-data"],
     "Open a CSV, an Excel file, Parquet or SQLite. You get a grid and a SQL filter. "
     "Xylem only reads. It says no to a DELETE. Batch turns a table into a page, a script or a database. "
     "You see a preview before it saves."),
    (["video-office", "video-program", "video-scan"],
     "Files from outside are not safe, so Xylem never runs them. An Office file shows its macros. "
     "A program shows which protections are missing. And every reader has a limit."),
    (["video-usage", "video-duplicates", "video-remote", "video-terminal"],
     "See what fills your disk. Find duplicates on Google Drive, with no download. "
     "Open a server over SSH, like a local disk. And a terminal inside: you type cd, and the tree follows."),
    (["card-thanks"],
     "It is open source, made in Rust. It is not 1.0 yet, so some keys may change."),
    (["card-install"],
     "To install: cargo install xylem-fm. Then type xy. For help, press F1."),
]


def run(*args, **kw):
    return subprocess.run(args, check=True, capture_output=True, text=True, **kw).stdout


def length(path):
    return float(run("ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path))


def frames_to_video(frames, path):
    """[(image, seconds)] as a video, the way shot.py writes one."""
    ffmpeg = subprocess.Popen(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
         "-s", f"{WIDTH}x{HEIGHT}", "-r", str(FPS), "-i", "-",
         "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", path],
        stdin=subprocess.PIPE)
    sent = elapsed = 0
    for img, seconds in frames:
        elapsed += seconds
        data = img.tobytes()
        while sent < round(elapsed * FPS):
            ffmpeg.stdin.write(data)
            sent += 1
    ffmpeg.stdin.close()
    if ffmpeg.wait():
        sys.exit(f"{path}: ffmpeg failed")


def card(lines):
    """A card: (text, size, color, bold) lines, centered; an empty text is a gap."""
    img = Image.new("RGB", (WIDTH, HEIGHT), BG)
    draw = ImageDraw.Draw(img)
    fonts = [ImageFont.truetype(BOLD if bold else FONT, size) for _, size, _, bold in lines]
    total = sum(int(size * 1.7) for _, size, _, _ in lines)
    y = (HEIGHT - total) // 2
    for (text, size, color, _), font in zip(lines, fonts):
        draw.text(((WIDTH - draw.textlength(text, font=font)) // 2, y), text, font=font, fill=color)
        y += int(size * 1.7)
    return img


def card_thanks(path, seconds):
    top = [("Xylem", 40, DIM, False), ("the XTree way", 96, YELLOW, True), ("", 40, FG, False)]
    rest = [("open source  ·  MIT  ·  written in Rust", 44, FG, False),
            ("before 1.0: some keys may still change", 44, CYAN, False)]
    blank = [("", size, color, bold) for _, size, color, bold in rest]
    half = seconds * 0.45
    frames_to_video([(card(top + blank), half), (card(top + rest), seconds - half)], path)


def card_install(path, seconds):
    """The two commands typed at a prompt, then the website."""
    font, big = ImageFont.truetype(FONT, 64), ImageFont.truetype(BOLD, 64)

    def screen(first, second, site):
        img = Image.new("RGB", (WIDTH, HEIGHT), BG)
        draw = ImageDraw.Draw(img)
        x, y = 330, 330
        for typed in (first, second):
            if typed is None:
                break
            draw.text((x, y), "$", font=font, fill=DIM)
            draw.text((x + 80, y), typed, font=big, fill=FG)
            y += 130
        if site:
            draw.text((x, y + 60), "andrelnfernandes.github.io/xylem", font=font, fill=YELLOW)
            draw.text((x, y + 170), "F1: help, anywhere", font=ImageFont.truetype(FONT, 44), fill=CYAN)
        return img

    one, two = "cargo install xylem-fm", "xy"
    frames = [(screen("", None, False), 1.2)]
    frames += [(screen(one[:i], None, False), 0.09) for i in range(1, len(one) + 1)]
    frames += [(screen(one, None, False), 1.5), (screen(one, "", False), 0.6)]
    frames += [(screen(one, two[:i], False), 0.25) for i in range(1, len(two) + 1)]
    frames += [(screen(one, two, False), 1.0)]
    used = sum(s for _, s in frames)
    frames += [(screen(one, two, True), max(2.0, seconds - used))]
    frames_to_video(frames, path)


CARDS = {"card-thanks": card_thanks, "card-install": card_install}
parts, captions, start = [], [], 0.0
for n, (clips, text) in enumerate(PARTS, 1):
    audio = os.path.join(audios, f"file{n:02d}.m4a")
    voice = length(audio) if os.path.exists(audio) else 0.0
    need = LEAD + voice + TAIL
    paths = []
    for clip in clips:
        path = os.path.join(scenes, clip + ".mp4")
        if clip in CARDS:
            path = os.path.join(build, clip + ".mp4")
            CARDS[clip](path, need)
        elif not os.path.exists(path):
            sys.exit(f"{path}: missing; make it with SHOT_VIDEO=1 run.sh {clip}")
        paths.append(path)
    shown = sum(length(p) for p in paths)
    total = max(shown, need)
    # The picture: the clips in a row, the last frame held if the voice is longer.
    inputs = [a for p in paths for a in ("-i", p)]
    chain = "".join(f"[{i}:v]" for i in range(len(paths))) + f"concat=n={len(paths)}:v=1:a=0"
    chain += f",tpad=stop_mode=clone:stop_duration={total - shown + 0.1:.3f},trim=duration={total:.3f},fps={FPS}[v]"
    # The voice: the hum below it cut, the same loudness in every part.
    if voice:
        inputs += ["-i", audio]
        chain += (f";[{len(paths)}:a]highpass=f=80,loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000,"
                  f"adelay={int(LEAD * 1000)}:all=1,apad,atrim=duration={total:.3f}[a]")
    else:
        inputs += ["-f", "lavfi", "-i", "anullsrc=r=48000:cl=mono"]
        chain += f";[{len(paths)}:a]atrim=duration={total:.3f}[a]"
    part = os.path.join(build, f"part{n:02d}.mp4")
    run("ffmpeg", "-loglevel", "error", "-y", *inputs, "-filter_complex", chain, "-map", "[v]", "-map", "[a]",
        "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-ac", "1", part)
    parts.append(part)
    # The captions: each sentence for a share of the voice as long as its text.
    sentences = re.split(r"(?<=\.)\s+", text)
    span = voice or total - LEAD
    at = start + LEAD
    for s in sentences:
        end = at + span * len(s) / sum(len(x) for x in sentences)
        captions.append((at, end, s))
        at = end
    print(f"part {n}: picture {shown:5.1f}s  voice {voice:5.1f}s  ->  {total:5.1f}s")
    start += total

listing = os.path.join(build, "parts.txt")
with open(listing, "w") as f:
    f.writelines(f"file '{p}'\n" for p in parts)
run("ffmpeg", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", listing,
    "-c", "copy", "-movflags", "+faststart", out)


def stamp(t):
    ms = round(t * 1000)
    return f"{ms // 3600000:02d}:{ms // 60000 % 60:02d}:{ms // 1000 % 60:02d},{ms % 1000:03d}"


with open(out[:-4] + ".srt", "w") as f:
    for i, (a, b, s) in enumerate(captions, 1):
        f.write(f"{i}\n{stamp(a)} --> {stamp(b)}\n{s}\n\n")
print(f"{out}: {length(out):.1f}s")
