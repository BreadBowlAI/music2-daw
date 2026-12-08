// A small three.js game whose music and sound effects are music2 songs, played by @music2/web.
// Move with the arrow keys or WASD, jump with Space. Pick up the five coins and keep away from the
// red ball: as it comes near, the music grows tense, and close by it moves to its fight part.
import { type GameAudio, gameAudio } from "@music2/web";
import * as THREE from "three";
import music from "../audio/music?music2"; // the music: a music2 song, built by the Vite plugin
import sounds from "../audio/sounds?music2"; // the sound effects: a sound bank, one track each

// The scene: the ground, the player (a blue box), the enemy (a red ball) and five coins.
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x88ccee);
scene.add(new THREE.HemisphereLight(0xffffff, 0x446644, 3));
const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.1, 100);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.append(renderer.domElement);

const ground = new THREE.Mesh(new THREE.PlaneGeometry(40, 40), new THREE.MeshLambertMaterial({ color: 0x55aa55 }));
ground.rotation.x = -Math.PI / 2;
scene.add(ground);
const player = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshLambertMaterial({ color: 0x3366ff }));
player.position.set(0, 0.5, 0);
scene.add(player);
const enemy = new THREE.Mesh(new THREE.SphereGeometry(0.6), new THREE.MeshLambertMaterial({ color: 0xdd3333 }));
enemy.position.set(10, 0.6, -10);
scene.add(enemy);
const coins = [
  [-6, -6],
  [6, 6],
  [-9, 5],
  [9, -2],
  [0, -11],
].map(([x, z]) => {
  const coin = new THREE.Mesh(new THREE.TorusGeometry(0.4, 0.12), new THREE.MeshLambertMaterial({ color: 0xffcc00 }));
  coin.position.set(x, 0.8, z);
  scene.add(coin);
  return coin;
});

// The game's state, and its loop: it draws from the first frame on, while the sound loads below.
let audio: GameAudio | null = null; // null until the sound is ready, and in a browser without it
let started = false;
let velocity = 0; // the player's speed upward
let part = "explore"; // the music's part now
let danger = 0; // the game value "danger" the music has, from 0 to 1
let hurt = 0; // seconds until the enemy can hit again
let won = false;
const keys = new Set<string>(); // the keys held
const clock = new THREE.Clock();

renderer.setAnimationLoop(() => {
  const dt = Math.min(clock.getDelta(), 0.05);
  if (started) update(dt);
  camera.position.set(player.position.x, 9, player.position.z + 11);
  camera.lookAt(player.position);
  renderer.render(scene, camera);
});

// The sound: both songs open at once, and each sound effect is made ready to play at once. The
// music loops its first part, explore, until the game moves it. The camera (above) is about 14
// units from the player: a sound played in 3D that near, or nearer, plays at its own level, as loud
// as one played without a position; twice as far, half as loud. A browser that can't play music2
// (an old one, with no AudioWorklet) refuses, and the game plays on without sound.
try {
  audio = await gameAudio({ music, sounds, refDistance: 15 });
  // A game that also uses three.js's own audio shares music2's context first:
  // THREE.AudioContext.setContext(audio.context);
  audio.ears(camera); // the player hears from the camera, in 3D
} catch (e) {
  console.warn("The game plays without sound:", e);
}

// Browsers start sound only from a click, a key press or a tap's end: so the game starts from one.
// The button is disabled ("Loading…", in index.html) until the sound is ready, or refused.
const start = document.querySelector("#start") as HTMLButtonElement;
start.textContent = "Play";
start.disabled = false;
start.addEventListener("click", async () => {
  await audio?.start();
  await audio?.music?.play(); // from its first part, explore, looping it
  start.remove();
  started = true;
});

// The jump.
addEventListener("keydown", (e) => {
  keys.add(e.code);
  if (started && e.code === "Space" && player.position.y <= 0.5) {
    velocity = 8;
    audio?.play("jump", { vary: 0.05 }); // a little different each time
  }
});
addEventListener("keyup", (e) => keys.delete(e.code));

function update(dt: number) {
  // Move, jump and fall.
  const step = 7 * dt;
  if (keys.has("ArrowLeft") || keys.has("KeyA")) player.position.x -= step;
  if (keys.has("ArrowRight") || keys.has("KeyD")) player.position.x += step;
  if (keys.has("ArrowUp") || keys.has("KeyW")) player.position.z -= step;
  if (keys.has("ArrowDown") || keys.has("KeyS")) player.position.z += step;
  velocity -= 25 * dt;
  player.position.y = Math.max(0.5, player.position.y + velocity * dt);

  // The enemy rolls toward the player, until the player wins.
  if (!won) {
    const toward = player.position.clone().sub(enemy.position).setY(0);
    if (toward.length() > 0.1) enemy.position.addScaledVector(toward.normalize(), 2.5 * dt);
  }

  // Danger: 0 when the enemy is 12 or more away, 1 when it touches the player. The music's drums
  // follow it, moved there over a quarter of a second.
  const distance = enemy.position.distanceTo(player.position);
  const now = won ? 0 : THREE.MathUtils.clamp(1 - distance / 12, 0, 1);
  if (Math.abs(now - danger) > 0.02) {
    danger = now;
    audio?.music?.set("danger", danger, { over: 0.25 });
  }
  // Close by, the music moves to its fight part; far away, back to explore. Each move waits for
  // the next bar line, so it sounds like music.
  const next = danger > 0.6 ? "fight" : "explore";
  if (next !== part) {
    part = next;
    audio?.music?.to(part, { at: "bar" });
  }

  // The enemy hits: a thud from where the player is, and the player is knocked back.
  hurt -= dt;
  if (!won && distance < 1.1 && hurt <= 0) {
    audio?.play("hit", { at: player });
    player.position.add(player.position.clone().sub(enemy.position).setY(0).normalize().multiplyScalar(3));
    hurt = 1;
  }

  // Coins: picked up when the player touches one. The last one wins.
  for (const coin of coins) {
    coin.rotation.y += 3 * dt;
    if (coin.visible && coin.position.distanceTo(player.position) < 1.2) {
      coin.visible = false;
      audio?.play("coin");
      if (coins.every((c) => !c.visible)) win();
    }
  }
}

function win() {
  won = true;
  audio?.music?.stinger("win", { at: "bar" }); // over the music, from the next bar line
  audio?.play("explosion", { at: enemy }); // in 3D, from where the enemy is
  enemy.visible = false;
}

// For your browser's console, and for music2's own test of this game (e2e/web-game.mjs).
Object.assign(globalThis, { game: { audio, player, enemy, coins, camera } });
