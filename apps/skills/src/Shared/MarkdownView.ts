import {
  NSAttributedString,
  NSMutableAttributedString,
  NSMutableParagraphStyle,
  NSTextTab,
  UIAction,
  UIColor,
  UIFont,
  UILabel,
  UIScrollView,
  UIStackView,
  UITextView,
  define,
  type NSAttributes,
  type UITextItem,
  type UITextViewDelegate
} from 'uikit-lit'
import { blocksOf, spansOf, type Block } from '../lib/skill'
import { HostBridge } from '../App/HostBridge'

/**
 * A block of text wider than its column (a fenced code block, a table): one label at its natural width inside a
 * horizontal `UIScrollView`, so it scrolls sideways in its own box and never widens the page (decision 009). The
 * content size is the label's fitting size, measured whenever the box is laid out (a box first laid out while hidden
 * measures nothing, so it measures again when it gets a size).
 */
export class WideTextView extends UIScrollView {
  readonly label = new UILabel()
  #measuredWidth = -1
  readonly #observer = new ResizeObserver(() => this.measure())

  constructor(text: NSAttributedString, options: { accessibilityLabel: string }) {
    super()
    this.label.numberOfLines = 0
    this.label.lineBreakMode = 'byClipping'
    this.label.attributedText = text
    this.showsVerticalScrollIndicator = false
    this.backgroundColor = UIColor.tertiarySystemFill
    this.layer.cornerRadius = 8
    this.contentInset = { top: 10, left: 12, bottom: 10, right: 12 }
    this.accessibilityLabel = options.accessibilityLabel
    this.addSubview(this.label)
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#observer.observe(this)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#observer.disconnect()
  }

  /** The label's natural size is the content size (UIScrollView.contentSize). */
  measure(): void {
    if (this.clientWidth === 0) return
    const size = this.label.sizeThatFits({ width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY })
    if (size.width === this.#measuredWidth) return
    this.#measuredWidth = size.width
    this.contentSize = { width: Math.ceil(size.width), height: Math.ceil(size.height) }
  }
}
define('skills-wide-text-view', WideTextView)

/**
 * The reading view of a Markdown file (story 002): headings, paragraphs and bullet lists as non-editable text views
 * (selectable, links open through the host), and code blocks and tables in their own sideways-scrolling boxes. Built
 * from the kit's views only; the blocks come from `blocksOf` in lib/skill.ts. Long unbroken words wrap inside their
 * text view (UITextView breaks anywhere when a word is wider than its line).
 */
export class MarkdownView extends UIStackView implements UITextViewDelegate {
  constructor(markdown: string) {
    super()
    this.axis = 'vertical'
    this.spacing = 12
    this.alignment = 'fill'
    for (const block of blocksOf(markdown)) this.addArrangedSubview(this.view(block))
    if (this.arrangedSubviews.length === 0) {
      const empty = new UILabel()
      empty.text = 'Empty'
      empty.textColor = UIColor.secondaryLabel
      this.addArrangedSubview(empty)
    }
  }

  private view(block: Block): HTMLElement {
    switch (block.kind) {
      case 'heading': {
        const font = block.level === 1 ? UIFont.preferredFont('title2').bold() : block.level === 2 ? UIFont.preferredFont('title3').bold() : UIFont.preferredFont('headline')
        return this.textView(MarkdownView.inline(block.text, font), { heading: block.level })
      }
      case 'paragraph':
        return this.textView(MarkdownView.inline(block.text, UIFont.preferredFont('body')))
      case 'bullets': {
        const text = new NSMutableAttributedString()
        const style = new NSMutableParagraphStyle({ headIndent: 18, firstLineHeadIndent: 0, tabStops: [new NSTextTab('natural', 18)], paragraphSpacing: 4 })
        block.items.forEach((item, i) => {
          text.append(new NSAttributedString(`•\t`, { font: UIFont.preferredFont('body'), paragraphStyle: style }))
          text.append(MarkdownView.inline(item, UIFont.preferredFont('body'), style))
          if (i < block.items.length - 1) text.append(new NSAttributedString('\n', { paragraphStyle: style }))
        })
        return this.textView(text)
      }
      case 'code':
        return new WideTextView(new NSAttributedString(block.text, { font: UIFont.monospacedSystemFont(15) }), { accessibilityLabel: 'Code' })
      case 'table':
        return new WideTextView(MarkdownView.table(block.head, block.rows), { accessibilityLabel: 'Table' })
    }
  }

