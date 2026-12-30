# mathbridge

Python bindings of [mathbridge](https://github.com/accessware/mathbridge): translation between Nemeth braille, UEB, LaTeX, AsciiMath, UnicodeMath, MathML, and Office Math, that keeps working on unfinished input.

```text
pip install mathbridge-py
```

The package is `mathbridge-py`, and the module it installs is `mathbridge`:

```python
import mathbridge

from mathbridge import Notation

t = mathbridge.translate(r"\frac{1}{2}", Notation.LATEX, Notation.NEMETH)
t.text        # '⠹⠂⠌⠆⠼'
t.is_clean    # True
t.target_ranges(5, 8)   # [(1, 2)]: what is selected in the LaTeX, {1}, is the 1 in the braille

t = mathbridge.translate("⠹⠂⠌", "nemeth", "latex")
t.text        # '\\frac{1}{}'
t.problems    # [<Problem incomplete missing_denominator at 3..3: ...>]

# Two texts of one expression, kept in step.
editor = mathbridge.Editor("nemeth", "latex")
editor.set_text("latex", r"\frac{1}{2}")
editor.replace("nemeth", 1, 2, "⠒")   # the numerator
editor.text("latex")                  # '\\frac{3}{2}'
editor.set_notation("nemeth", "ueb")  # the braille, written anew in UEB
```

`Notation`, `ProblemKind`, and `Change` are `StrEnum`s (before Python 3.11, enums of `str` that work the same), so a plain string such as `"latex"` does as well as `Notation.LATEX`. Offsets are counted as Python counts the characters of a `str`. Bad math is never an exception: it is reported in `problems`. `MathBridgeError`, a `ValueError`, is raised only for an unknown notation or side, or an offset outside the text.

One build works with every Python from 3.9 on, including the one NVDA brings.

## Building

With [maturin](https://www.maturin.rs/):

```text
maturin build --release
pip install target/wheels/mathbridge_py-*.whl
python -m unittest discover -s tests
```
