import { NSLayoutConstraint, UIAccessibility, UIFont, UILabel, UIVisualEffectView, type UIView } from 'uikit-lit'

/**
 * A short confirmation at the foot of a view (the design's Copied state): a label on a material capsule, centred over
 * the bottom of `view`'s safe area, announced to assistive technology and gone after 1.6 s. UIKit has no toast; this
 * is the kit's views put together with Auto Layout, as a Swift app would build it.
 */
export abstract class Toast {
  static show(text: string, options: { in: UIView }): UIVisualEffectView {
    const view = options.in
    const platter = new UIVisualEffectView()
    platter.effect = 'systemThickMaterial'
    platter.layer.cornerRadius = 14
    platter.clipsToBounds = true
    platter.translatesAutoresizingMaskIntoConstraints = false
    platter.accessibilityLabel = text
    const label = new UILabel()
    label.text = text
    label.font = UIFont.preferredFont('subheadline').bold()
    label.translatesAutoresizingMaskIntoConstraints = false
    platter.contentView.addSubview(label)
    view.addSubview(platter)
    NSLayoutConstraint.activate([
      label.leadingAnchor.constraint({ equalTo: platter.contentView.leadingAnchor, constant: 18 }),
      label.trailingAnchor.constraint({ equalTo: platter.contentView.trailingAnchor, constant: -18 }),
      label.topAnchor.constraint({ equalTo: platter.contentView.topAnchor, constant: 10 }),
      label.bottomAnchor.constraint({ equalTo: platter.contentView.bottomAnchor, constant: -10 }),
      platter.centerXAnchor.constraint({ equalTo: view.safeAreaLayoutGuide.centerXAnchor }),
      platter.bottomAnchor.constraint({ equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24 })
    ])
    UIAccessibility.post('announcement', text)
    setTimeout(() => platter.remove(), 1600)
    return platter
  }
}
