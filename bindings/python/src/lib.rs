//! Translation between math notations: Nemeth braille, UEB, LaTeX, AsciiMath, UnicodeMath, MathML, and Office Math.
//!
//! Offsets are counted as Python counts the characters of a `str`.

use std::ops::Range;

use mathbridge_api::{self as api, OffsetUnit, Settings, Side};
use pyo3::{
	create_exception,
	exceptions::{PyOverflowError, PyValueError},
	prelude::*,
	sync::PyOnceLock,
	types::{PyDict, PyString, PyTuple},
};

create_exception!(
	mathbridge,
	MathBridgeError,
	PyValueError,
	"An unknown notation or side, or an offset outside the text. Bad math is never an error: it is \
	 reported in the problems of the result."
);

fn error(e: api::Error) -> PyErr {
	MathBridgeError::new_err(e.to_string())
}

/// The notation called `name`, or the error that none is.
fn notation(name: &str) -> PyResult<api::Notation> {
	api::notation(name).map_err(error)
}

/// An offset that was given. Any other `int`, one below zero or too large to count with, is no place in a text, and is the error that such an offset is, not an OverflowError.
struct Offset(usize);

impl<'py> FromPyObject<'_, 'py> for Offset {
	type Error = PyErr;

	fn extract(given: Borrowed<'_, 'py, PyAny>) -> PyResult<Offset> {
		given.extract::<usize>().map(Offset).map_err(|e| {
			if e.is_instance_of::<PyOverflowError>(given.py()) {
				MathBridgeError::new_err(format!("offset {} is outside the text", given.as_any()))
			} else {
				e
			}
		})
	}
}

/// Python counts characters.
const UNIT: OffsetUnit = OffsetUnit::Scalar;

/// The enums of fixed names, made when the module is loaded. Each member is also a `str`, so a plain string can be given wherever one is taken.
static NOTATION: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static PROBLEM_KIND: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
static CHANGE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// A `StrEnum` from Python 3.11 on, and before that an `Enum` of `str` that prints as one.
fn str_enum<'py>(py: Python<'py>, name: &str, doc: &str, values: &[&str]) -> PyResult<Bound<'py, PyAny>> {
	let module = py.import("enum")?;
	let members: Vec<(String, &str)> = values.iter().map(|&v| (v.to_ascii_uppercase(), v)).collect();
	let options = PyDict::new(py);
	options.set_item("module", "mathbridge")?;
	let class = match module.getattr("StrEnum") {
		Ok(str_enum) => str_enum.call((name, members), Some(&options))?,
		Err(_) => {
			let str_type = py.get_type::<PyString>();
			options.set_item("type", &str_type)?;
			let class = module.getattr("Enum")?.call((name, members), Some(&options))?;
			class.setattr("__str__", str_type.getattr("__str__")?)?;
			class.setattr("__format__", str_type.getattr("__format__")?)?;
			class
		}
	};
	class.setattr("__doc__", doc)?;
	Ok(class)
}

/// The member of an enum with this value.
fn member(py: Python<'_>, class: &PyOnceLock<Py<PyAny>>, value: &str) -> PyResult<Py<PyAny>> {
	match class.get(py) {
		Some(class) => Ok(class.bind(py).call1((value,))?.unbind()),
		None => Ok(PyString::new(py, value).into_any().unbind()),
	}
}

/// One problem that was found in reading or writing.
#[pyclass(frozen, module = "mathbridge")]
struct Problem {
	kind: &'static str,
	/// What exactly, such as "missing_denominator". Codes may be added.
	#[pyo3(get)]
	code: String,
	/// A sentence for people. The wording may change; match on code.
	#[pyo3(get)]
	message: String,
	/// Where it begins in the text that was read, or None.
	#[pyo3(get)]
	start: Option<usize>,
	/// Where it ends, or None.
	#[pyo3(get)]
	end: Option<usize>,
	/// For an ambiguous reading, the readings that were not chosen.
	#[pyo3(get)]
	alternatives: Vec<String>,
}

#[pymethods]
impl Problem {
	/// A ProblemKind: incomplete, ambiguous, unsupported, or malformed.
	#[getter]
	fn kind(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
		member(py, &PROBLEM_KIND, self.kind)
	}

	fn __repr__(&self) -> String {
		let at = match (self.start, self.end) {
			(Some(start), Some(end)) => format!(" at {start}..{end}"),
			_ => String::new(),
		};
		format!("<Problem {} {}{at}: {:?}>", self.kind, self.code, self.message)
	}
}

fn problems(found: Vec<api::Problem>) -> Vec<Problem> {
	found
		.into_iter()
		.map(|p| Problem {
			kind: p.class.name(),
			code: p.code,
			message: p.message,
			start: p.start,
			end: p.end,
			alternatives: p.alternatives,
		})
		.collect()
}

