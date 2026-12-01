import {
  NSAttributedString,
  NSMutableAttributedString,
  NSMutableParagraphStyle,
  NSTextTab,
  UIColor,
  UIFont,
  UILabel,
  UIScrollView,
  UIStackView,
  UIView,
  define,
  type NSAttributes
} from 'uikit-lit'
import { HostBridge } from '../App/HostBridge'
import { blocksOf, spansOf } from '../lib/skill'

/** The fonts the reading views use (`Fonts` in MarkdownView.swift). */
export const Fonts = {
  style: (s: Parameters<typeof UIFont.preferredFont>[0]) => UIFont.preferredFont(s),
  styleWeight: (s: Parameters<typeof UIFont.preferredFont>[0], weight: Parameters<typeof UIFont.systemFont>[1]) => UIFont.systemFont(UIFont.preferredFont(s).pointSize, weight),
  get mono() {
    return UIFont.monospacedSystemFont(15)
  },
  get monoDigits() {
    return UIFont.monospacedDigitSystemFont(15)
  }
}

/** The font with the italic trait added (UIFontDescriptor.withSymbolicTraits). */
function italic(font: UIFont): UIFont {
  const d = font.fontDescriptor.withSymbolicTraits([...font.fontDescriptor.symbolicTraits, 'traitItalic'])
  return d ? UIFont.fontWithDescriptor(d, 0) : font
}

/** Inline runs: **strong**, *emphasis*, `code` (on quaternary fill) and https:// links in the tint. */
export function inlineMarkdown(s: string, font: UIFont, color: UIColor = UIColor.label): NSAttributedString {
  const out = new NSMutableAttributedString()
  for (const span of spansOf(s)) {
    const a: NSAttributes = { font, foregroundColor: color }
    if (span.kind === 'strong') a.font = font.bold()
    if (span.kind === 'em') a.font = italic(font)
    if (span.kind === 'code') {
      a.font = UIFont.monospacedSystemFont(font.pointSize * 0.9)
      a.backgroundColor = UIColor.quaternarySystemFill
    }
    if (span.kind === 'link') {
      a.link = span.text
      a.foregroundColor = UIColor.tintColor
    }
    out.append(new NSAttributedString(span.text, a))
  }
  return out
}

/** A label that wraps by word, breaking inside a word only when the word alone is wider than the line (decision 009). */
export function wrappingLabel(text: NSAttributedString): UILabel {
  const l = new UILabel()
  l.attributedText = text
  l.numberOfLines = 0
  l.lineBreakMode = 'byWordWrapping'
  l.setContentCompressionResistancePriority(250, 'horizontal')
  return l
}

/**
 * Rendered Markdown (`MarkdownView.swift`): a vertical stack of wrapping labels — Title 2 bold, Title 3 semibold and
 * Headline headings, Body paragraphs, bullets with a hanging indent — and code blocks and tables in a `ScrollBox`. A
 * label's links are not tappable in UIKit; a tap on a paragraph with a link opens it through the host.
 */
export class MarkdownView extends UIStackView {
  constructor(text: string) {
    super()
    this.axis = 'vertical'
    this.alignment = 'fill'
    this.spacing = 12
    for (const b of blocksOf(text)) {
      switch (b.kind) {
        case 'heading': {
          const font = b.level === 1 ? Fonts.styleWeight('title2', 'bold') : b.level === 2 ? Fonts.styleWeight('title3', 'semibold') : Fonts.style('headline')
          const l = wrappingLabel(inlineMarkdown(b.text, font))
          l.accessibilityTraits = ['header']
          const last = this.arrangedSubviews.at(-1)
          if (b.level > 1 && last) this.setCustomSpacing(18, { after: last })
          this.addArrangedSubview(l)
          break
        }
        case 'paragraph':
          this.addArrangedSubview(MarkdownView.linked(wrappingLabel(inlineMarkdown(b.text, Fonts.style('body'))), b.text))
          break
        case 'bullets': {
          const list = new UIStackView()
          list.axis = 'vertical'
          list.spacing = 6
          for (const item of b.items) {
            const para = new NSMutableParagraphStyle({ headIndent: 20, tabStops: [new NSTextTab('left', 20)], lineBreakMode: 'byWordWrapping' })
            const s = new NSMutableAttributedString()
            s.append(new NSAttributedString('•\t', { font: Fonts.style('body'), foregroundColor: UIColor.secondaryLabel, paragraphStyle: para }))
            const rest = inlineMarkdown(item, Fonts.style('body'))
            for (const run of rest.runs) s.append(new NSAttributedString(run.text, { ...run.attributes, paragraphStyle: para }))
            list.addArrangedSubview(MarkdownView.linked(wrappingLabel(s), item))
          }
          this.addArrangedSubview(list)
          break
        }
        case 'code':
          this.addArrangedSubview(new ScrollBox(b.text))
          break
        case 'table':
          this.addArrangedSubview(new ScrollBox([b.head, b.head.map(() => '---'), ...b.rows].map((r) => `| ${r.join(' | ')} |`).join('\n')))
          break
      }
    }
  }

