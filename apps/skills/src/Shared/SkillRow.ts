import { NSLayoutConstraint, UICollectionViewListCell, UIColor, UIFont, UIImageView, UILabel, UIStackView, define } from 'uikit-lit'
import { IconTile } from './IconTile'

/**
 * A skill's row (`SkillRow.swift`): the 29 pt tile, then the name in Body (one line), the meta line in Footnote (one
 * line) and the description in Subheadline (two lines), the last two secondary, 2 pt apart, 10 pt above and below.
 * Composed because a list content configuration has one secondary text and these three lines truncate separately. The
 * reference makes it a `UIContentConfiguration`; here it is the cell's content view, laid out with Auto Layout.
 */
export class SkillRowCell extends UICollectionViewListCell {
  readonly tile = new UIImageView()
  readonly nameLabel = new UILabel()
  readonly metaLabel = new UILabel()
  readonly descriptionLabel = new UILabel()
  readonly textStack = new UIStackView([this.nameLabel, this.metaLabel, this.descriptionLabel])

  constructor() {
    super()
    this.nameLabel.font = UIFont.preferredFont('body')
    this.nameLabel.textColor = UIColor.label
    this.metaLabel.font = UIFont.preferredFont('footnote')
    this.metaLabel.textColor = UIColor.secondaryLabel
    this.descriptionLabel.font = UIFont.preferredFont('subheadline')
    this.descriptionLabel.textColor = UIColor.secondaryLabel
    this.descriptionLabel.numberOfLines = 2
    for (const label of [this.nameLabel, this.metaLabel, this.descriptionLabel]) label.lineBreakMode = 'byTruncatingTail'
    this.textStack.axis = 'vertical'
    this.textStack.spacing = 2
    for (const view of [this.tile, this.textStack]) {
      view.translatesAutoresizingMaskIntoConstraints = false
      this.contentView.addSubview(view)
    }
    const g = this.contentView.layoutMarginsGuide
    NSLayoutConstraint.activate([
      this.tile.leadingAnchor.constraint({ equalTo: g.leadingAnchor }),
      this.tile.widthAnchor.constraint({ equalToConstant: IconTile.side }),
      this.tile.heightAnchor.constraint({ equalToConstant: IconTile.side }),
      this.tile.topAnchor.constraint({ equalTo: this.textStack.topAnchor, constant: 1 }),
      this.textStack.leadingAnchor.constraint({ equalTo: this.tile.trailingAnchor, constant: 16 }),
      this.textStack.trailingAnchor.constraint({ equalTo: g.trailingAnchor }),
      this.textStack.topAnchor.constraint({ equalTo: this.contentView.topAnchor, constant: 10 }),
      this.textStack.bottomAnchor.constraint({ equalTo: this.contentView.bottomAnchor, constant: -10 })
    ])
  }

  configure(name: string, meta: string, description: string): void {
    this.tile.image = IconTile.image(name)
    this.nameLabel.text = name
    this.metaLabel.text = meta
    this.descriptionLabel.text = description
    this.descriptionLabel.isHidden = description === ''
  }
}
define('skills-skill-row-cell', SkillRowCell)
