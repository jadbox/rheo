import { test } from "node:test";
import assert from "node:assert/strict";
import { place, turn, winner, hasWinner, render } from "./game.ts";

test("a row wins", () => {
  const board: string[] = Array(9).fill(" ");
  assert.equal(place(board, 0, "X"), true);
  assert.equal(place(board, 1, "X"), true);
  assert.equal(place(board, 2, "X"), true);
  assert.equal(winner(board), "X");
  assert.equal(hasWinner(board), true);
  assert.equal(place(board, 2, "O"), false);
  assert.equal(turn("X"), "O");
  assert.ok(render(board).startsWith("X X X"));
});
