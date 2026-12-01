import { NSAttributedString, NSMutableAttributedString, NSMutableParagraphStyle, NSTextTab, UIColor, UIFont, UILabel, UITextView, define } from 'uikit-lit'

/**
 * A file as source (story 002, decision 009): every line numbered, on the reading ground with no card. A line too long
 * for the column wraps under itself (a hanging indent past the gutter) and keeps its number; the gutter is as wide as
 * the largest number. One non-editable, selectable text view in SF Mono 15.
 */
export class SourceView extends UITextView {
  constructor(text: string, options: { accessibilityLabel: string }) {
    super()
    this.isEditable = false
    this.isSelectable = true
    this.isScrollEnabled = false
    this.backgroundColor = UIColor.clear
    this.textContainerInset = { top: 0, left: 0, bottom: 0, right: 0 }
    this.textContainer.lineFragmentPadding = 0
    this.accessibilityLabel = options.accessibilityLabel
    this.attributedText = SourceView.numbered(text)
  }

  static numbered(text: string): NSAttributedString {
    const font = UIFont.monospacedSystemFont(15)
    const lines = text.replace(/\r\n/g, '\n').split('\n')
    const digits = String(lines.length).length
    const probe = new UILabel()
    probe.attributedText = new NSAttributedString('8'.repeat(digits), { font })
    const gutter = Math.ceil(probe.sizeThatFits({ width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY }).width) + 12
    const style = new NSMutableParagraphStyle({ headIndent: gutter, firstLineHeadIndent: 0, tabStops: [new NSTextTab('natural', gutter)], lineBreakMode: 'byCharWrapping' })
    const out = new NSMutableAttributedString()
    lines.forEach((line, i) => {
      out.append(new NSAttributedString(`${i + 1}\t`, { font, foregroundColor: UIColor.tertiaryLabel, paragraphStyle: style }))
      out.append(new NSAttributedString(i < lines.length - 1 ? `${line}\n` : line, { font, foregroundColor: UIColor.label, paragraphStyle: style }))
    })
    return out
  }
}
define('skills-source-view', SourceView)
