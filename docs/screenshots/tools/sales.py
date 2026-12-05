"""Writes the big file of the demo-bigfile scene: ten million lines of sales, with
fictional customers, always the same (a fixed seed), so each recording shows the
same counts.

Usage: sales.py OUT [LINES]

Each line is customer id|name|type|amount, the amount in cents:
  767403|Aiko Lee|P2C|51569478"""
import random
import sys

FIRST = [
    "Aiko", "Amara", "Bruno", "Camila", "Chiara", "Claire", "Daichi", "Diego", "Elena",
    "Emi", "Felix", "Hana", "Ines", "Ivan", "Jonas", "Kaito", "Lena", "Leo", "Luca",
    "Maya", "Mila", "Nadia", "Nora", "Omar", "Pablo", "Priya", "Rafael", "Sara", "Tomas",
    "Yara",
]
LAST = [
    "Almeida", "Berg", "Costa", "Dubois", "Eriksen", "Ferreira", "Garcia", "Hansen",
    "Ito", "Jensen", "Kowalski", "Lee", "Moreau", "Novak", "Okafor", "Petrov", "Quinn",
    "Rossi", "Sato", "Tanaka", "Weber", "Yamada",
]
CUSTOMERS = 200
TYPES = ("P2P", "P2C", "P2M")
BATCH = 100_000


def main(out, lines):
    rng = random.Random(2026)
    names = rng.sample([f"{f} {l}" for f in FIRST for l in LAST], CUSTOMERS)
    ids = rng.sample(range(100_000, 1_000_000), CUSTOMERS)
    prefixes = [f"{i}|{n}|" for i, n in zip(ids, names)]
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        left = lines
        while left:
            n = min(BATCH, left)
            f.write("".join(
                f"{p}{t}|{rng.randint(100_000, 200_000_000)}\n"
                for p, t in zip(rng.choices(prefixes, k=n), rng.choices(TYPES, k=n))
            ))
            left -= n


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10_000_000)
