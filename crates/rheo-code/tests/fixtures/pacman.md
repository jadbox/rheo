# Pacman feature document

A high-level Pacman specification. Each block is one testable feature: claim,
inputs, outputs, acceptance, and the code identifier the generated project
must expose.

Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows
Inputs: a 20x20 grid, arrow keys, a tick loop
Outputs: a runnable maze game with walls, pellets, ghosts, score, win and loss
Acceptance: `walls` runs the generated program and the suite passes

Feature: maze walls
Inputs: maze dimensions
Outputs: border and pillar wall cells
Acceptance: `walls` leaves the border closed and the corridors open

Feature: player move
Inputs: an arrow key direction
Outputs: the next player cell
Acceptance: `move_actor` moves one free cell and stops at walls

Feature: pellets
Inputs: free board cells
Outputs: pellet positions
Acceptance: `spawn_collectibles` places collectibles on free cells away from the actor

Feature: ghosts
Inputs: the player position
Outputs: each ghost's next cell
Acceptance: `advance_adversaries` moves each adversary toward the actor

Feature: collision
Inputs: the player and ghost positions
Outputs: game over state
Acceptance: `resolve_contact` ends the game when an adversary shares the actor cell

Feature: score
Inputs: a collected pellet
Outputs: the updated score
Acceptance: `collect_at_actor` removes the collectible and adds `score_for(1)`

Feature: win and loss
Inputs: the board pellets and ghost contact
Outputs: win or loss state
Acceptance: `goal_met` reports a cleared board and adversary contact is the loss
