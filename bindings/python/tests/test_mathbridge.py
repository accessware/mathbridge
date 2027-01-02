"""Tests of the Python module. Run them with the module installed:
python -m unittest discover -s tests
"""

import unittest

import mathbridge


class Translate(unittest.TestCase):
	def test_a_complete_expression(self):
		t = mathbridge.translate(r"\frac{1}{2}", "latex", "nemeth")
		self.assertEqual(t.text, "⠹⠂⠌⠆⠼")
		self.assertEqual(str(t), "⠹⠂⠌⠆⠼")
		self.assertEqual(t.source, r"\frac{1}{2}")
		self.assertTrue(t.is_clean)
		self.assertEqual(t.problems, [])

	def test_offsets_count_characters(self):
		t = mathbridge.translate(r"\frac{1}{2}", "latex", "nemeth")
		self.assertEqual(t.to_target(len(t.source)), len(t.text))
		self.assertEqual(t.to_source(len(t.text)), len(t.source))
		with self.assertRaises(mathbridge.MathBridgeError):
			t.to_target(len(t.source) + 1)

	def test_a_selection_can_be_in_several_places(self):
		t = mathbridge.translate("𝐱+𝐲", "latex", "mathml")
		self.assertEqual([t.text[start:end] for start, end in t.target_ranges(0, 3)], ["𝐱", "+", "𝐲"])
		self.assertEqual(t.source_ranges(0, len(t.text)), [(0, 3)])
		self.assertEqual(t.target_ranges(1, 1), [])
		for start, end in ((2, 1), (0, 4), (-1, 1)):
			with self.assertRaises(mathbridge.MathBridgeError):
				t.target_ranges(start, end)
		t = mathbridge.translate(r"\frac{1}{2}", "latex", "nemeth")
		self.assertEqual(t.target_ranges(5, 8), [(1, 2)])

	def test_an_offset_that_is_no_count_is_outside_the_text(self):
		t = mathbridge.translate("x", "latex", "nemeth")
		editor = mathbridge.Editor("nemeth", "latex")
		for offset in (-1, 2**64, -(2**64)):
			for call in (
				lambda: t.to_target(offset),
				lambda: t.to_source(offset),
				lambda: editor.locate("latex", offset),
				lambda: editor.replace("latex", offset, 0, "x"),
				lambda: editor.replace("latex", 0, offset, "x"),
			):
				with self.assertRaisesRegex(mathbridge.MathBridgeError, str(offset)):
					call()
		with self.assertRaises(TypeError):
			t.to_target("1")

	def test_unfinished_braille_reports_what_is_missing(self):
		t = mathbridge.translate("⠹⠂⠌", "nemeth", "latex")
		self.assertEqual(t.text, r"\frac{1}{}")
		self.assertFalse(t.is_clean)
		self.assertTrue(t.problems)
		for problem in t.problems:
			self.assertEqual(problem.kind, "incomplete")
			self.assertLessEqual(problem.end, 3)
			self.assertIn("incomplete", repr(problem))

	def test_settings(self):
		self.assertEqual(mathbridge.translate(r"\frac{1}{2}", "latex", "ueb", ascii_braille=True).text, "#a/b")
		self.assertNotIn("xmlns", mathbridge.translate("x", "latex", "mathml", omit_namespaces=True).text)
		matrix = r"\begin{pmatrix}1\\2\end{pmatrix}"
		self.assertEqual(mathbridge.translate(matrix, "latex", "ueb", ascii_braille=True).text, ',"<#a,">\n,"<#b,">')
		self.assertEqual(mathbridge.translate(matrix, "latex", "ueb", leave_out_tables=True).text, "")
		closed = mathbridge.translate("⠹⠂⠌⠆", "nemeth", "nemeth", close_unfinished=True)
		self.assertEqual(closed.text, "⠹⠂⠌⠆⠼")

	def test_braille_ascii_is_read(self):
		self.assertEqual(mathbridge.translate("?1/2#", "nemeth", "latex").text, r"\frac{1}{2}")

	def test_unknown_notation(self):
		with self.assertRaises(mathbridge.MathBridgeError) as caught:
			mathbridge.translate("x", "latex", "klingon")
		self.assertIn("nemeth", str(caught.exception))
		self.assertTrue(issubclass(mathbridge.MathBridgeError, ValueError))

	def test_notations(self):
		self.assertEqual(mathbridge.NOTATIONS, ("latex", "mathml", "nemeth", "ueb", "asciimath", "omml", "unicodemath"))
		self.assertEqual(mathbridge.NOTATIONS, tuple(mathbridge.Notation))


