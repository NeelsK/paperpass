# PaperPass

The idea was shamlessly stolen from https://www.qwertycards.com/


Generates printable password cards. Each card maps the keys of a US
keyboard to random characters and adds a random 8-character code on the space
bar. A password is the space-bar code, then your secret, then the site's name,
with the secret and site name typed through the card (each letter replaced by
the character under it). The card holds the randomness; your secret means a
lost card alone is not enough.

## Build

```sh
cargo build --release            # with PDF output (default)
cargo build --release --no-default-features   # text and SVG only
cargo install --path .           # puts `paperpass` in ~/.cargo/bin
```

Needs Rust 1.85 or later (edition 2024).

## Use

```sh
paperpass                     # one text card in ./cards
paperpass -c 3 -f svg         # three SVG cards
paperpass -p                  # PDF (same as -f pdf)
paperpass -p --dark           # PDF, black card
paperpass -c 2 -p --label     # two PDFs, each marked with its number and date
paperpass --stdout            # print a text card to the terminal, no files
paperpass -o ~/tmp/cards -p   # choose the output folder
```

| Option | Meaning |
|---|---|
| `-c, --count N` | Number of cards (1–999, default 1) |
| `-o, --out-dir DIR` | Output folder (default `cards`, created if missing) |
| `-f, --format text\|svg\|pdf` | Output format (default `text`) |
| `-p, --pdf` | Shortcut for `--format pdf` |
| `--stdout` | Print text cards to the terminal instead of writing files |
| `-l, --layout letters\|full` | `letters`: the 26 letter keys (default). `full`: all 46 unshifted keys |
| `--dark` | Black card with white keys instead of the default white card |
| `--label` | Print the card number and date on the card (off by default) |
| `--allow-ambiguous` | Also use `l 1 I \| O 0 ' " \``, which are easy to misread on paper |
| `--force` | Overwrite existing card files |

SVG and PDF cards are A4 pages with the card's front and back side by side at
bank-card size (85.6 × 54 mm). The front has one key per letter, split
diagonally: the key's letter on the grey half, the card's character on the
white half, and the space-bar code below. The default is a white card with black
keys; `--dark` gives a black card with white keys, which uses far more ink and
shows a thin white border on direct-to-card printers. The back shows how to build a
password. Cut around both sides as one piece, fold on the dashed line and glue.
The PDF uses the built-in Courier Bold font, so no font file is needed; the SVG
asks for DejaVu Sans Mono, Menlo or Consolas.

## Security notes

- Randomness comes from the operating system (`OsRng`). Each key gets a
  distinct character; the space code is 8 characters drawn independently
  (about 51 bits from the default 84-character set).
- Card files are written readable only by you (mode 0600) and existing cards are
  never overwritten without `--force`.
- The files are secrets. Don't generate them inside a synced folder (iCloud
  Drive, Dropbox) or a git repository. `cards/` is in `.gitignore`, but a
  different `--out-dir` is not. Print, then delete the files, or use
  `--stdout`.

## Tests

```sh
cargo test
cargo test --no-default-features
cargo clippy --all-targets -- -D warnings
```
