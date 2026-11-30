// Calculator: a single-file SwiftUI prototype of the keypad design (designs/001-keypad-calculation.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Calculator.swift -o /tmp/Calculator && /tmp/Calculator
// Check the story criteria without a window:
//   /tmp/Calculator --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Calculator --render out.png --size 393x852 --appearance dark --keys '2+3*4='
//
// Built from the vault's stories, decisions and design only. `%` after + or − follows the design's *proposal*
// (a percentage of the number on the left), which is still an open question in the index.

import SwiftUI

// MARK: - Engine (no UI, so --selftest can drive it)

enum Op: String {
    case add = "+", sub = "−", mul = "×", div = "÷"
    var isLow: Bool { self == .add || self == .sub }
}

/// A completed term. A number keeps the text it was typed or computed as, so the working shows what the person saw.
enum Term { case num(Double, String), op(Op) }

enum Outcome { case value(Double), divideByZero, tooLarge }

func format(_ v: Double) -> String {
    if v == 0 { return "0" }
    var s = String(format: "%.12g", v)
    if let e = s.firstIndex(of: "e") {
        let mantissa = s[..<e]
        var exp = s[s.index(after: e)...]
        let negative = exp.hasPrefix("-")
        exp = exp.drop(while: { $0 == "+" || $0 == "-" || $0 == "0" })
        s = "\(mantissa)e\(negative ? "-" : "")\(exp)"
    }
    return s
}

func evaluate(_ terms: [Term]) -> Outcome {
    // Two passes: × ÷ first, then + −. Terms alternate number, operator, number…
    var nums: [Double] = []
    var ops: [Op] = []
    for t in terms {
        switch t {
        case .num(let n, _): nums.append(n)
        case .op(let o): ops.append(o)
        }
    }
    guard nums.count == ops.count + 1 else { return .tooLarge }
    var n2: [Double] = [nums[0]]
    var o2: [Op] = []
    for (i, o) in ops.enumerated() {
        let rhs = nums[i + 1]
        if o.isLow {
            n2.append(rhs); o2.append(o)
        } else if o == .mul {
            n2[n2.count - 1] *= rhs
        } else {
            if rhs == 0 { return .divideByZero }
            n2[n2.count - 1] /= rhs
        }
    }
    var acc = n2[0]
    for (i, o) in o2.enumerated() { acc = o == .add ? acc + n2[i + 1] : acc - n2[i + 1] }
    return acc.isFinite ? .value(acc) : .tooLarge
}

struct CalcState {
    enum Phase { case entering, result, error }
    /// The display shows 12 significant digits, so an entry is capped at 12: what is typed is what is shown.
    static let maxDigits = 12

    var terms: [Term] = []
    var entry = ""
    /// Set when the entry holds a computed value (from `%`, or a result that `±`/`%` moved into an entry) instead of
    /// typed digits. The next digit or dot replaces it, Backspace clears it, and its text may be exponent form.
    var computed: Double?
    var phase = Phase.entering
    var value = 0.0
    var message = ""
    var finishedExpression = ""

    var isEntryClear: Bool { phase == .entering && !entry.isEmpty }

    /// The number the entry stands for, or nil for none (empty, or a lone minus sign).
    var entryNumber: Double? { entry.isEmpty ? nil : (computed ?? Double(entry)) }

    var display: String {
        switch phase {
        case .error: return message
        case .result: return format(value)
        case .entering:
            if !entry.isEmpty { return entry }
            for case .num(_, let text) in terms.reversed() { return text }
            return "0"
        }
    }

    var caption: String {
        switch phase {
        case .result: return finishedExpression + " ="
        case .error: return finishedExpression
        case .entering: return text(of: terms)
        }
    }

    var pendingOp: Op? {
        if phase == .entering, entry.isEmpty, case .op(let o)? = terms.last { return o }
        return nil
    }

    func text(of t: [Term]) -> String {
        t.map { term -> String in
            switch term {
            case .num(_, let text): return text
            case .op(let o): return o.rawValue
            }
        }.joined(separator: " ")
    }

    private mutating func startFresh() {
        terms = []; entry = ""; computed = nil; phase = .entering; message = ""; finishedExpression = ""
    }

    /// A result that is changed with `±` or `%` becomes a new entry, so the caption never contradicts the display.
    private mutating func moveResultIntoEntry() {
        terms = []; entry = format(value); computed = value; phase = .entering; finishedExpression = ""
    }

