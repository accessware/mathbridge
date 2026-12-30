import org.accessware.mathbridge.Change
import org.accessware.mathbridge.Editor
import org.accessware.mathbridge.MathBridgeException
import org.accessware.mathbridge.Notation
import org.accessware.mathbridge.ProblemKind
import org.accessware.mathbridge.Settings
import org.accessware.mathbridge.Side
import org.accessware.mathbridge.TextRange
import org.accessware.mathbridge.translate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class MathBridgeTest {
	@Test
	fun translatesACompleteExpression() {
		translate("\\frac{1}{2}", Notation.LATEX, Notation.NEMETH).use { t ->
			assertEquals("⠹⠂⠌⠆⠼", t.text())
			assertTrue(t.isClean())
			assertEquals(t.text().length, t.toTarget(t.source().length))
			assertEquals(t.source().length, t.toSource(t.text().length))
		}
	}

	@Test
	fun reportsWhatIsMissing() {
		translate("⠹⠂⠌", Notation.NEMETH, Notation.LATEX).use { t ->
			assertEquals("\\frac{1}{}", t.text())
			assertFalse(t.isClean())
			assertTrue(t.problems().isNotEmpty())
			assertTrue(t.problems().all { it.kind == ProblemKind.INCOMPLETE && (it.end ?: 0) <= 3 })
			assertTrue(t.problems().any { it.code == "missing_denominator" })
		}
	}

	@Test
	fun takesSettings() {
		translate("\\frac{1}{2}", Notation.LATEX, Notation.UEB, Settings(asciiBraille = true)).use {
			assertEquals("#a/b", it.text())
		}
	}

	@Test
	fun countsUtf16Units() {
		// The bold x is two UTF-16 units, as Kotlin counts it.
		translate("𝐱+1", Notation.LATEX, Notation.NEMETH).use { t ->
			assertEquals(4, t.source().length)
			assertEquals(t.text().length, t.toTarget(4))
			assertFailsWith<MathBridgeException.BadOffset> { t.toTarget(1) }
		}
	}

	@Test
	fun aSelectionCanBeInSeveralPlaces() {
		translate("𝐱+𝐲", Notation.LATEX, Notation.MATH_ML).use { t ->
			assertEquals(listOf("𝐱", "+", "𝐲"), t.targetRanges(0, 5).map { t.text().substring(it.start, it.end) })
			assertEquals(listOf(TextRange(0, 5)), t.sourceRanges(0, t.text().length))
			assertTrue(t.targetRanges(2, 2).isEmpty())
			assertFailsWith<MathBridgeException.BadRange> { t.targetRanges(3, 2) }
			assertFailsWith<MathBridgeException.BadOffset> { t.targetRanges(0, 1) }
		}
	}

	@Test
	fun anEditorKeepsTwoTextsInStep() {
		Editor(Notation.NEMETH, Notation.LATEX).use { editor ->
			assertEquals(Notation.LATEX, editor.notation(Side.SECOND))
			editor.setText(Side.SECOND, "\\frac{1}{2}")
			assertEquals("⠹⠂⠌⠆⠼", editor.text(Side.FIRST))
			// The numerator, in the braille.
			assertEquals(Change.MERGED, editor.replace(Side.FIRST, 1, 2, "⠒"))
			assertEquals("\\frac{3}{2}", editor.text(Side.SECOND))
			assertEquals(7, editor.locate(Side.FIRST, 2))
			assertTrue(editor.problems(Side.FIRST).isEmpty())
			assertTrue(editor.render(Side.SECOND, Notation.MATH_ML).contains("<mfrac>"))
			assertFailsWith<MathBridgeException.BadRange> { editor.replace(Side.FIRST, 2, 1, "") }
			assertFailsWith<MathBridgeException.BadOffset> { editor.replace(Side.FIRST, -1, 1, "") }
			assertFailsWith<MathBridgeException.BadOffset> { editor.locate(Side.FIRST, 99) }
			assertEquals("\\frac{3}{2}", editor.text(Side.SECOND))
			editor.setNotation(Side.FIRST, Notation.UEB)
			assertEquals(Notation.UEB, editor.notation(Side.FIRST))
			assertEquals("⠼⠉⠌⠃", editor.text(Side.FIRST))
			assertEquals("\\frac{3}{2}", editor.text(Side.SECOND))
		}
	}
}
