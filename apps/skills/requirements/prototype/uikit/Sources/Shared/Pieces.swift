import UIKit

/// The tags in Properties: one gray capsule `UIButton` per tag (UIButton.Configuration.gray(), small), wrapping onto
/// further rows and aligned to the trailing edge like a value cell's value. A tag wider than the row is cut to the row
/// with an ellipsis (decision 009). Choosing one shows that tag's skills.
final class TagChipsView: UIView {
    private var buttons: [UIButton] = []
    /// The width the cell will give it; set before self-sizing so the height is right.
    var preferredWidth: CGFloat = 0 { didSet { if preferredWidth != oldValue { invalidateIntrinsicContentSize() } } }
    var onChoose: ((String) -> Void)?

    func set(tags: [String]) {
        buttons.forEach { $0.removeFromSuperview() }
        buttons = tags.map { tag in
            var c = UIButton.Configuration.gray()
            c.title = tag
            c.buttonSize = .small
            c.cornerStyle = .capsule
            c.titleLineBreakMode = .byTruncatingTail
            c.baseForegroundColor = .label
            let b = UIButton(configuration: c, primaryAction: UIAction { [weak self] _ in self?.onChoose?(tag) })
            b.accessibilityLabel = "Tag \(tag)"
            addSubview(b)
            return b
        }
        invalidateIntrinsicContentSize()
        setNeedsLayout()
    }
    private func placement(_ width: CGFloat) -> (cells: [(x: CGFloat, row: Int, w: CGFloat)], rows: Int, width: CGFloat, h: CGFloat) {
        let sizes = buttons.map { $0.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize) }
        let h = sizes.map(\.height).max() ?? 0
        let p = flowPlacement(widths: sizes.map { ceil($0.width) }, container: max(1, width))
        return (p.cells, p.rows, p.width, h)
    }
    override var intrinsicContentSize: CGSize {
        let p = placement(preferredWidth > 0 ? preferredWidth : bounds.width)
        return CGSize(width: UIView.noIntrinsicMetric, height: p.rows == 0 ? 0 : CGFloat(p.rows) * p.h + CGFloat(p.rows - 1) * 8)
    }
    override func layoutSubviews() {
        super.layoutSubviews()
        let p = placement(bounds.width)
        var rowWidths: [Int: CGFloat] = [:]
        for c in p.cells { rowWidths[c.row] = max(rowWidths[c.row] ?? 0, c.x + c.w) }
        for (b, c) in zip(buttons, p.cells) {
            let shift = bounds.width - (rowWidths[c.row] ?? 0)   // trailing aligned, as a value cell's value is
            b.frame = CGRect(x: shift + c.x, y: CGFloat(c.row) * (p.h + 8), width: c.w, height: p.h)
        }
    }
}

/// A refused save, above the editor's text: a content view (warning symbol and the reason) on a secondary card. UIKit
/// has no banner; this is built from UIListContentView so its type and spacing are the list's.
final class BannerView: UIView {
    init(text: String) {
        super.init(frame: .zero)
        backgroundColor = .secondarySystemBackground
        layer.cornerRadius = 10
        layer.cornerCurve = .continuous
        var c = UIListContentConfiguration.cell()
        c.image = UIImage(systemName: "exclamationmark.triangle.fill")
        c.imageProperties.tintColor = .systemRed
        c.text = text
        c.textProperties.font = Fonts.style(.subheadline)
        let content = UIListContentView(configuration: c)
        content.translatesAutoresizingMaskIntoConstraints = false
        addSubview(content)
        NSLayoutConstraint.activate([
            content.topAnchor.constraint(equalTo: topAnchor), content.bottomAnchor.constraint(equalTo: bottomAnchor),
            content.leadingAnchor.constraint(equalTo: leadingAnchor), content.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        isAccessibilityElement = true
        accessibilityLabel = "Error: \(text)"
    }
    required init?(coder: NSCoder) { fatalError() }
}

/// The Copied confirmation: a capsule of system material with a checkmark and the word, at the foot of the reading
/// view, announced, gone after 1.6 s. UIKit has no toast; this is the one view the reference composes freely.
final class ToastView: UIVisualEffectView {
    init(text: String) {
        super.init(effect: UIBlurEffect(style: .systemThickMaterial))
        layer.cornerRadius = 22
        layer.cornerCurve = .continuous
        clipsToBounds = true
        var c = UIListContentConfiguration.cell()
        c.image = UIImage(systemName: "checkmark.circle.fill")
        c.imageProperties.tintColor = .systemGreen
        c.text = text
        c.textProperties.font = Fonts.style(.subheadline, weight: .semibold)
        c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 18)
        c.imageToTextPadding = 8
        let content = UIListContentView(configuration: c)
        content.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(content)
        NSLayoutConstraint.activate([
            content.centerYAnchor.constraint(equalTo: contentView.centerYAnchor),
            content.leadingAnchor.constraint(equalTo: contentView.leadingAnchor), content.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
            heightAnchor.constraint(equalToConstant: 44),
        ])
        isAccessibilityElement = true
        accessibilityLabel = text
    }
    required init?(coder: NSCoder) { fatalError() }
}
