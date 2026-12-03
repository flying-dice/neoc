import UIKit

enum Fonts {
    static func style(_ s: UIFont.TextStyle) -> UIFont { .preferredFont(forTextStyle: s) }
    static func style(_ s: UIFont.TextStyle, weight: UIFont.Weight) -> UIFont {
        let base = UIFont.preferredFont(forTextStyle: s)
        return UIFontMetrics(forTextStyle: s).scaledFont(for: .systemFont(ofSize: base.pointSize, weight: weight))
    }
    /// Monospaced text at the Subheadline size (15 pt at the default size), scaled with Dynamic Type.
    static var mono: UIFont {
        UIFontMetrics(forTextStyle: .subheadline).scaledFont(for: .monospacedSystemFont(ofSize: 15, weight: .regular))
    }
    static var monoDigits: UIFont {
        UIFontMetrics(forTextStyle: .subheadline).scaledFont(for: .monospacedDigitSystemFont(ofSize: 15, weight: .regular))
    }
}

/// Inline Markdown (bold, italic, code, links) as attributed text in the given font.
func inlineMarkdown(_ s: String, font: UIFont, color: UIColor = .label) -> NSAttributedString {
    guard let a = try? AttributedString(markdown: s, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) else {
        return NSAttributedString(string: s, attributes: [.font: font, .foregroundColor: color])
    }
    let out = NSMutableAttributedString()
    for run in a.runs {
        let text = String(a[run.range].characters)
        var f = font
        var attrs: [NSAttributedString.Key: Any] = [.foregroundColor: color]
        if let intent = run.inlinePresentationIntent {
            var traits: UIFontDescriptor.SymbolicTraits = []
            if intent.contains(.stronglyEmphasized) { traits.insert(.traitBold) }
            if intent.contains(.emphasized) { traits.insert(.traitItalic) }
            if !traits.isEmpty, let d = f.fontDescriptor.withSymbolicTraits(traits) { f = UIFont(descriptor: d, size: f.pointSize) }
            if intent.contains(.code) {
                f = UIFontMetrics.default.scaledFont(for: .monospacedSystemFont(ofSize: font.pointSize * 0.9, weight: .regular))
                attrs[.backgroundColor] = UIColor.quaternarySystemFill
            }
        }
        if let link = run.link { attrs[.link] = link; attrs[.foregroundColor] = UIColor.tintColor }
        attrs[.font] = f
        out.append(NSAttributedString(string: text, attributes: attrs))
    }
    return out
}

func wrappingLabel(_ text: NSAttributedString) -> UILabel {
    let l = UILabel()
    l.attributedText = text
    l.numberOfLines = 0
    // Word wrapping breaks inside a word only when the word alone is wider than the line (decision 009).
    l.lineBreakMode = .byWordWrapping
    l.adjustsFontForContentSizeCategory = true
    l.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    return l
}

/// The rendered Markdown of a file: the reading view's Preview and the editor's Preview. Prose wraps; a code block or a
/// table keeps its lines and scrolls sideways inside its own box (decision 009).
final class MarkdownView: UIStackView {
    init(text: String) {
        super.init(frame: .zero)
        axis = .vertical
        alignment = .fill
        spacing = 12
        for b in blocks(of: text) {
            switch b {
            case .heading(let level, let s):
                let font = level == 1 ? Fonts.style(.title2, weight: .bold) : level == 2 ? Fonts.style(.title3, weight: .semibold) : Fonts.style(.headline)
                let l = wrappingLabel(inlineMarkdown(s, font: font))
                l.accessibilityTraits.insert(.header)
                if level > 1, let last = arrangedSubviews.last { setCustomSpacing(18, after: last) }
                addArrangedSubview(l)
            case .paragraph(let s):
                addArrangedSubview(wrappingLabel(inlineMarkdown(s, font: Fonts.style(.body))))
            case .bullets(let items):
                let list = UIStackView()
                list.axis = .vertical
                list.spacing = 6
                for item in items {
                    let para = NSMutableParagraphStyle()
                    para.headIndent = 20
                    para.tabStops = [NSTextTab(textAlignment: .left, location: 20)]
                    para.lineBreakMode = .byWordWrapping
                    let s = NSMutableAttributedString(string: "•\t", attributes: [.font: Fonts.style(.body), .foregroundColor: UIColor.secondaryLabel])
                    s.append(inlineMarkdown(item, font: Fonts.style(.body)))
                    s.addAttribute(.paragraphStyle, value: para, range: NSRange(location: 0, length: s.length))
                    list.addArrangedSubview(wrappingLabel(s))
                }
                addArrangedSubview(list)
            case .code(let s), .table(let s):
                addArrangedSubview(ScrollBox(text: s))
            }
        }
    }
    required init(coder: NSCoder) { fatalError() }
}

