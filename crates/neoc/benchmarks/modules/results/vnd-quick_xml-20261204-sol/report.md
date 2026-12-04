# vnd:quick_xml

Original source.

Decode 128 repeated XML elements with attributes and two child elements. Guard checks exact decoded UTF-8 entity text. Setup checks malformed XML and the invalid UTF-8 byte offset.

ContentVisitor::visit_map accounted for seven CPU leaves in the 128-element decoding workload. Its first insertion for each child/attribute did a get_mut and then a separate insert.

Use serde_json map entries to combine lookup and insertion. Keep XML parsing, repeated-value promotion, document order, text aggregation and diagnostics.

Top exclusive CPU weights across 197 recorded samples were `[unresolved]` 18.3%, `core::str::converts::from_utf8` 7.6%, `<neoc_vm_vnd_quick_xml::ContentVisitor as serde_core::de::Visitor>::visit_map::<quick_xml::de::map::ElementMapAccess<quick_xml::de::SliceReader, quick_xml::de::resolver::PredefinedEntityResolver>>` 4.2%.

## Paired measurements

- First candidate scored review, +2.40% (6/7), guard +1.08%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-repeated-elements | 632 | 155.304 | 154.553 | +2.40% |
  | decode-entities | 7,702 | 12.549 | 12.430 | +1.08% |

- First integrated binary scored review, +0.71% (5/7), guard +0.48%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-repeated-elements | 585 | 166.555 | 166.455 | +0.71% |
  | decode-entities | 7,325 | 13.005 | 12.966 | +0.48% |


The identical-binary control scored stable (decode-repeated-elements -1.11%, decode-entities -0.30%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-quick_xml.luau)
