//! mathbridge for JavaScript. Offsets count UTF-16 code units, as the indices of JavaScript strings do. Bad math is never an error: it is reported in the problems. A notation, side, or offset that does not exist throws a RangeError.

use js_sys::{Array, Object, RangeError, Reflect};
use mathbridge_api::{self as api, OffsetUnit, Side};
use wasm_bindgen::prelude::*;

const UNIT: OffsetUnit = OffsetUnit::Utf16;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** A notation. The names are those of `notations()`, in any case. */
export type Notation = "latex" | "mathml" | "nemeth" | "ueb" | "asciimath" | "omml" | "unicodemath";

/** A side of an Editor: "first", "second", or the notation of one of them. */
export type SideName = "first" | "second" | Notation;

/** What an edit to one text did to the other. */
export type Change = "none" | "merged" | "rewritten";

/** How texts are written. Every field may be left out. */
export interface Settings {
	/** Write braille in North American Braille ASCII, not Unicode braille. Braille that is read may be either. */
	asciiBraille?: boolean;
	/** Whether to write the closing signs of what the input left open. Left out, the braille codes write what was typed, and LaTeX, AsciiMath, and UnicodeMath close their brackets. */
	closeUnfinished?: boolean;
	/** Whether grade 1 mode is in effect around UEB already, as in a work without contractions. */
	uebGrade1?: boolean;
	/** Leave the namespace declaration off the MathML and Office Math that are written. */
	omitNamespaces?: boolean;
	/** Keep braille on one line by leaving out matrices and definitions by cases, which take several. What is left out is in the problems. */
	leaveOutTables?: boolean;
}

/** One problem that was found in reading or writing. */
export interface Problem {
	kind: "incomplete" | "ambiguous" | "unsupported" | "malformed";
	/** What exactly, in snake case, such as "missing_denominator". Codes may be added. */
	code: string;
	/** A sentence for people. The wording may change: match on `code`. */
	message: string;
	/** Where it is, in UTF-16 code units, if it is anywhere in particular. */
	start?: number;
	end?: number;
	/** For an ambiguous reading, the readings that were not chosen, each described for people. */
	alternatives: string[];
}

/** A stretch of a text, in UTF-16 code units: `text.slice(start, end)`. */
export interface TextRange {
	start: number;
	end: number;
}
"#;

fn thrown(error: api::Error) -> JsValue {
	RangeError::new(&error.to_string()).into()
}

/// The notation called `name`, or the error that none is.
fn notation(name: &str) -> Result<api::Notation, JsValue> {
	api::notation(name).map_err(thrown)
}

fn settings(value: Option<Object>) -> Result<api::Settings, JsValue> {
	let mut settings = api::Settings::default();
	let Some(value) = value else { return Ok(settings) };
	let flag = |name: &str| -> Result<Option<bool>, JsValue> {
		let field = Reflect::get(&value, &name.into())?;
		if field.is_undefined() || field.is_null() {
			return Ok(None);
		}
		field
			.as_bool()
			.map(Some)
			.ok_or_else(|| RangeError::new(&format!("the setting {name} is not true or false")).into())
	};
	settings.ascii_braille = flag("asciiBraille")?.unwrap_or(false);
	settings.close_unfinished = flag("closeUnfinished")?;
	settings.ueb_grade1 = flag("uebGrade1")?.unwrap_or(false);
	settings.omit_namespaces = flag("omitNamespaces")?.unwrap_or(false);
	settings.leave_out_tables = flag("leaveOutTables")?.unwrap_or(false);
	Ok(settings)
}

fn problems(found: Vec<api::Problem>) -> Result<Array, JsValue> {
	let list = Array::new();
	for problem in found {
		let object = Object::new();
		let set = |key: &str, value: JsValue| Reflect::set(&object, &key.into(), &value);
		set("kind", problem.class.name().into())?;
		set("code", problem.code.into())?;
		set("message", problem.message.into())?;
		if let Some(start) = problem.start {
			set("start", start.into())?;
		}
		if let Some(end) = problem.end {
			set("end", end.into())?;
		}
		set("alternatives", problem.alternatives.into_iter().map(JsValue::from).collect::<Array>().into())?;
		list.push(&object);
	}
	Ok(list)
}

