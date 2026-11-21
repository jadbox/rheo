# Argument seed lexicon. Exact surfaces only; no stemming, similarity, or
# embeddings. The labeled fields are the record's surface form; the engine
# fixture `tests/gold/argument.rhl` is the oracle.
#
# Format is the same as `html5.lex`:
#   relation "<label>" <predicate>
#   constant <predicate> "<surface>" <constant>
#   element <subject>

relation "claims" asserts
relation "reasons" supports
relation "entails" entails
relation "scope" scopes
relation "holds" holds
relation "refutation" refutes
relation "thesis" thesis_claim
relation "obscures" obscures
relation "manifests" manifests
relation "grounds" grounds
relation "paths" paths

# Subjects: arguments, claims, scopes, theses, grounds, paths, fruits.
element reconstruction
element prasanga
element c_recon_claim
element c_support_regions
element c_metric_not_scene
element c_fluent_hides
element c_unseen_unknown
element c_always_answer_untrusted
element c_room_unknown_not_empty
element c_room_empty
element c_always_answer
element s_provisional
element s_definitive
element t_always_answer
element t_unseen_empty
element g_partial_observation
element p_hallucination
element f_support_map

# Claims.
constant asserts "reconstruction is a claim about a scene" c_recon_claim
constant asserts "a reconstruction must say which regions it supports" c_support_regions
constant asserts "a metric certifies a reconstruction not a scene" c_metric_not_scene
constant asserts "a fluent completion can hide a missing premise" c_fluent_hides
constant asserts "under partial observation an unseen room is unknown" c_unseen_unknown
constant asserts "a model that always answers is not trustworthy under partial observation" c_always_answer_untrusted
constant asserts "the unseen room is unknown not empty" c_room_unknown_not_empty

# Reasons.
constant supports "reconstruction is a claim about a scene" c_recon_claim
constant supports "a metric certifies a reconstruction not a scene" c_metric_not_scene
constant supports "a fluent completion can hide a missing premise" c_fluent_hides
constant supports "under partial observation an unseen room is unknown" c_unseen_unknown
constant supports "the unseen room is unknown not empty" c_room_unknown_not_empty
constant entails "a model that always answers is not trustworthy under partial observation" c_always_answer_untrusted
constant entails "the unseen room is unknown not empty" c_room_unknown_not_empty
constant grounds "partial observation" g_partial_observation
constant paths "hallucination" p_hallucination

# Scope.
constant scopes "provisional" s_provisional
constant scopes "definitive" s_definitive
constant holds "reconstruction is a claim about a scene" c_recon_claim
constant holds "a model that always answers is not trustworthy under partial observation" c_always_answer_untrusted
constant holds "a metric certifies a reconstruction not a scene" c_metric_not_scene
constant holds "under partial observation an unseen room is unknown" c_unseen_unknown
constant holds "the unseen room is unknown not empty" c_room_unknown_not_empty

# Refutation: prasanga names the thesis, it does not assert the negation.
constant refutes "a model that always answers is trustworthy" t_always_answer
constant refutes "an unseen room is empty" t_unseen_empty
constant thesis_claim "a model that always answers" c_always_answer
constant thesis_claim "an unseen room is empty" c_room_empty

# Omission and manifestation.
constant obscures "the room is empty" c_room_empty
constant manifests "support map" f_support_map