/// A code block or a table: monospaced, its lines kept whole, scrolling sideways inside a rounded box. UIKit shows the
/// scroll indicator only while it scrolls; at rest the box is cut at its edge.
final class ScrollBox: UIView {
    let scroll = UIScrollView()
    init(text: String) {
        super.init(frame: .zero)
        backgroundColor = .secondarySystemBackground
        layer.cornerRadius = 8
        layer.cornerCurve = .continuous
        clipsToBounds = true
        let label = UILabel()
        label.font = Fonts.mono
        label.adjustsFontForContentSizeCategory = true
        label.textColor = .label
        label.numberOfLines = 0
        label.lineBreakMode = .byClipping
        label.text = text
        label.accessibilityLabel = "Scrolls sideways: \(text)"
        scroll.showsHorizontalScrollIndicator = true
        scroll.showsVerticalScrollIndicator = false
        scroll.alwaysBounceVertical = false
        scroll.translatesAutoresizingMaskIntoConstraints = false
        label.translatesAutoresizingMaskIntoConstraints = false
        addSubview(scroll)
        scroll.addSubview(label)
        let content = scroll.contentLayoutGuide, frameG = scroll.frameLayoutGuide
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: topAnchor), scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor), scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            label.topAnchor.constraint(equalTo: content.topAnchor, constant: 12),
            label.bottomAnchor.constraint(equalTo: content.bottomAnchor, constant: -12),
            label.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 12),
            label.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -12),
            frameG.heightAnchor.constraint(equalTo: label.heightAnchor, constant: 24),
            label.widthAnchor.constraint(greaterThanOrEqualTo: frameG.widthAnchor, constant: -24),
        ])
    }
    required init?(coder: NSCoder) { fatalError() }
}

/// A file as plain text with line numbers (the Source tab). Every line is its own row, so a wrapped line keeps its number
/// beside its first row; nothing scrolls sideways (decision 009). The numbers are hidden from VoiceOver.
final class SourceLinesView: UIStackView {
    init(text: String) {
        super.init(frame: .zero)
        axis = .vertical
        spacing = 2
        let lines = text.components(separatedBy: "\n")
        let digits = String(lines.count).count
        let gutter = ceil(("0" as NSString).size(withAttributes: [.font: Fonts.monoDigits]).width * CGFloat(digits)) + 2
        for (i, line) in lines.enumerated() {
            let row = UIStackView()
            row.axis = .horizontal
            row.alignment = .firstBaseline
            row.spacing = 12
            let n = UILabel()
            n.font = Fonts.monoDigits
            n.textColor = .secondaryLabel
            n.textAlignment = .right
            n.text = "\(i + 1)"
            n.isAccessibilityElement = false
            n.widthAnchor.constraint(equalToConstant: gutter).isActive = true
            n.setContentHuggingPriority(.required, for: .horizontal)
            let t = UILabel()
            t.font = Fonts.mono
            t.textColor = .label
            t.numberOfLines = 0
            t.lineBreakMode = .byCharWrapping
            t.text = line.isEmpty ? " " : line
            t.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
            row.addArrangedSubview(n)
            row.addArrangedSubview(t)
            addArrangedSubview(row)
        }
    }
    required init(coder: NSCoder) { fatalError() }
}
