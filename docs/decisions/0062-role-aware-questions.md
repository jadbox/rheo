# 0062 — Role-aware dynamic questions

**Status:** Accepted (M evidence, 2026-11-21).
**Context:** “Who was possessed in the story?” refused because the Dune profile
declared only entity salience and one-patient death events. Adding a possession
intent would have repeated the one-off pattern the ask surface exists to avoid.
The fix is schema: events carry roles, and the profile declares relations, cues,
and roles. Questions compile from that declaration.

## Schema

`.rhl` adds `event_role(event, role, entity)`:

```text
pred event_role(event, role, entity).

fact @src("dune:p79") event_role(e_alia_possession, patient, alia).
fact @src("dune:p79") event_role(e_alia_possession, agent, baron_harkonnen).
```

The profile declares each relation in one line:

```text
relation	possession	possession events	possessed|possesses|possession	patient|agent
relation	death	explicit deaths	died|dead|death|killed|kill|slain|murdered|corpse|body|struck|blade|knife|fell|sagged	patient
```

`events.tsv` attests event kind, page, and quote; `roles.tsv` binds roles to
entities. An event with no role refuses. A shared cue across relations refuses.
The first declared role is the patient (the answered entity); later roles are
filters. A single-role relation cannot answer an agent question and refuses
with the role it can answer.

## Compiler

`parse_plan` maps tokens to declared cues; it has no domain branch:

| question | plan |
| --- | --- |
| who was possessed in the story? | possession, role `patient` |
| who possessed Alia? | possession, role `agent`, filter `patient=alia` |
| who was possessed by Baron Harkonnen? | possession, role `patient`, filter `agent=baron_harkonnen` |
| who was possessed and died? | possession ∧ death, role `patient`; intersection |
| who are the main characters and who died? | entity proxy ∧ death; intersection |

Combined relations must select the same role; mixing patient and agent
questions refuses. `--through-page`, `--through-scope`, and `--explain` apply
unchanged. Unknown questions list the declared entities and relations.

## Corpus and gate

`baron_harkonnen` joins the roster. `e_alia_possession` is attested at PDF page
79, scene `s24`, order 24:

```text
Alia had been overwhelmed within, possessed by that cahueit of evil,
the Baron Vladimir Harkonnen.
```

Coverage is now **18 entities / 63 scenes / 7 events**; `narrative.rhl` carries
**327 facts**. The validator checks every event kind, page, scene, order, quote,
and role, compares the full corpus event set with the profile tables, and
compares the role-projected ask rows with the corpus within scope.

Cue candidates remain pre-admission. On the full text, `--explain` for the
acceptance question reports **1 admitted, 13 refused** possession candidates;
the refused set includes metaphor and negation such as “Ghanima possessed this
shattering ability” and “Alia is possessed,” she said. Admission requires an
attested kind, page, and quote; the role binding comes from the attestation.

## Evidence

```text
$ ./rheo-llm ask Children\ of\ Dune.pdf "who was possessed in the story?"
possession events (source-attested; role: patient):
  - Alia — p79 — scope s24 (order 24) — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen" [agent=Baron Harkonnen, patient=Alia]
validation: ok

$ ./rheo-llm ask Children\ of\ Dune.pdf "who possessed Alia?"
  - Baron Harkonnen — p79 — ... [agent=Baron Harkonnen, patient=Alia]

$ ./rheo-llm ask Children\ of\ Dune.pdf "who was possessed and died?"
explicit deaths ... Alia — p185 ...
possession events ... Alia — p79 ...
in both: Alia
validation: ok
```

Scoping is exact: `--through-page 78` gives no possession attestation;
`--through-page 79` and `--through-scope s24` give the Alia row.

```text
$ cargo test --test ask
24 passed
$ cargo test --test dune_narrative -- --nocapture
dune narrative: entities=18 scenes=63 events=7 roles=7 facts=327
$ cargo test --workspace
279 passed
```

## Gate

- acceptance question returns Alia with the p79 quote;
- “who possessed Alia?” returns Baron Harkonnen, not Alia;
- “who was possessed and died?” returns Alia;
- relation, cues, labels, and roles are profile data, not CLI flags;
- zero possession rows without an attestation;
- page and scene scope agree with the corpus;
- unsupported relations refuse.

## Falsifier

“Possessed” still refuses; patient and agent are swapped; a row lacks a
citation; a possession row is admitted without an exact attestation; a domain
concept appears as a CLI flag; a cue is hard-coded outside the profile.

## Boundary

This is not open-domain question answering. It answers the declared relations
of a profile over the declared roster, with role filters and intersections.
Absence of an attestation is not evidence of absence. The reader still proposes
candidates; the exact gate admits only sourced rows. Role projection is
one- and two-role; arbitrary n-ary questions and natural-language quantifiers
remain out of scope.
