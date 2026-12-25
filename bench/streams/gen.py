"""Five million 42-byte rows in target/data.csv."""
from pathlib import Path

data = Path(__file__).resolve().parents[2] / "target/data.csv"


def generate():
    data.parent.mkdir(exist_ok=True)
    names = ["alice", "brian", "carol", "david", "elena"]
    block = "".join(
        f"{i:08},{names[i % 5]},{i * 37 % 1000:03},2026-12-25T12:00:00Z  \n"
        for i in range(10000)
    ).encode()
    assert len(block) == 420000
    with data.open("wb") as output:
        for _ in range(500):
            output.write(block)


if __name__ == "__main__":
    generate()
