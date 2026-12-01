import {
  NSLayoutConstraint,
  UIBackgroundConfiguration,
  UICollectionViewListCell,
  UIColor,
  UIFont,
  UILabel,
  UISegmentedControl,
  UIStackView,
  define,
  type UIAction,
  type UIView
} from 'uikit-lit'

/** Pins `view` to the cell's content view margins (Auto Layout, as the Swift cells do). */
function pin(cell: UICollectionViewListCell, view: UIView, margins = true): void {
  view.translatesAutoresizingMaskIntoConstraints = false
  cell.contentView.addSubview(view)
  const guide = margins ? cell.contentView.layoutMarginsGuide : cell.contentView
  NSLayoutConstraint.activate([
    view.leadingAnchor.constraint({ equalTo: guide.leadingAnchor }),
    view.trailingAnchor.constraint({ equalTo: guide.trailingAnchor }),
    view.topAnchor.constraint({ equalTo: guide.topAnchor }),
    view.bottomAnchor.constraint({ equalTo: guide.bottomAnchor })
  ])
}

/** A cell holding one full-width `UISegmentedControl` on the ground (no card): Preview and Source, Write and Preview. */
export class SegmentedControlCell extends UICollectionViewListCell {
  readonly segmentedControl = new UISegmentedControl()

  constructor() {
    super()
    this.backgroundConfiguration = UIBackgroundConfiguration.clear()
    pin(this, this.segmentedControl)
  }

  /** Replaces the segments with one `UIAction` each and selects `selectedIndex`. */
  configure(actions: UIAction[], options: { selectedIndex: number; accessibilityLabel: string }): void {
    this.segmentedControl.removeAllSegments()
    actions.forEach((action, index) => this.segmentedControl.insertSegment({ action, at: index, animated: false }))
    this.segmentedControl.selectedSegmentIndex = options.selectedIndex
    this.segmentedControl.accessibilityLabel = options.accessibilityLabel
  }
}
define('skills-segmented-control-cell', SegmentedControlCell)

/**
 * One front-matter property in the Properties card: its key in a 112 pt column (secondary), its value beside it in
 * Body, wrapping anywhere it must (a long URL); tags are chips, each cut with an ellipsis when it is wider than the
 * card (decision 009).
 */
export class PropertyCell extends UICollectionViewListCell {
  readonly keyLabel = new UILabel()
  readonly valueLabel = new UILabel()
  readonly chips = new UIStackView()
  readonly row = new UIStackView([this.keyLabel, this.valueLabel, this.chips])

  constructor() {
    super()
    this.keyLabel.font = UIFont.preferredFont('body')
    this.keyLabel.textColor = UIColor.secondaryLabel
    this.keyLabel.numberOfLines = 0
    NSLayoutConstraint.activate([this.keyLabel.widthAnchor.constraint({ equalToConstant: 112 })])
    // The key keeps its column; the value takes the rest of the row.
    this.keyLabel.setContentHuggingPriority(1000, 'horizontal')
    this.valueLabel.setContentHuggingPriority(1, 'horizontal')
    this.chips.setContentHuggingPriority(1, 'horizontal')
    this.valueLabel.font = UIFont.preferredFont('body')
    this.valueLabel.numberOfLines = 0
    this.valueLabel.lineBreakMode = 'byWordWrapping'
    this.chips.axis = 'horizontal'
    this.chips.spacing = 8
    this.chips.alignment = 'center'
    this.row.axis = 'horizontal'
    this.row.spacing = 12
    this.row.alignment = 'firstBaseline'
    pin(this, this.row)
  }

  /** A tag chip: Footnote on a capsule of tertiary fill, cut with an ellipsis when wider than the card. */
  static chip(tag: string): UIStackView {
    const label = new UILabel()
    label.text = tag
    label.font = UIFont.preferredFont('footnote')
    label.lineBreakMode = 'byTruncatingTail'
    const chip = new UIStackView([label])
    chip.isLayoutMarginsRelativeArrangement = true
    chip.directionalLayoutMargins = { top: 3, leading: 10, bottom: 3, trailing: 10 }
    chip.backgroundColor = UIColor.tertiarySystemFill
    chip.layer.cornerRadius = 12
    return chip
  }

  configure(key: string, value: string | string[]): void {
    this.keyLabel.text = key
    const tags = Array.isArray(value)
    this.valueLabel.isHidden = tags
    this.chips.isHidden = !tags
    if (!tags) {
      this.valueLabel.text = value
      return
    }
    for (const view of this.chips.arrangedSubviews) view.remove()
    for (const tag of value) this.chips.addArrangedSubview(PropertyCell.chip(tag))
  }
}
define('skills-property-cell', PropertyCell)

/** The text of the skill or file (rendered or as source), on the reading ground with no card (decision 010). */
export class BodyCell extends UICollectionViewListCell {
  #body: UIView | null = null

  constructor() {
    super()
    this.backgroundConfiguration = UIBackgroundConfiguration.clear()
  }

  set body(view: UIView) {
    if (this.#body === view) return
    this.#body?.remove()
    this.#body = view
    pin(this, view)
  }
}
define('skills-body-cell', BodyCell)
