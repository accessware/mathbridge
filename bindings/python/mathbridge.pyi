"""Translation between math notations: Nemeth braille, UEB, LaTeX, AsciiMath,
UnicodeMath, MathML, and Office Math, that keeps working on unfinished input.

Offsets are counted as Python counts the characters of a str."""

import sys
from enum import Enum
from typing import Optional

if sys.version_info >= (3, 11):
	from enum import StrEnum
else:
	class StrEnum(str, Enum): ...

class Notation(StrEnum):
	"""A notation. Each is also a str: Notation.LATEX == "latex"."""

	LATEX = "latex"
	MATHML = "mathml"
	NEMETH = "nemeth"
	UEB = "ueb"
	ASCIIMATH = "asciimath"
	OMML = "omml"
	UNICODEMATH = "unicodemath"

class ProblemKind(StrEnum):
	"""The four kinds of problem. Each is also a str."""

	INCOMPLETE = "incomplete"
	AMBIGUOUS = "ambiguous"
	UNSUPPORTED = "unsupported"
	MALFORMED = "malformed"

class Change(StrEnum):
	"""What an edit to one text did to the other. Each is also a str."""

	NONE = "none"
	MERGED = "merged"
	REWRITTEN = "rewritten"

NOTATIONS: tuple[Notation, ...]

class MathBridgeError(ValueError):
	"""An unknown notation or side, or an offset outside the text. Bad math is
	never an error: it is reported in the problems of the result."""

class Problem:
	"""One problem that was found in reading or writing."""

	@property
	def kind(self) -> ProblemKind: ...
	code: str
	message: str
	start: Optional[int]
	end: Optional[int]
	alternatives: list[str]

class Translation:
	"""A translation of one text, with the problems found and a map between
	positions in the two texts."""

	@property
	def text(self) -> str: ...
	@property
	def source(self) -> str: ...
	@property
	def problems(self) -> list[Problem]: ...
	@property
	def is_clean(self) -> bool: ...
	def to_target(self, offset: int, after: bool = False) -> int: ...
	def to_source(self, offset: int, after: bool = False) -> int: ...
	def target_ranges(self, start: int, end: int) -> list[tuple[int, int]]: ...
	def source_ranges(self, start: int, end: int) -> list[tuple[int, int]]: ...

def translate(
	text: str,
	from_notation: str,
	to_notation: str,
	*,
	ascii_braille: bool = False,
	close_unfinished: Optional[bool] = None,
	ueb_grade1: bool = False,
	omit_namespaces: bool = False,
	leave_out_tables: bool = False,
) -> Translation: ...

class Editor:
	"""Two texts of one expression, kept in step. A side is named "first" or
	"second", or by its notation when the two notations differ."""

	def __init__(
		self,
		first: str,
		second: str,
		*,
		ascii_braille: bool = False,
		close_unfinished: Optional[bool] = None,
		ueb_grade1: bool = False,
		omit_namespaces: bool = False,
		leave_out_tables: bool = False,
	) -> None: ...
	@property
	def notations(self) -> tuple[Notation, Notation]: ...
	def set_notation(self, side: str, notation: str) -> None: ...
	def text(self, side: str) -> str: ...
	def set_text(self, side: str, text: str) -> Change: ...
	def replace(self, side: str, start: int, end: int, text: str) -> Change: ...
	def restore(self, first: str, second: str) -> Change: ...
	def problems(self, side: str) -> list[Problem]: ...
	def locate(self, side: str, offset: int) -> int: ...
	def render(self, side: str, notation: str) -> str: ...
