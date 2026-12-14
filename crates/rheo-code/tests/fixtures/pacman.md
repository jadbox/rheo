# Pacman feature document

A high-level Pacman specification. Each block is one testable feature: claim,
inputs, outputs, acceptance, and the code identifier the generated project
must expose.

Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows
Inputs: a 20x20 grid, arrow keys, a tick loop
Outputs: a runnable maze game with walls, pellets, ghosts, score, win and loss
Acceptance: `maze` runs the generated program and the suite passes

Feature: maze walls
Inputs: maze dimensions
Outputs: border and pillar wall cells
Acceptance: `maze` leaves the border closed and the corridors open

Feature: player move
Inputs: an arrow key direction
Outputs: the next player cell
Acceptance: `step` moves one free cell and stops at walls

Feature: pellets
Inputs: free board cells
Outputs: pellet positions
Acceptance: `scatter` places pellets on free cells away from the player

Feature: ghosts
Inputs: the player position
Outputs: each ghost's next cell
Acceptance: `chase` moves each ghost toward the player

Feature: collision
Inputs: the player and ghost positions
Outputs: game over state
Acceptance: `contact` ends the game when a ghost shares the player cell

Feature: score
Inputs: a collected pellet
Outputs: the updated score
Acceptance: `collect` removes the pellet and adds `score_for(1)`

Feature: win and loss
Inputs: the board pellets and ghost contact
Outputs: win or loss state
Acceptance: `won` reports a cleared board and ghost contact is the loss