    mutating func digit(_ d: Character) {
        if phase != .entering { startFresh() }
        if computed != nil { entry = ""; computed = nil }
        if entry.filter({ $0.isNumber }).count >= Self.maxDigits { return }
        entry = (entry == "0" || entry.isEmpty) ? String(d) : entry + String(d)
    }

    mutating func dot() {
        if phase != .entering { startFresh() }
        if computed != nil { entry = ""; computed = nil }
        if entry.contains(".") { return }
        entry = entry.isEmpty ? "0." : entry + "."
    }

    mutating func op(_ o: Op) {
        switch phase {
        case .error: return
        case .result:
            terms = [.num(value, format(value)), .op(o)]; entry = ""; phase = .entering
        case .entering:
            if let n = entryNumber {
                terms.append(.num(n, entry)); terms.append(.op(o)); entry = ""; computed = nil
            } else if case .op? = terms.last {
                terms[terms.count - 1] = .op(o)
            } else if terms.isEmpty && entry.isEmpty && o == .sub {
                entry = "-"          // a leading minus starts a negative number
            } else if terms.isEmpty {
                terms = [.num(0, "0"), .op(o)]; entry = ""
            }
        }
    }

    mutating func equals() {
        guard phase == .entering else { return }
        var t = terms
        if let n = entryNumber { t.append(.num(n, entry)) }
        if case .op? = t.last { t.removeLast() }
        guard !t.isEmpty else { return }
        finishedExpression = text(of: t)
        switch evaluate(t) {
        case .value(let v): value = v; phase = .result; terms = []; entry = ""; computed = nil
        case .divideByZero: message = "Can’t divide by zero"; phase = .error; terms = []; entry = ""; computed = nil
        case .tooLarge: message = "The result is too large"; phase = .error; terms = []; entry = ""; computed = nil
        }
    }

    mutating func clear() {
        if isEntryClear { entry = ""; computed = nil } else { self = CalcState() }
    }

    mutating func backspace() {
        guard phase == .entering, !entry.isEmpty else { return }
        if computed != nil { entry = ""; computed = nil; return }
        entry.removeLast()
        if entry == "-" { entry = "" }
    }

    mutating func toggleSign() {
        if phase == .result { moveResultIntoEntry() }
        guard phase == .entering, let n = entryNumber, n != 0 else { return }
        if computed != nil {
            computed = -n; entry = format(-n)
        } else {
            entry = entry.hasPrefix("-") ? String(entry.dropFirst()) : "-" + entry
        }
    }

    mutating func percent() {
        if phase == .result { moveResultIntoEntry() }
        guard phase == .entering, let n = entryNumber else { return }
        var p = n / 100
        if terms.count >= 2, case .op(let o) = terms[terms.count - 1], o.isLow,
           case .value(let left) = evaluate(Array(terms.dropLast())) {
            p = left * n / 100
        }
        computed = p; entry = format(p)
    }

    /// One typed character, as the keyboard sends it.
    mutating func type(_ c: Character) {
        switch c {
        case "0"..."9": digit(c)
        case ".", ",": dot()
        case "+": op(.add)
        case "-", "−": op(.sub)
        case "*", "x", "X", "×": op(.mul)
        case "/", "÷": op(.div)
        case "%": percent()
        case "=", "\r", "\n", "\u{3}": equals()
        default: break
        }
    }
}

// MARK: - Self-test of the story criteria

