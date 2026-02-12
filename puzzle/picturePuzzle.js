const board = document.getElementById("board");
const shuffleBtn = document.getElementById("shuffleBtn");
const hintBtn = document.getElementById("hintBtn");
const overlay = document.getElementById("overlay");
const overlayImg = document.getElementById("overlayImg");

let size = 4;
let total = size * size;
let tiles = [];
let emptyIndex = total - 1;
let shuffled = false;

let images = Array.from({ length: 11 }, (_, i) => `${i + 1}.png`);
let currentImage = 0;

/* ---------- CREATE BOARD ---------- */

function createBoard() {
  tiles = [];
  for (let i = 0; i < total; i++) {
    tiles.push(i);
  }
  emptyIndex = total - 1;
  renderBoard();
}

/* ---------- RENDER ---------- */

function renderBoard() {
  board.innerHTML = "";

  for (let i = 0; i < total; i++) {
    const tile = document.createElement("div");
    tile.classList.add("tile");

    const value = tiles[i];

    if (value !== total - 1) {
      let x = (value % 4) * -27;
      let y = Math.floor(value / 4) * -27;

      tile.style.backgroundImage =
        `url('../assets/images/puzzle/${images[currentImage]}')`;

      tile.style.backgroundPosition = `${x}px ${y}px`;
    } else {
      tile.classList.add("empty");
    }

    tile.addEventListener("click", () => moveTile(i));
    board.appendChild(tile);
  }
}

/* ---------- MOVE ---------- */

function moveTile(index) {
  const row = Math.floor(emptyIndex / 4);
  const col = emptyIndex % 4;

  const neighbors = [];

  if (row > 0) neighbors.push(emptyIndex - 4);
  if (row < 3) neighbors.push(emptyIndex + 4);
  if (col > 0) neighbors.push(emptyIndex - 1);
  if (col < 3) neighbors.push(emptyIndex + 1);

  if (neighbors.includes(index)) {
    [tiles[index], tiles[emptyIndex]] =
      [tiles[emptyIndex], tiles[index]];

    emptyIndex = index;
    renderBoard();
    checkSolved();
  }
}

/* ---------- SHUFFLE ---------- */

function shuffle() {
  let moves = 300;

  while (moves--) {
    const row = Math.floor(emptyIndex / 4);
    const col = emptyIndex % 4;

    const neighbors = [];

    if (row > 0) neighbors.push(emptyIndex - 4);
    if (row < 3) neighbors.push(emptyIndex + 4);
    if (col > 0) neighbors.push(emptyIndex - 1);
    if (col < 3) neighbors.push(emptyIndex + 1);

    const rand = neighbors[Math.floor(Math.random() * neighbors.length)];

    [tiles[rand], tiles[emptyIndex]] =
      [tiles[emptyIndex], tiles[rand]];

    emptyIndex = rand;
  }

  renderBoard();
}

/* ---------- CHECK SOLVED ---------- */

function checkSolved() {
  for (let i = 0; i < total; i++) {
    if (tiles[i] !== i) return;
  }
  winAnimation();
  shuffled = false;
}

/* ---------- SOLVE ---------- */

function solve() {
  createBoard();
  shuffled = false;
}

/* ---------- BUTTONS ---------- */

shuffleBtn.addEventListener("click", () => {
  if (!shuffled) {
    shuffle();
    shuffled = true;
  } else {
    solve();
  }
});

hintBtn.addEventListener("mousedown", () => {
  overlay.style.display = "block";
  overlayImg.src =
    `../assets/images/puzzle/${images[currentImage]}`;
});

hintBtn.addEventListener("mouseup", () => {
  overlay.style.display = "none";
});

document.getElementById("prevImg").onclick = () => {
  currentImage = (currentImage + 10) % 11;
  createBoard();
};

document.getElementById("nextImg").onclick = () => {
  currentImage = (currentImage + 1) % 11;
  createBoard();
};

/* ---------- WIN ANIMATION ---------- */

function winAnimation() {
  const container = document.querySelector(".puzzle");

  const solvedOverlay = document.createElement("div");
  solvedOverlay.style.position = "absolute";
  solvedOverlay.style.top = "31px";
  solvedOverlay.style.left = "11px";
  solvedOverlay.style.width = "108px";
  solvedOverlay.style.height = "108px";
  solvedOverlay.style.backgroundImage =
    `url('../assets/images/puzzle/${images[currentImage]}')`;
  solvedOverlay.style.backgroundSize = "108px 108px";
  solvedOverlay.style.opacity = "0";
  solvedOverlay.style.transition = "opacity 0.6s ease";
  solvedOverlay.style.zIndex = "40";

  const winText = document.createElement("div");
  winText.innerText = "You Win!!";
  winText.style.position = "absolute";
  winText.style.top = "31px";
  winText.style.left = "11px";
  winText.style.width = "108px";
  winText.style.height = "108px";
  winText.style.display = "flex";
  winText.style.alignItems = "center";
  winText.style.justifyContent = "center";
  winText.style.fontSize = "16px";
  winText.style.fontWeight = "600";
  winText.style.color = "white";
  winText.style.textShadow = "0 0 6px rgba(0,0,0,0.6)";
  winText.style.opacity = "0";
  winText.style.transition = "opacity 0.6s ease";
  winText.style.zIndex = "50";

  container.appendChild(solvedOverlay);
  container.appendChild(winText);

  setTimeout(() => {
    solvedOverlay.style.opacity = "1";
    winText.style.opacity = "1";
  }, 10);

  setTimeout(() => {
    solvedOverlay.remove();
    winText.remove();
  }, 2500);
}

/* ---------- INIT ---------- */

createBoard();