fn ranges(found: Vec<std::ops::Range<usize>>) -> Result<Array, JsValue> {
	let list = Array::new();
	for range in found {
		let object = Object::new();
		Reflect::set(&object, &"start".into(), &range.start.into())?;
		Reflect::set(&object, &"end".into(), &range.end.into())?;
		list.push(&object);
	}
	Ok(list)
}

fn offset(value: f64) -> Result<usize, JsValue> {
	if value.fract() != 0.0 || value < 0.0 || value > u32::MAX as f64 {
		return Err(RangeError::new(&format!("{value} is not an offset")).into());
	}
	Ok(value as usize)
}

/// The names of the notations, as `translate` and `Editor` take them.
#[wasm_bindgen(js_name = notations, unchecked_return_type = "Notation[]")]
pub fn notation_names() -> Array {
	api::notation_names().into_iter().map(JsValue::from).collect()
}

/// A translation of one text, with the problems found and a map between positions in the two texts.
#[wasm_bindgen]
pub struct Translation(api::Translation);

#[wasm_bindgen]
impl Translation {
	/// The text that was written.
	#[wasm_bindgen(getter)]
	pub fn text(&self) -> String {
		self.0.text().to_string()
	}

	/// The text that was read.
	#[wasm_bindgen(getter)]
	pub fn source(&self) -> String {
		self.0.source().to_string()
	}

	/// What was found in reading the source, and then what could not be written. All of the positions are in the source.
	#[wasm_bindgen(getter, unchecked_return_type = "Problem[]")]
	pub fn problems(&self) -> Result<Array, JsValue> {
		problems(self.0.problems())
	}

	/// True if nothing was found: the only case in which the translation can be taken at face value.
	#[wasm_bindgen(getter, js_name = isClean)]
	pub fn is_clean(&self) -> bool {
		self.0.is_clean()
	}

	/// Where a position in the source is in the text that was written. With `after`, a position between two things goes with the one after it.
	#[wasm_bindgen(js_name = toTarget)]
	pub fn to_target(&self, offset: f64, after: Option<bool>) -> Result<usize, JsValue> {
		self.0.to_target(self::offset(offset)?, after.unwrap_or(false)).map_err(thrown)
	}

	/// Where a position in the text that was written is in the source.
	#[wasm_bindgen(js_name = toSource)]
	pub fn to_source(&self, offset: f64, after: Option<bool>) -> Result<usize, JsValue> {
		self.0.to_source(self::offset(offset)?, after.unwrap_or(false)).map_err(thrown)
	}

	/// The parts of the text that was written that a stretch of the source is, as to show what is selected in one in the other. There can be several, or none. They are in order and apart.
	#[wasm_bindgen(js_name = targetRanges, unchecked_return_type = "TextRange[]")]
	pub fn target_ranges(&self, start: f64, end: f64) -> Result<Array, JsValue> {
		ranges(self.0.target_ranges(offset(start)?, offset(end)?).map_err(thrown)?)
	}

	/// The parts of the source that a stretch of the text that was written is.
	#[wasm_bindgen(js_name = sourceRanges, unchecked_return_type = "TextRange[]")]
	pub fn source_ranges(&self, start: f64, end: f64) -> Result<Array, JsValue> {
		ranges(self.0.source_ranges(offset(start)?, offset(end)?).map_err(thrown)?)
	}
}

/// Translates `text` from one notation to another.
#[wasm_bindgen]
pub fn translate(
	text: &str,
	#[wasm_bindgen(unchecked_param_type = "Notation")] from: &str,
	#[wasm_bindgen(unchecked_param_type = "Notation")] to: &str,
	#[wasm_bindgen(unchecked_param_type = "Settings")] settings: Option<Object>,
) -> Result<Translation, JsValue> {
	let settings = self::settings(settings)?;
	Ok(Translation(api::translate(text, notation(from)?, notation(to)?, &settings, UNIT)))
}

/// Two texts in two notations, kept saying the same thing as either is edited, each keeping its own spelling where it can.
#[wasm_bindgen]
pub struct Editor(api::Editor);