func selfTest() -> Bool {
    var failures = 0
    func check(_ name: String, _ cond: Bool, _ detail: @autoclosure () -> String = "") {
        print((cond ? "PASS" : "FAIL") + " | " + name + (cond ? "" : " | " + detail()))
        if !cond { failures += 1 }
    }
    func run(_ keys: String) -> CalcState { var s = CalcState(); keys.forEach { s.type($0) }; return s }

    var s = run("2+3*4=")
    check("001 story 002: 2 + 3 × 4 shows 14", s.display == "14", s.display)
    check("story 002: caption keeps the working", s.caption == "2 + 3 × 4 =", s.caption)
    s.op(.add)
    check("story 002: operator after a result continues from it", s.caption == "14 +", s.caption)
    s.digit("1"); s.equals()
    check("story 002: 14 + 1 = 15", s.display == "15", s.display)

    s = run("2+3"); s.clear()
    check("story 003: C clears the entry, keeps the pending operation", s.entry == "" && s.caption == "2 +", s.caption)
    check("story 003: label is AC once the entry is clear", !s.isEntryClear)
    s = run("2+3"); s.clear(); s.clear()
    check("story 003: AC resets to 0 and clears the expression", s.display == "0" && s.caption == "", s.display)

    s = run("5"); s.toggleSign()
    check("story 004: ± changes sign", s.display == "-5", s.display)
    s = run("50"); s.percent()
    check("story 004: 50% shows 0.5", s.display == "0.5", s.display)
    s = run("200+10"); s.percent()
    check("design 7 (proposed): 200 + 10% shows 20", s.display == "20", s.display)
    s.equals()
    check("design 7 (proposed): and evaluates to 220", s.display == "220", s.display)

    s = run("2+3\r")
    check("story 005: typing 2+3 then Enter shows 5", s.display == "5", s.display)

    s = run("8/0=")
    check("story 006: 8 ÷ 0 explains the failure", s.phase == .error && s.display == "Can’t divide by zero", s.display)
    check("story 006: the working is kept", s.caption == "8 ÷ 0", s.caption)
    s.digit("7")
    check("story 006: typing a number starts a fresh entry", s.display == "7" && s.caption == "", s.display)

    s = run("0.1+0.2=")
    check("decision 001: 12 significant digits, 0.1 + 0.2 shows 0.3", s.display == "0.3", s.display)
    s = run(String(repeating: "9", count: 13))
    check("design: the 13th digit is ignored (entry cap 12, as shown)", s.entry.count == 12, s.entry)
    s = run("123456789012+")
    check("a 12-digit operand shows as typed in the caption", s.caption == "123456789012 +", s.caption)
    s = run("0.0000001+")
    check("a small typed operand shows as typed in the caption", s.caption == "0.0000001 +", s.caption)
    s = run("0.001%")
    check("% result may be exponent form: 0.001% shows 1e-5", s.display == "1e-5", s.display)
    s.digit("2")
    check("after %, a digit starts a new entry (not 1e-52)", s.display == "2", s.display)
    s = run("0.001%."); s.type("+"); s.type("3"); s.equals()
    check("after %, a dot starts a new entry and 0. + 3 = 3", s.display == "3", s.display)
    s = run("0.001%+3=")
    check("0.001% + 3 evaluates with the computed value (3.00001)", s.display == "3.00001", s.display)
    s = run("50%"); s.digit("3")
    check("50% then 3 shows 3, not 0.53", s.display == "3", s.display)
    s = run("50%"); s.backspace()
    check("Backspace clears a computed entry", s.entry == "", s.entry)
    s = run("-5%")
    check("-5% shows -0.05", s.display == "-0.05", s.display)
    s = run("-5+3=")
    check("a leading minus starts a negative number: -5 + 3 = -2", s.display == "-2", s.display)
    s = run("2+")
    check("after 2 +, the display shows 2", s.display == "2", s.display)
    s = run("2+3*4="); s.toggleSign()
    check("± on a result moves it into a new entry with no stale caption", s.display == "-14" && s.caption == "", s.caption)
    s = run("2+3*4="); s.percent()
    check("% on a result: 14 shows 0.14 with no stale caption", s.display == "0.14" && s.caption == "", s.display)
    s = run("2+3\u{3}")
    check("keypad Enter evaluates", s.display == "5", s.display)
    s = run("2+"); s.op(.mul)
    check("design: a second operator replaces the first", s.caption == "2 ×", s.caption)
    s = run("1/3=")
    check("1 ÷ 3 shows 12 significant digits", s.display == "0.333333333333", s.display)

    // Layout: the smallest key at each size, from the same Layout the views use (criterion: every key at least 44 pt).
    for (name, w, h) in [("minimum 320x480", 320.0, 480.0), ("iPhone 393x852", 393.0, 852.0), ("iPhone landscape 852x393", 852.0, 393.0),
                         ("iPad mini 744x1133", 744.0, 1133.0), ("iPad 11 834x1194", 834.0, 1194.0), ("iPad 13 1032x1376", 1032.0, 1376.0), ("tall narrow 320x700", 320.0, 700.0),
                         ("wide short 700x420", 700.0, 420.0)] {
        let k = Layout.keySize(width: w, height: h)
        check("layout \(name): smallest key \(Int(k.w))x\(Int(k.h)) pt, at least 44", k.w >= 44 && k.h >= 44)
    }
    var minH = 480.0
    while Layout.keySize(width: 320, height: minH - 1).h >= 44 { minH -= 1 }
    var minW = 320.0
    while Layout.keySize(width: minW - 1, height: 480).w >= 44 { minW -= 1 }
    print("INFO | keys stay at 44 pt or more down to about 320x\(Int(minH)) (height) and \(Int(minW))x480 (width): the 320x480 window floor is a comfort choice, not forced by key size")
    let big = Layout.keySize(width: 1032, height: 1376)
    print("INFO | the keypad is capped at \(Int(Layout.maxWidth)) pt wide: iPad 13 keys are \(Int(big.w))x\(Int(big.h)) pt, glyph \(Int(Layout.glyphSize(width: 1032, height: 1376))) pt, result \(Int(Layout.resultSize(forDisplayHeight: Layout.displayHeight(forHeight: 1376)))) pt")

    // Contrast, from the colours the views use (WCAG: text 4.5:1, graphics 3:1).
    for dark in [false, true] {
        let p = Palette(dark: dark), mode = dark ? "dark" : "light"
        for (name, role) in [("digit", KeyRole.digit), ("function", .function), ("operator", .op)] {
            let r = p.glyph(role).contrast(with: p.fill(role))
            check("contrast \(mode) \(name) glyph \(String(format: "%.1f", r)):1, at least 4.5", r >= 4.5)
        }
        let pend = p.orange.contrast(with: .white)
        check("contrast \(mode) pending operator glyph on white \(String(format: "%.1f", pend)):1, at least 4.5", pend >= 4.5)
        let cap = p.caption.contrast(with: p.page)
        check("contrast \(mode) caption text on the page \(String(format: "%.1f", cap)):1, at least 4.5", cap >= 4.5)
        for (name, role) in [("digit", KeyRole.digit), ("function", .function), ("operator", .op)] {
            let ring = max(RGB.white.contrast(with: p.fill(role)), RGB.black.contrast(with: p.fill(role)))
            check("contrast \(mode) focus ring on a \(name) key \(String(format: "%.1f", ring)):1, at least 3", ring >= 3)
        }
        let ringPage = max(RGB.white.contrast(with: p.page), RGB.black.contrast(with: p.page))
        check("contrast \(mode) focus ring on the page \(String(format: "%.1f", ringPage)):1, at least 3", ringPage >= 3)
        let d = 1 - KeyStyle.pressedDarkening
        func darker(_ c: RGB) -> RGB { RGB(r: c.r * d, g: c.g * d, b: c.b * d) }
        for (name, role) in [("digit", KeyRole.digit), ("function", .function), ("operator", .op)] {
            let r = p.glyph(role).contrast(with: darker(p.fill(role)))
            check("contrast \(mode) pressed \(name) glyph \(String(format: "%.1f", r)):1, at least 4.5", r >= 4.5)
        }
        let pendPressed = p.orange.contrast(with: darker(.white))
        check("contrast \(mode) pressed pending glyph \(String(format: "%.1f", pendPressed)):1, at least 3 (large text, 24 pt and up)", pendPressed >= 3)
        let err = p.error.contrast(with: p.page)
        check("contrast \(mode) error text on the page \(String(format: "%.1f", err)):1, at least 4.5", err >= 4.5)
        for (name, role) in [("digit", KeyRole.digit), ("function", .function), ("operator", .op)] {
            let r = p.fill(role).contrast(with: p.page)
            print("INFO | non-text contrast \(mode) \(name) key against the page \(String(format: "%.1f", r)):1 (3:1 is the graphics minimum)")
        }
    }

    print(failures == 0 ? "ALL PASS" : "\(failures) FAILED")
    return failures == 0
}