  /** A paragraph with an address opens it through the host when tapped. */
  private static linked(label: UILabel, source: string): UILabel {
    const link = spansOf(source).find((s) => s.kind === 'link')?.text
    if (link) label.addEventListener('click', () => HostBridge.openLink(link))
    return label
  }
}
define('skills-markdown-view', MarkdownView)

/**
 * A code block or table (`ScrollBox`): a monospaced 15 pt label at its natural width inside a horizontal
 * `UIScrollView`, on a secondary background, radius 8, 12 pt inside; it scrolls sideways in its box (decision 009). The
 * reference sizes the label with the scroll view's content layout guide; the kit's scroll view takes `contentSize`
 * from the label's fitting size, measured when the box is laid out.
 */
export class ScrollBox extends UIView {
  readonly scrollView = new UIScrollView()
  readonly label = new UILabel()
  #measured = -1
  #frame = 0
  // The box is as tall as one unwrapped label: without it the label's wrapped height would size the box.
  readonly #height = this.heightAnchor.constraint({ equalToConstant: 44 })
  // Measured on the next frame: measuring changes the content size, which the observer would otherwise see in a loop.
  readonly #observer = new ResizeObserver(() => {
    cancelAnimationFrame(this.#frame)
    this.#frame = requestAnimationFrame(() => this.measure())
  })

  constructor(text: string) {
    super()
    this.backgroundColor = UIColor.secondarySystemBackground
    this.layer.cornerRadius = 8
    this.layer.cornerCurve = 'continuous'
    this.clipsToBounds = true
    this.label.font = Fonts.mono
    this.label.textColor = UIColor.label
    this.label.numberOfLines = 0
    this.label.lineBreakMode = 'byClipping'
    this.label.text = text
    this.label.accessibilityLabel = `Scrolls sideways: ${text}`
    this.scrollView.showsHorizontalScrollIndicator = true
    this.scrollView.showsVerticalScrollIndicator = false
    this.scrollView.contentInset = { top: 12, left: 12, bottom: 12, right: 12 }
    this.scrollView.addSubview(this.label)
    this.addSubview(this.scrollView)
    this.#height.isActive = true
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#observer.observe(this)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#observer.disconnect()
  }

  measure(): void {
    if (this.clientWidth === 0) return
    const size = this.label.sizeThatFits({ width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY })
    const width = Math.max(Math.ceil(size.width), this.clientWidth - 24)
    if (width === this.#measured) return
    this.#measured = width
    this.scrollView.contentSize = { width, height: Math.ceil(size.height) }
    this.#height.constant = Math.ceil(size.height) + 24
  }
}
define('skills-scroll-box', ScrollBox)

/**
 * Source (`SourceLinesView`): one row per line, the number in monospaced digits (secondary, right-aligned, as wide as
 * the largest number, hidden from assistive technology) and the line in SF Mono 15, wrapping at any character.
 */
export class SourceLinesView extends UIStackView {
  constructor(text: string) {
    super()
    this.axis = 'vertical'
    this.spacing = 2
    const lines = text.split('\n')
    const digits = String(lines.length).length
    const probe = new UILabel()
    probe.font = Fonts.monoDigits
    probe.text = '0'
    const gutter = Math.ceil(probe.sizeThatFits({ width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY }).width * digits) + 2
    lines.forEach((line, i) => {
      const row = new UIStackView()
      row.axis = 'horizontal'
      row.alignment = 'firstBaseline'
      row.spacing = 12
      const n = new UILabel()
      n.font = Fonts.monoDigits
      n.textColor = UIColor.secondaryLabel
      n.textAlignment = 'right'
      n.text = String(i + 1)
      n.isAccessibilityElement = false
      n.setContentHuggingPriority(1000, 'horizontal')
      NSLayoutConstraintLite.width(n, gutter)
      const t = new UILabel()
      t.font = Fonts.mono
      t.textColor = UIColor.label
      t.numberOfLines = 0
      t.lineBreakMode = 'byCharWrapping'
      t.text = line === '' ? ' ' : line
      t.setContentCompressionResistancePriority(250, 'horizontal')
      row.addArrangedSubview(n)
      row.addArrangedSubview(t)
      this.addArrangedSubview(row)
    })
  }
}
define('skills-source-lines-view', SourceLinesView)

/** `view.widthAnchor.constraint(equalToConstant:)`, activated. */
const NSLayoutConstraintLite = {
  width(view: UIView, width: number): void {
    view.widthAnchor.constraint({ equalToConstant: width }).isActive = true
  }
}
