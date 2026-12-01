import UIKit

/// The skill list's row: UIListContentConfiguration has only a text and one secondary text, and the row needs three
/// lines that truncate separately (the name, one line of tags and files, two lines of description), so it is a custom
/// UIContentConfiguration in the subtitle cell's fonts, colours and metrics: the 29 pt tile at the leading margin, the
/// name in Body, the meta line in Footnote and the description in Subheadline, both secondary label. The version stays
/// a UICellAccessory label and the chevron a disclosure indicator, so the trailing side is UIKit's own.
struct SkillRowConfiguration: UIContentConfiguration, Hashable {
    var name: String
    var meta: String
    var description: String
    func makeContentView() -> UIView & UIContentView { SkillRowContentView(configuration: self) }
    func updated(for state: UIConfigurationState) -> SkillRowConfiguration { self }
}

final class SkillRowContentView: UIView, UIContentView {
    private let tile = UIImageView()
    private let name = UILabel()
    private let meta = UILabel()
    private let desc = UILabel()
    private var current: SkillRowConfiguration
    var configuration: UIContentConfiguration {
        get { current }
        set { if let c = newValue as? SkillRowConfiguration { current = c; apply() } }
    }
    /// Where the separator starts: under the text, as a subtitle cell with an image does.
    var textLeading: NSLayoutXAxisAnchor { name.leadingAnchor }

    init(configuration: SkillRowConfiguration) {
        current = configuration
        super.init(frame: .zero)
        tile.contentMode = .scaleAspectFit
        tile.layer.cornerCurve = .continuous
        name.font = Fonts.style(.body)
        name.textColor = .label
        meta.font = Fonts.style(.footnote)
        meta.textColor = .secondaryLabel
        desc.font = Fonts.style(.subheadline)
        desc.textColor = .secondaryLabel
        desc.numberOfLines = 2
        for l in [name, meta, desc] {
            l.adjustsFontForContentSizeCategory = true
            l.lineBreakMode = .byTruncatingTail
            if l !== desc { l.numberOfLines = 1 }
        }
        let text = UIStackView(arrangedSubviews: [name, meta, desc])
        text.axis = .vertical
        text.spacing = 2
        [tile, text].forEach { $0.translatesAutoresizingMaskIntoConstraints = false; addSubview($0) }
        let g = layoutMarginsGuide
        NSLayoutConstraint.activate([
            tile.leadingAnchor.constraint(equalTo: g.leadingAnchor),
            tile.widthAnchor.constraint(equalToConstant: IconTile.side), tile.heightAnchor.constraint(equalToConstant: IconTile.side),
            tile.topAnchor.constraint(equalTo: text.topAnchor, constant: 1),
            text.leadingAnchor.constraint(equalTo: tile.trailingAnchor, constant: 16),
            text.trailingAnchor.constraint(equalTo: g.trailingAnchor),
            text.topAnchor.constraint(equalTo: topAnchor, constant: 10),
            text.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -10),
        ])
        apply()
    }
    required init?(coder: NSCoder) { fatalError() }

    private func apply() {
        tile.image = IconTile.image(for: current.name)
        name.text = current.name
        meta.text = current.meta
        desc.text = current.description
        desc.isHidden = current.description.isEmpty
    }
}