// MARK: - Look (design 001, section 8: grey is data, light grey is correction, orange is action)

enum KeyRole { case digit, function, op, equals }

struct RGB {
    let r, g, b: Double
    var color: Color { Color(red: r, green: g, blue: b) }
    var luminance: Double {
        func lin(_ c: Double) -> Double { c <= 0.03928 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }
    func contrast(with other: RGB) -> Double {
        let (a, b) = (luminance, other.luminance)
        return (max(a, b) + 0.05) / (min(a, b) + 0.05)
    }
    static let white = RGB(r: 1, g: 1, b: 1), black = RGB(r: 0, g: 0, b: 0)
}

struct Palette {
    let dark: Bool
    func fill(_ r: KeyRole) -> RGB {
        switch r {
        case .digit: return dark ? RGB(r: 0.2, g: 0.2, b: 0.212) : RGB(r: 0.722, g: 0.722, b: 0.741)
        case .function: return RGB(r: 0.647, g: 0.647, b: 0.647)
        case .op, .equals: return orange
        }
    }
    func glyph(_ r: KeyRole) -> RGB {
        switch r {
        case .digit: return dark ? .white : .black
        case .function: return .black
        case .op, .equals: return .white
        }
    }
    var orange: RGB { RGB(r: 0.722, g: 0.314, b: 0) }
    var page: RGB { dark ? .black : RGB(r: 0.95, g: 0.95, b: 0.97) }
    var caption: RGB { dark ? RGB(r: 0.596, g: 0.596, b: 0.616) : RGB(r: 0.431, g: 0.431, b: 0.451) }
    var error: RGB { dark ? RGB(r: 1, g: 0.3, b: 0.3) : RGB(r: 0.8, g: 0.1, b: 0.1) }
}

private struct KeyGlyphKey: EnvironmentKey { static let defaultValue = 28.0 }
extension EnvironmentValues {
    var keyGlyph: Double {
        get { self[KeyGlyphKey.self] }
        set { self[KeyGlyphKey.self] = newValue }
    }
}

struct KeyStyle: ButtonStyle {
    let role: KeyRole
    let pending: Bool
    let palette: Palette
    /// Pressed keys darken by this much (not fade, which would lower glyph contrast); the self-test checks the result.
    static let pressedDarkening = 0.2