fn pairs(ranges: Vec<Range<usize>>) -> Vec<(usize, usize)> {
	ranges.into_iter().map(|range| (range.start, range.end)).collect()
}

/// A translation of one text, with the problems found and a map between positions in the two texts.
#[pyclass(frozen, module = "mathbridge")]
struct Translation {
	inner: api::Translation,
}

#[pymethods]
impl Translation {
	/// The text that was written.
	#[getter]
	fn text(&self) -> &str {
		self.inner.text()
	}

	/// The text that was read.
	#[getter]
	fn source(&self) -> &str {
		self.inner.source()
	}

	/// What was found in reading the source, then what could not be written. All of the positions are in the source.
	#[getter]
	fn problems(&self) -> Vec<Problem> {
		problems(self.inner.problems())
	}

	/// True if nothing was found: the only case in which the translation can be taken at face value.
	#[getter]
	fn is_clean(&self) -> bool {
		self.inner.is_clean()
	}

	/// Where a position in the source is in the text that was written. With after=True, a position between two things goes with the one after it.
	#[pyo3(signature = (offset, after = false))]
	fn to_target(&self, offset: Offset, after: bool) -> PyResult<usize> {
		self.inner.to_target(offset.0, after).map_err(error)
	}

	/// Where a position in the text that was written is in the source.
	#[pyo3(signature = (offset, after = false))]
	fn to_source(&self, offset: Offset, after: bool) -> PyResult<usize> {
		self.inner.to_source(offset.0, after).map_err(error)
	}

	/// The parts of the text that was written that source[start:end] is, each as (start, end), as to show what is selected in one in the other. There can be several, or none. They are in order and apart.
	fn target_ranges(&self, start: Offset, end: Offset) -> PyResult<Vec<(usize, usize)>> {
		self.inner.target_ranges(start.0, end.0).map(pairs).map_err(error)
	}

	/// The parts of the source that text[start:end] is, each as (start, end).
	fn source_ranges(&self, start: Offset, end: Offset) -> PyResult<Vec<(usize, usize)>> {
		self.inner.source_ranges(start.0, end.0).map(pairs).map_err(error)
	}

	fn __str__(&self) -> &str {
		self.inner.text()
	}

	fn __repr__(&self) -> String {
		format!("<Translation {:?}, {} problems>", self.inner.text(), self.inner.problems().len())
	}
}

/// Translates text from one notation to another.
///
/// The notations are named as in NOTATIONS. Braille that is read may be Unicode braille or Braille ASCII; ascii_braille=True writes Braille ASCII. close_unfinished says whether to write the closing signs of what the input left open (None leaves it to each notation). ueb_grade1=True says that grade 1 mode is in effect around the UEB already. omit_namespaces=True leaves the namespace declaration off MathML and Office Math. leave_out_tables=True keeps braille on one line by leaving out matrices and definitions by cases, which take several, and reports them.
#[pyfunction]
#[pyo3(signature = (text, from_notation, to_notation, *, ascii_braille = false, close_unfinished = None, ueb_grade1 = false, omit_namespaces = false, leave_out_tables = false))]
// In Python the settings are keyword arguments.
#[allow(clippy::too_many_arguments)]
fn translate(
	text: &str,
	from_notation: &str,
	to_notation: &str,
	ascii_braille: bool,
	close_unfinished: Option<bool>,
	ueb_grade1: bool,
	omit_namespaces: bool,
	leave_out_tables: bool,
) -> PyResult<Translation> {
	let settings = Settings { ascii_braille, close_unfinished, ueb_grade1, omit_namespaces, leave_out_tables };
	let inner = api::translate(text, notation(from_notation)?, notation(to_notation)?, &settings, UNIT);
	Ok(Translation { inner })
}

/// Two texts of one expression, such as its braille and its LaTeX, kept in step: an edit to either is carried to the other, and changes the other only where it makes a difference.
///
/// A side is named "first" or "second", or by its notation when the two notations differ: editor.set_text("latex", r"\frac{1}{2}").
#[pyclass(module = "mathbridge")]
struct Editor {
	inner: api::Editor,
}

impl Editor {
	fn side(&self, name: &str) -> PyResult<Side> {
		self.inner.side_named(name).map_err(error)
	}
}

#[pymethods]
impl Editor {
	/// Two empty texts, in these notations. The settings are those of translate().
	#[new]
	#[pyo3(signature = (first, second, *, ascii_braille = false, close_unfinished = None, ueb_grade1 = false, omit_namespaces = false, leave_out_tables = false))]
	fn new(
		first: &str,
		second: &str,
		ascii_braille: bool,
		close_unfinished: Option<bool>,
		ueb_grade1: bool,
		omit_namespaces: bool,
		leave_out_tables: bool,
	) -> PyResult<Editor> {
		let settings = Settings { ascii_braille, close_unfinished, ueb_grade1, omit_namespaces, leave_out_tables };
		Ok(Editor { inner: api::Editor::new(notation(first)?, notation(second)?, &settings, UNIT) })
	}

