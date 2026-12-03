import {
  NSLayoutConstraint,
  UIAccessibility,
  UIAction,
  UIBackgroundConfiguration,
  UIButton,
  UICollectionViewListCell,
  UIColor,
  UIFont,
  UILabel,
  UIListContentConfiguration,
  UIListContentView,
  UISegmentedControl,
  UIStackView,
  UIView,
  UIVisualEffectView,
  define
} from 'uikit-lit'

/** Pins `view` to `container`'s edges with insets (Auto Layout, as the reference's cells do). */
function pin(view: UIView, container: UIView, insets: { top?: number; bottom?: number; leading?: number; trailing?: number } = {}): void {
  view.translatesAutoresizingMaskIntoConstraints = false
  container.addSubview(view)
  NSLayoutConstraint.activate([
    view.topAnchor.constraint({ equalTo: container.topAnchor, constant: insets.top ?? 0 }),
    view.bottomAnchor.constraint({ equalTo: container.bottomAnchor, constant: -(insets.bottom ?? 0) }),
    view.leadingAnchor.constraint({ equalTo: container.leadingAnchor, constant: insets.leading ?? 0 }),
    view.trailingAnchor.constraint({ equalTo: container.trailingAnchor, constant: -(insets.trailing ?? 0) })
  ])
}

/** A `UISegmentedControl` in a cell with a clear background, 4 pt above and below (`SegmentCell`). */
export class SegmentCell extends UICollectionViewListCell {
  readonly control = new UISegmentedControl()

  constructor() {
    super()
    this.backgroundConfiguration = UIBackgroundConfiguration.clear()
    pin(this.control, this.contentView, { top: 4, bottom: 4 })
  }

  configure(items: string[], options: { selected: number; label: string; onChange: (index: number) => void }): void {
    this.control.removeAllSegments()
    items.forEach((title, i) => this.control.insertSegment({ action: new UIAction({ title, handler: () => options.onChange(i) }), at: i, animated: false }))
    this.control.selectedSegmentIndex = options.selected
    this.control.accessibilityLabel = options.label
  }
}
define('skills-segment-cell', SegmentCell)

/**
 * The tag chips of a skill (`TagChipsView`): `UIButton.Configuration.gray()`, small, capsule, label colour, each cut
 * at its end when wider than the row; trailing-aligned as a value cell's value is. The reference flows them onto more
 * rows when they do not fit; this one keeps one row and lets each chip shrink (decision 009: a chip is cut).
 */
export class TagChipsView extends UIStackView {
  onChoose: ((tag: string) => void) | null = null

  constructor() {
    super()
    this.axis = 'horizontal'
    this.spacing = 8
    this.alignment = 'center'
  }

  set(tags: string[]): void {
    for (const view of this.arrangedSubviews) view.remove()
    // Trailing-aligned, as a value cell's value is: a spacer before the chips takes the slack.
    const spacer = new UIView()
    spacer.setContentHuggingPriority(1, 'horizontal')
    this.addArrangedSubview(spacer)
    for (const tag of tags) {
      const c = UIButton.Configuration.gray()
      c.title = tag
      c.buttonSize = 'small'
      c.cornerStyle = 'capsule'
      c.titleLineBreakMode = 'byTruncatingTail'
      c.baseForegroundColor = UIColor.label
      const b = new UIButton({ configuration: c, primaryAction: new UIAction({ handler: () => this.onChoose?.(tag) }) })
      b.accessibilityLabel = `Tag ${tag}`
      b.setContentCompressionResistancePriority(250, 'horizontal')
      this.addArrangedSubview(b)
    }
  }
}
define('skills-tag-chips-view', TagChipsView)

/**
 * The Tags row of Properties (`TagsCell`): "Tags" as a value cell's text, the chips trailing beside it. One row stack
 * pinned to the cell, so a chip wider than the card shrinks (and is cut) instead of widening the row (decision 009).
 */
export class TagsCell extends UICollectionViewListCell {
  readonly key = new UILabel()
  readonly chips = new TagChipsView()
  readonly row = new UIStackView([this.key, this.chips])