    func makeBody(configuration: Configuration) -> some View {
        KeyBody(configuration: configuration, role: role, pending: pending, palette: palette)
    }

    private struct KeyBody: View {
        let configuration: Configuration
        let role: KeyRole
        let pending: Bool
        let palette: Palette
        @Environment(\.isFocused) private var focused
        @Environment(\.keyGlyph) private var glyph

        var body: some View {
            let shape = RoundedRectangle(cornerRadius: 14)
            configuration.label
                .font(.system(size: glyph, weight: .regular, design: .rounded))
                .foregroundStyle((pending ? palette.orange : palette.glyph(role)).color)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(shape.fill(pending ? Color.white : palette.fill(role).color))
                .overlay(shape.fill(Color.black.opacity(configuration.isPressed ? KeyStyle.pressedDarkening : 0)))
                .overlay(shape.strokeBorder(pending ? palette.orange.color : .clear, lineWidth: 3))
                .overlay(
                    ZStack {   // a two-tone ring (white outside, black inside) reads on every key and on the page
                        shape.strokeBorder(Color.white, lineWidth: 4)
                        shape.inset(by: 2).strokeBorder(Color.black, lineWidth: 2)
                    }.opacity(focused ? 1 : 0))
                .contentShape(shape)
        }
    }
}

// MARK: - Layout (shared by the views and the self-test, so what is measured is what is drawn)

enum Layout {
    static let padding = 16.0, gap = 10.0, rows = 5.0, columns = 4.0
    /// The keypad stops growing at this width and is centred, so keys never become huge on a large screen.
    static let maxWidth = 600.0
    /// The display takes 22 % of the height, between 70 and 150 pt, so a short window keeps big enough keys.
    static func displayHeight(forHeight h: Double) -> Double { min(150, max(70, (h - 2 * padding) * 0.22)) }
    static func keySize(width: Double, height h: Double) -> (w: Double, h: Double) {
        let w = min(width, maxWidth)
        let keysHeight = h - 2 * padding - displayHeight(forHeight: h) - gap
        return ((w - 2 * padding - (columns - 1) * gap) / columns, (keysHeight - (rows - 1) * gap) / rows)
    }
    /// Key glyphs are 40 % of the smaller side of a key, between 24 and 44 pt (24 pt and up counts as large text).
    static func glyphSize(width: Double, height h: Double) -> Double {
        let k = keySize(width: width, height: h)
        return min(44, max(24, min(k.w, k.h) * 0.4))
    }
    static func resultSize(forDisplayHeight d: Double) -> Double { min(120, d * 0.5) }
}

// MARK: - Views

struct CalculatorView: View {
    @State private var state: CalcState
    @Environment(\.colorScheme) private var scheme
    @FocusState private var focused: Bool