	/// The notations of the two sides.
	#[getter]
	fn notations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
		let first = member(py, &NOTATION, self.inner.notation(Side::First).name())?;
		let second = member(py, &NOTATION, self.inner.notation(Side::Second).name())?;
		PyTuple::new(py, [first, second])
	}

	/// Changes the notation of a side, and writes its text anew in it, from the other. The other text stays as it is. A side that was named by its notation has the name of the new one.
	fn set_notation(&mut self, side: &str, notation: &str) -> PyResult<()> {
		let side = self.side(side)?;
		self.inner.set_notation(side, self::notation(notation)?);
		Ok(())
	}

	/// The text of a side.
	fn text(&self, side: &str) -> PyResult<String> {
		Ok(self.inner.text(self.side(side)?).to_string())
	}

	/// Replaces the text of a side, and carries the difference to the other. Returns a Change, what happened to the other: NONE, MERGED (changed only where the edit made a difference), or REWRITTEN (translated again).
	fn set_text(&mut self, py: Python<'_>, side: &str, text: &str) -> PyResult<Py<PyAny>> {
		let side = self.side(side)?;
		member(py, &CHANGE, self.inner.set_text(side, text).name())
	}

	/// Replaces text[start:end] of a side, and carries that to the other. Returns what happened to the other, as set_text() does. On error nothing changes.
	fn replace(&mut self, py: Python<'_>, side: &str, start: Offset, end: Offset, text: &str) -> PyResult<Py<PyAny>> {
		let side = self.side(side)?;
		let change = self.inner.replace(side, start.0, end.0, text).map_err(error)?;
		member(py, &CHANGE, change.name())
	}

	/// Sets both texts as they were saved. The second is kept if it still says the same as the first, and translated again if not.
	fn restore(&mut self, py: Python<'_>, first: &str, second: &str) -> PyResult<Py<PyAny>> {
		member(py, &CHANGE, self.inner.restore(first, second).name())
	}

	/// What was found in reading the text of a side, and then what could not be carried to the other. The positions are in the text of that side.
	fn problems(&self, side: &str) -> PyResult<Vec<Problem>> {
		Ok(problems(self.inner.problems(self.side(side)?)))
	}

	/// Where a cursor at offset in the text of a side belongs in the other, so that typing there does what typing here would.
	fn locate(&self, side: &str, offset: Offset) -> PyResult<usize> {
		self.inner.locate(self.side(side)?, offset.0).map_err(error)
	}

	/// The text of a side in another notation, such as "mathml" for a screen reader to speak.
	fn render(&self, side: &str, notation: &str) -> PyResult<String> {
		Ok(self.inner.render(self.side(side)?, self::notation(notation)?))
	}

	fn __repr__(&self) -> String {
		format!(
			"<Editor {} {:?}, {} {:?}>",
			self.inner.notation(Side::First).name(),
			self.inner.text(Side::First),
			self.inner.notation(Side::Second).name(),
			self.inner.text(Side::Second)
		)
	}
}

/// Translation between math notations: Nemeth braille, UEB, LaTeX, AsciiMath, UnicodeMath, MathML, and Office Math, that keeps working on unfinished input.
#[pymodule]
fn mathbridge(m: &Bound<'_, PyModule>) -> PyResult<()> {
	m.add_function(wrap_pyfunction!(translate, m)?)?;
	m.add_class::<Translation>()?;
	m.add_class::<Problem>()?;
	m.add_class::<Editor>()?;
	m.add("MathBridgeError", m.py().get_type::<MathBridgeError>())?;
	let py = m.py();
	let names = api::notation_names();
	let notation = str_enum(py, "Notation", "A notation. Each is also a str: Notation.LATEX == \"latex\".", &names)?;
	let kind = str_enum(
		py,
		"ProblemKind",
		"The four kinds of problem. Each is also a str.",
		&["incomplete", "ambiguous", "unsupported", "malformed"],
	)?;
	let change = str_enum(
		py,
		"Change",
		"What an edit to one text did to the other. Each is also a str.",
		&["none", "merged", "rewritten"],
	)?;
	m.add("Notation", &notation)?;
	m.add("ProblemKind", &kind)?;
	m.add("Change", &change)?;
	let members: Vec<Bound<'_, PyAny>> = names.iter().map(|&n| notation.call1((n,))).collect::<PyResult<_>>()?;
	m.add("NOTATIONS", PyTuple::new(py, members)?)?;
	let _ = NOTATION.set(py, notation.unbind());
	let _ = PROBLEM_KIND.set(py, kind.unbind());
	let _ = CHANGE.set(py, change.unbind());
	Ok(())
}
