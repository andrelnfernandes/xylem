"""Marks the five parts of the screen on a shot: annotate.py IN.png OUT.png

IN is tree.png, as run.sh makes it (1104x772, 120x34 cells of 9.2x22.7 px);
OUT gets a frame around each part (header, tree, file window, statistics,
footer) and its number in a round badge, as the manual's topics "What Xylem
is" and "The screen" number them. Only numbers are drawn, so one picture
serves every language. run.sh calls it after the tree shot.

Needs Pillow and SHOT_FONT_BOLD, as shot.py does."""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

COLOR, INK = "#ff4fd8", "#0c0c0c"
# Each part: its frame (left, top, right, bottom) and where its badge goes, in
# an empty place of the screen.
PARTS = [
    ((4, 2, 1100, 34), (520, 18)),  # 1 header
    ((9, 36, 838, 514), (560, 200)),  # 2 tree
    ((9, 519, 838, 690), (350, 620)),  # 3 file window
    ((842, 36, 1096, 690), (968, 610)),  # 4 statistics
    ((4, 694, 1100, 769), (1060, 716)),  # 5 footer
]


def main(src, out):
    image = Image.open(src).convert("RGB")
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype(os.environ["SHOT_FONT_BOLD"], 22)
    for number, (box, (x, y)) in enumerate(PARTS, 1):
        draw.rectangle(box, outline=COLOR, width=3)
        r = 17
        draw.ellipse((x - r, y - r, x + r, y + r), fill=COLOR, outline=INK, width=2)
        draw.text((x, y), str(number), font=font, fill=INK, anchor="mm")
    image.save(out, optimize=True)


if __name__ == "__main__":
    main(*sys.argv[1:3])