class Enums(unittest.TestCase):
	def test_members_are_strings(self):
		Notation = mathbridge.Notation
		self.assertEqual(Notation.LATEX, "latex")
		self.assertIsInstance(Notation.ASCIIMATH, str)
		self.assertEqual(str(Notation.UEB), "ueb")
		self.assertEqual(f"{Notation.OMML}", "omml")
		self.assertIs(Notation("nemeth"), Notation.NEMETH)
		self.assertTrue(repr(Notation.MATHML).startswith("<Notation.MATHML"))
		self.assertEqual(Notation.__module__, "mathbridge")

	def test_they_are_taken_and_given(self):
		Notation, Change = mathbridge.Notation, mathbridge.Change
		t = mathbridge.translate("⠹⠂⠌", Notation.NEMETH, Notation.LATEX)
		self.assertEqual(t.text, r"\frac{1}{}")
		self.assertIs(t.problems[0].kind, mathbridge.ProblemKind.INCOMPLETE)
		editor = mathbridge.Editor(Notation.NEMETH, Notation.LATEX)
		self.assertEqual(editor.notations, (Notation.NEMETH, Notation.LATEX))
		self.assertIs(editor.notations[0], Notation.NEMETH)
		self.assertIs(editor.set_text(Notation.LATEX, "x"), Change.MERGED)
		self.assertIs(editor.set_text("latex", "x"), Change.NONE)


class EditorTests(unittest.TestCase):
	def test_two_texts_in_step(self):
		editor = mathbridge.Editor("nemeth", "latex")
		self.assertEqual(editor.notations, ("nemeth", "latex"))
		self.assertEqual(editor.set_text("latex", r"\frac{1}{2}"), "merged")
		self.assertEqual(editor.text("nemeth"), "⠹⠂⠌⠆⠼")
		self.assertEqual(editor.text("first"), "⠹⠂⠌⠆⠼")
		# The numerator, in the braille.
		self.assertEqual(editor.replace("nemeth", 1, 2, "⠒"), "merged")
		self.assertEqual(editor.text("latex"), r"\frac{3}{2}")
		self.assertEqual(editor.locate("nemeth", 2), 7)
		self.assertEqual(editor.problems("nemeth"), [])
		self.assertIn("<mfrac>", editor.render("latex", "mathml"))

	def test_bad_sides_and_ranges(self):
		editor = mathbridge.Editor("ueb", "ueb")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.text("ueb")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.text("latex")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.replace("first", 2, 1, "")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.replace("first", 0, 1, "")
		self.assertEqual(editor.text("second"), "")

	def test_a_side_changes_its_notation(self):
		editor = mathbridge.Editor("nemeth", "latex")
		editor.set_text("latex", r"\dfrac{1}{2}")
		self.assertIsNone(editor.set_notation("nemeth", mathbridge.Notation.UEB))
		self.assertEqual(editor.notations, ("ueb", "latex"))
		self.assertEqual(editor.text("ueb"), "⠼⠁⠌⠃")
		self.assertEqual(editor.text("latex"), r"\dfrac{1}{2}")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.text("nemeth")
		with self.assertRaises(mathbridge.MathBridgeError):
			editor.set_notation("first", "klingon")
		self.assertEqual(editor.notations, ("ueb", "latex"))

	def test_restore(self):
		editor = mathbridge.Editor("latex", "nemeth")
		self.assertEqual(editor.restore(r"\frac{1}{2}", "⠹⠂⠌⠆⠼"), "none")
		self.assertEqual(editor.text("nemeth"), "⠹⠂⠌⠆⠼")


if __name__ == "__main__":
	unittest.main()