    init(keys: String = "") {
        var s = CalcState()
        keys.forEach { s.type($0) }
        _state = State(initialValue: s)
    }

    private var palette: Palette { Palette(dark: scheme == .dark) }

    var body: some View {
        GeometryReader { geo in
            content(geo.size)
                .frame(maxWidth: Layout.maxWidth)
                .frame(maxWidth: .infinity)
        }
        .background(palette.page.color)
    }

    private func content(_ full: CGSize) -> some View {
        let size = CGSize(width: min(full.width, Layout.maxWidth), height: full.height)
        return VStack(spacing: Layout.gap) {
            VStack(alignment: .trailing, spacing: 2) {
                Text(state.caption.isEmpty ? " " : state.caption)
                    .font(.system(size: 17))
                    .foregroundStyle(palette.caption.color)
                    .lineLimit(1)
                    .truncationMode(.head)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .accessibilityLabel("Calculation")
                    .accessibilityValue(state.caption)
                Text(state.display)
                    .font(.system(size: Layout.resultSize(forDisplayHeight: Layout.displayHeight(forHeight: size.height)), weight: .light))
                    .foregroundStyle(state.phase == .error ? palette.error.color : .primary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.25)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .accessibilityLabel("Result")
                    .accessibilityValue(state.display)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            .frame(height: Layout.displayHeight(forHeight: size.height))

            Grid(horizontalSpacing: Layout.gap, verticalSpacing: Layout.gap) {
                GridRow {
                    key(state.isEntryClear ? "C" : "AC", .function, label: state.isEntryClear ? "Clear entry" : "All clear") { state.clear() }
                    key("±", .function, label: "Plus or minus") { state.toggleSign() }
                    key("%", .function, label: "Percent") { state.percent() }
                    opKey(.div, "Divide")
                }
                GridRow { digit("7"); digit("8"); digit("9"); opKey(.mul, "Multiply") }
                GridRow { digit("4"); digit("5"); digit("6"); opKey(.sub, "Minus") }
                GridRow { digit("1"); digit("2"); digit("3"); opKey(.add, "Plus") }
                GridRow {
                    key("0", .digit, label: "0") { state.digit("0") }
                        .gridCellColumns(2)
                    key(".", .digit, label: "Decimal point") { state.dot() }
                    key("=", .equals, label: "Equals") { state.equals() }
                }
            }
            .environment(\.keyGlyph, Layout.glyphSize(width: size.width, height: size.height))
        }
        .padding(Layout.padding)
        .focusable()
        .focused($focused)
        .focusEffectDisabled()
        .onAppear { focused = true }
        .onKeyPress(phases: [.down, .repeat]) { press in
            switch press.key {
            case .return: state.equals(); return .handled
            case .delete: state.backspace(); return .handled
            case .escape: state = CalcState(); return .handled
            default: break
            }
            guard press.modifiers.isDisjoint(with: [.command, .control, .option]), let c = press.characters.first else { return .ignored }
            let before = state.caption + "|" + state.display
            state.type(c)
            return before == state.caption + "|" + state.display && !"0123456789".contains(c) ? .ignored : .handled
        }
    }

    private func digit(_ d: Character) -> some View {
        key(String(d), .digit, label: String(d)) { state.digit(d) }
    }

    private func opKey(_ o: Op, _ label: String) -> some View {
        key(o.rawValue, .op, label: label, pending: state.pendingOp == o) { state.op(o) }
    }

    private func key(_ title: String, _ role: KeyRole, label: String, pending: Bool = false,
                     action: @escaping () -> Void) -> some View {
        Button(action: action) { Text(title) }
            .buttonStyle(KeyStyle(role: role, pending: pending, palette: palette))
            .accessibilityLabel(label)
            .accessibilityInputLabels([title, label])
            .accessibilityAddTraits(pending ? .isSelected : [])
    }
}

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

/// Draw the view at an exact size and appearance to a PNG (2x), without a window.
@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "393x852").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = CalculatorView(keys: argument("--keys") ?? "")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct CalculatorApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(selfTest() ? 0 : 1) }
        if let out = argument("--render") { exit(renderGrab(to: out) ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }

    var body: some Scene {
        WindowGroup("Calculator") {
            CalculatorView(keys: argument("--keys") ?? "")
                .frame(minWidth: 320, minHeight: 480)
        }
        .defaultSize(width: 360, height: 600)
    }
}
