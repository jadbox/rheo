fn {step}(head: {point}, dir: {point}, width: i32, height: i32) -> {point} {
    ({wrap}(head.0 + dir.0, width), {wrap}(head.1 + dir.1, height))
}