  constructor() {
    super()
    this.key.font = UIFont.preferredFont('body')
    this.key.textColor = UIColor.label
    this.key.text = 'Tags'
    this.key.setContentHuggingPriority(1000, 'horizontal')
    this.key.setContentCompressionResistancePriority(1000, 'horizontal')
    this.chips.setContentHuggingPriority(1, 'horizontal')
    this.row.axis = 'horizontal'
    this.row.spacing = 16
    this.row.alignment = 'center'
    this.row.translatesAutoresizingMaskIntoConstraints = false
    this.contentView.addSubview(this.row)
    const g = this.contentView.layoutMarginsGuide
    NSLayoutConstraint.activate([
      this.row.leadingAnchor.constraint({ equalTo: g.leadingAnchor }),
      this.row.trailingAnchor.constraint({ equalTo: g.trailingAnchor }),
      this.row.topAnchor.constraint({ equalTo: this.contentView.topAnchor, constant: 8 }),
      this.row.bottomAnchor.constraint({ equalTo: this.contentView.bottomAnchor, constant: -8 }),
      this.contentView.heightAnchor.constraint({ greaterThanOrEqualToConstant: 44 })
    ])
  }

  configure(tags: string[], onChoose: (tag: string) => void): void {
    this.chips.set(tags)
    this.chips.onChoose = onChoose
    this.accessibilityLabel = `Tags: ${tags.join(', ')}`
  }
}
define('skills-tags-cell', TagsCell)

/** The body of the skill or file on the ground: 4 pt above, 24 pt below, full width (`BodyCell`). */
export class BodyCell extends UICollectionViewListCell {
  #content: UIView | null = null

  constructor() {
    super()
    this.backgroundConfiguration = UIBackgroundConfiguration.clear()
  }

  set(view: UIView): void {
    if (this.#content === view) return
    this.#content?.remove()
    pin(view, this.contentView, { top: 4, bottom: 24 })
    this.#content = view
  }
}
define('skills-body-cell', BodyCell)

/** A refused save, above the editor's text (`BannerView`): a list content view on a secondary card, radius 10. */
export class BannerView extends UIView {
  constructor(text: string) {
    super()
    this.backgroundColor = UIColor.secondarySystemBackground
    this.layer.cornerRadius = 10
    this.layer.cornerCurve = 'continuous'
    const c = UIListContentConfiguration.cell()
    c.image = 'exclamationmark.triangle.fill'
    c.imageProperties.tintColor = UIColor.systemRed
    c.text = text
    c.textProperties.font = UIFont.preferredFont('subheadline')
    const content = new UIListContentView()
    content.contentConfiguration = c
    pin(content, this)
    this.accessibilityLabel = `Error: ${text}`
  }
}
define('skills-banner-view', BannerView)

/**
 * The Copied confirmation (`ToastView`): a thick-material capsule 44 pt high holding a list content view (a green
 * `checkmark.circle.fill` and the text in Subheadline semibold). UIKit has no toast; this is the one composed view.
 */
export class ToastView extends UIVisualEffectView {
  constructor(text: string) {
    super()
    this.effect = 'systemThickMaterial'
    this.layer.cornerRadius = 22
    this.layer.cornerCurve = 'continuous'
    this.clipsToBounds = true
    const c = UIListContentConfiguration.cell()
    c.image = 'checkmark.circle.fill'
    c.imageProperties.tintColor = UIColor.systemGreen
    c.text = text
    c.textProperties.font = UIFont.preferredFont('subheadline').withWeight('semibold')
    c.directionalLayoutMargins = { top: 0, bottom: 0 }
    c.imageToTextPadding = 8
    const content = new UIListContentView()
    content.contentConfiguration = c
    content.translatesAutoresizingMaskIntoConstraints = false
    this.contentView.addSubview(content)
    NSLayoutConstraint.activate([
      content.centerYAnchor.constraint({ equalTo: this.contentView.centerYAnchor }),
      content.leadingAnchor.constraint({ equalTo: this.contentView.leadingAnchor, constant: 16 }),
      content.trailingAnchor.constraint({ equalTo: this.contentView.trailingAnchor, constant: -18 }),
      this.heightAnchor.constraint({ equalToConstant: 44 })
    ])
    this.accessibilityLabel = text
  }

  /** Shows the toast 24 pt above `view`'s bottom safe area, announces it, and removes it after 1.6 s. */
  static show(text: string, options: { in: UIView; stays?: boolean }): ToastView {
    const t = new ToastView(text)
    t.translatesAutoresizingMaskIntoConstraints = false
    options.in.addSubview(t)
    NSLayoutConstraint.activate([
      t.centerXAnchor.constraint({ equalTo: options.in.safeAreaLayoutGuide.centerXAnchor }),
      t.bottomAnchor.constraint({ equalTo: options.in.safeAreaLayoutGuide.bottomAnchor, constant: -24 })
    ])
    UIAccessibility.post('announcement', text)
    if (!options.stays) setTimeout(() => t.remove(), 1600)
    return t
  }
}
define('skills-toast-view', ToastView)
