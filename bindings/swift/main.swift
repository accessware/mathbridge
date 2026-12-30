// Tests of the Swift that UniFFI writes for mathbridge. test.sh compiles this together with it, and runs it.

import Foundation

func check(_ condition: Bool, _ message: String, line: Int = #line) {
	if !condition {
		print("line \(line): \(message)")
		exit(1)
	}
}

let half = translate(text: "\\frac{1}{2}", from: .latex, to: .nemeth)
check(half.text() == "⠹⠂⠌⠆⠼", half.text())
check(half.isClean(), "not clean")
check(try! half.toTarget(offset: Int32(half.source().utf16.count)) == Int32(half.text().utf16.count), "end of the text")

let unfinished = translate(text: "⠹⠂⠌", from: .nemeth, to: .latex)
check(unfinished.text() == "\\frac{1}{}", unfinished.text())
check(!unfinished.problems().isEmpty, "no problems")
check(unfinished.problems().allSatisfy { $0.kind == .incomplete }, "\(unfinished.problems())")
check(unfinished.problems().contains { $0.code == "missing_denominator" }, "\(unfinished.problems())")

let ascii = translate(text: "\\frac{1}{2}", from: .latex, to: .ueb, settings: Settings(asciiBraille: true))
check(ascii.text() == "#a/b", ascii.text())

// The bold x is two UTF-16 units, as Swift's utf16 view counts it.
let bold = translate(text: "𝐱+1", from: .latex, to: .nemeth)
check(bold.source().utf16.count == 4, "utf16 count")
check(try! bold.toTarget(offset: 4) == Int32(bold.text().utf16.count), "end of the bold text")
do {
	_ = try bold.toTarget(offset: 1)
	check(false, "an offset inside a character was taken")
} catch is MathBridgeError {}

// What is selected in one text can be in several places in the other.
let tagged = translate(text: "𝐱+𝐲", from: .latex, to: .mathMl)
check(try! tagged.targetRanges(start: 0, end: 5).count == 3, "three ranges")
let whole = try! tagged.sourceRanges(start: 0, end: Int32(tagged.text().utf16.count))
check(whole.count == 1 && whole[0].start == 0 && whole[0].end == 5, "\(whole)")

let editor = Editor(first: .nemeth, second: .latex)
check(editor.notation(side: .second) == .latex, "notation")
_ = editor.setText(side: .second, text: "\\frac{1}{2}")
check(editor.text(side: .first) == "⠹⠂⠌⠆⠼", editor.text(side: .first))
check(try! editor.replace(side: .first, start: 1, end: 2, text: "⠒") == .merged, "merged")
check(editor.text(side: .second) == "\\frac{3}{2}", editor.text(side: .second))
check(try! editor.locate(side: .first, offset: 2) == 7, "locate")
check(editor.render(side: .second, to: .mathMl).contains("<mfrac>"), "mathml")
do {
	_ = try editor.replace(side: .first, start: 2, end: 1, text: "")
	check(false, "a backward range was taken")
} catch is MathBridgeError {}

editor.setNotation(side: .first, notation: .ueb)
check(editor.notation(side: .first) == .ueb, "notation after a change")
check(editor.text(side: .first) == "⠼⠉⠌⠃", editor.text(side: .first))
check(editor.text(side: .second) == "\\frac{3}{2}", editor.text(side: .second))

print("All Swift checks passed.")