#[wasm_bindgen]
impl Editor {
	/// Two empty texts, in these notations.
	#[wasm_bindgen(constructor)]
	pub fn new(
		#[wasm_bindgen(unchecked_param_type = "Notation")] first: &str,
		#[wasm_bindgen(unchecked_param_type = "Notation")] second: &str,
		#[wasm_bindgen(unchecked_param_type = "Settings")] settings: Option<Object>,
	) -> Result<Editor, JsValue> {
		let settings = self::settings(settings)?;
		Ok(Editor(api::Editor::new(notation(first)?, notation(second)?, &settings, UNIT)))
	}

	fn side(&self, name: &str) -> Result<Side, JsValue> {
		self.0.side_named(name).map_err(thrown)
	}

	/// The notation of a side.
	#[wasm_bindgen(unchecked_return_type = "Notation")]
	pub fn notation(&self, #[wasm_bindgen(unchecked_param_type = "SideName")] side: &str) -> Result<String, JsValue> {
		Ok(self.0.notation(self.side(side)?).name().to_string())
	}

	/// Changes the notation of a side, and writes its text anew in it, from the other. The other text stays as it is. A side that was named by its notation has the name of the new one.
	#[wasm_bindgen(js_name = setNotation)]
	pub fn set_notation(
		&mut self,
		#[wasm_bindgen(unchecked_param_type = "SideName")] side: &str,
		#[wasm_bindgen(unchecked_param_type = "Notation")] to: &str,
	) -> Result<(), JsValue> {
		let side = self.side(side)?;
		self.0.set_notation(side, notation(to)?);
		Ok(())
	}

	/// The text of a side.
	pub fn text(&self, #[wasm_bindgen(unchecked_param_type = "SideName")] side: &str) -> Result<String, JsValue> {
		Ok(self.0.text(self.side(side)?).to_string())
	}

	/// Replaces the text of a side, and carries the difference to the other.
	#[wasm_bindgen(js_name = setText, unchecked_return_type = "Change")]
	pub fn set_text(
		&mut self,
		#[wasm_bindgen(unchecked_param_type = "SideName")] side: &str,
		text: &str,
	) -> Result<String, JsValue> {
		let side = self.side(side)?;
		Ok(self.0.set_text(side, text).name().to_string())
	}

	/// Replaces what is between `start` and `end` in the text of a side, and carries that to the other. If it throws, nothing changed.
	#[wasm_bindgen(unchecked_return_type = "Change")]
	pub fn replace(
		&mut self,
		#[wasm_bindgen(unchecked_param_type = "SideName")] side: &str,
		start: f64,
		end: f64,
		text: &str,
	) -> Result<String, JsValue> {
		let side = self.side(side)?;
		let change = self.0.replace(side, offset(start)?, offset(end)?, text).map_err(thrown)?;
		Ok(change.name().to_string())
	}

	/// Sets both texts as they were, as when a document is opened again. The second is kept if it still says the same as the first, and translated again if not.
	#[wasm_bindgen(unchecked_return_type = "Change")]
	pub fn restore(&mut self, first: &str, second: &str) -> String {
		self.0.restore(first, second).name().to_string()
	}

	/// What was found in reading the text of a side, and then what could not be carried to the other. All of the positions are in that text.
	#[wasm_bindgen(unchecked_return_type = "Problem[]")]
	pub fn problems(&self, #[wasm_bindgen(unchecked_param_type = "SideName")] side: &str) -> Result<Array, JsValue> {
		problems(self.0.problems(self.side(side)?))
	}

	/// Where a cursor at `offset` in the text of a side belongs in the other, so that typing there does what typing here would.
	pub fn locate(
		&self,
		#[wasm_bindgen(unchecked_param_type = "SideName")] side: &str,
		offset: f64,
	) -> Result<usize, JsValue> {
		self.0.locate(self.side(side)?, self::offset(offset)?).map_err(thrown)
	}

	/// The text of a side in another notation, such as MathML for a screen reader to speak.
	pub fn render(
		&self,
		#[wasm_bindgen(unchecked_param_type = "SideName")] side: &str,
		#[wasm_bindgen(unchecked_param_type = "Notation")] to: &str,
	) -> Result<String, JsValue> {
		Ok(self.0.render(self.side(side)?, notation(to)?))
	}
}
