# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```

```rheo-form paper
slots: title: term required, thesis: claim required, body: paragraph* required, conclusion: claim required
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: thesis => finding; conclusion => finding
cardinality: body.paragraphs = 4
renderer: paper_sections
```
