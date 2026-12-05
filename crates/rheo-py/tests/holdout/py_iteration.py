"""S3.3 holdout: Python accumulator and build loops, never used by the corpus."""


def sum_weights(weights):
    total = 0
    for weight in weights:
        total += weight
    return total


def doubled(weights):
    out = []
    for weight in weights:
        out.append(weight * 2)
    return out