  private textView(text: NSAttributedString, options: { heading?: number } = {}): UITextView {
    const view = new UITextView()
    view.isEditable = false
    view.isSelectable = true
    view.isScrollEnabled = false
    view.backgroundColor = UIColor.clear
    view.textContainerInset = { top: 0, left: 0, bottom: 0, right: 0 }
    view.textContainer.lineFragmentPadding = 0
    view.attributedText = text
    view.delegate = this
    if (options.heading) view.accessibilityTraits = ['header']
    return view
  }

  /** Inline runs: **strong**, *emphasis*, `code` and bare https:// addresses (links). Nothing is HTML. */
  static inline(text: string, font: UIFont, paragraphStyle?: NSMutableParagraphStyle): NSAttributedString {
    const out = new NSMutableAttributedString()
    for (const span of spansOf(text)) {
      const attributes: NSAttributes = { font, foregroundColor: UIColor.label }
      if (paragraphStyle) attributes.paragraphStyle = paragraphStyle
      switch (span.kind) {
        case 'strong':
          attributes.font = font.bold()
          break
        case 'em':
          attributes.font = MarkdownView.italic(font)
          break
        case 'code':
          attributes.font = UIFont.monospacedSystemFont(font.pointSize * 0.9)
          attributes.backgroundColor = UIColor.tertiarySystemFill
          break
        case 'link':
          attributes.link = span.text
          delete attributes.foregroundColor
          break
        case 'text':
          break
      }
      out.append(new NSAttributedString(span.text, attributes))
    }
    return out
  }

  /** The font with the italic trait added (UIFontDescriptor.withSymbolicTraits), or the font when it has none. */
  private static italic(font: UIFont): UIFont {
    const descriptor = font.fontDescriptor.withSymbolicTraits([...font.fontDescriptor.symbolicTraits, 'traitItalic'])
    return descriptor ? UIFont.fontWithDescriptor(descriptor, 0) : font
  }

  /** A table as text: one paragraph per row, columns at tab stops as wide as their widest cell, the header bold. */
  static table(head: string[], rows: string[][]): NSAttributedString {
    const body = UIFont.preferredFont('subheadline')
    const bold = body.bold()
    const columns = Math.max(head.length, ...rows.map((r) => r.length))
    const widths: number[] = []
    for (let c = 0; c < columns; c++) {
      const cells = [new NSAttributedString(head[c] ?? '', { font: bold }), ...rows.map((r) => new NSAttributedString(r[c] ?? '', { font: body }))]
      widths.push(Math.max(...cells.map((cell) => MarkdownView.width(cell))))
    }
    const gap = 20
    const stops: NSTextTab[] = []
    let x = 0
    for (let c = 0; c < columns - 1; c++) {
      x += (widths[c] ?? 0) + gap
      stops.push(new NSTextTab('natural', x))
    }
    const style = new NSMutableParagraphStyle({ tabStops: stops, paragraphSpacing: 6 })
    const text = new NSMutableAttributedString()
    const row = (cells: string[], font: UIFont, last: boolean): void => {
      const line = Array.from({ length: columns }, (_, c) => cells[c] ?? '').join('\t')
      text.append(new NSAttributedString(last ? line : `${line}\n`, { font, paragraphStyle: style, foregroundColor: UIColor.label }))
    }
    row(head, bold, rows.length === 0)
    rows.forEach((r, i) => row(r, body, i === rows.length - 1))
    return text
  }

  private static width(text: NSAttributedString): number {
    const label = new UILabel()
    label.attributedText = text
    return label.sizeThatFits({ width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY }).width
  }

  // MARK: - UITextViewDelegate (links open in the host, never in this frame)

  primaryActionFor(_textView: UITextView, textItem: UITextItem, _defaultAction: UIAction): UIAction | null {
    const link = textItem.link
    if (link === null) return null
    return new UIAction({ title: 'Open Link', image: 'safari', handler: () => HostBridge.openLink(link) })
  }
}
define('skills-markdown-view', MarkdownView)
