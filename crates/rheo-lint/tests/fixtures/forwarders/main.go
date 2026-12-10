package main

func x(v int) int { return v * 2 }

func f0(v int) int { return f1(v) }

func f1(v int) int { return f2(v) }

func f2(v int) int { return x(v) }

func Total(v int) int { return f0(v) }
