// CamGuard landing page: lightweight Three.js hero scene, card tilt and scroll reveal.

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

// ---------------------------------------------------------------------------
// 3D hero scene
// ---------------------------------------------------------------------------
async function initScene() {
  const canvas = document.getElementById("scene");
  if (!canvas) return;

  let THREE;
  try {
    THREE = await import("three");
  } catch {
    canvas.style.display = "none";
    return;
  }

  let renderer;
  try {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance" });
  } catch {
    canvas.style.display = "none";
    return;
  }
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(42, 1, 0.1, 100);
  camera.position.set(0, 0.1, 7.4);

  const root = new THREE.Group();
  scene.add(root);

  // Core: a polished, faceted "lens" body with a glowing wireframe shell.
  const coreMat = new THREE.MeshStandardMaterial({
    color: 0x0e7490,
    emissive: 0x0b4a6f,
    emissiveIntensity: 0.7,
    metalness: 0.85,
    roughness: 0.22,
    flatShading: true,
  });
  const core = new THREE.Mesh(new THREE.IcosahedronGeometry(1.15, 1), coreMat);
  root.add(core);

  const shell = new THREE.Mesh(
    new THREE.IcosahedronGeometry(1.52, 1),
    new THREE.MeshBasicMaterial({ color: 0x38bdf8, wireframe: true, transparent: true, opacity: 0.22 })
  );
  root.add(shell);

  // Lens ring around the core.
  const ringMat = new THREE.MeshStandardMaterial({
    color: 0x22d3ee,
    emissive: 0x22d3ee,
    emissiveIntensity: 1.6,
    metalness: 0.4,
    roughness: 0.25,
  });
  const ring = new THREE.Mesh(new THREE.TorusGeometry(1.95, 0.045, 20, 140), ringMat);
  ring.rotation.x = Math.PI / 2.35;
  root.add(ring);

  const ring2 = new THREE.Mesh(
    new THREE.TorusGeometry(2.55, 0.018, 16, 160),
    new THREE.MeshStandardMaterial({ color: 0xa78bfa, emissive: 0xa78bfa, emissiveIntensity: 1.2, metalness: 0.3, roughness: 0.4 })
  );
  ring2.rotation.x = Math.PI / 1.75;
  ring2.rotation.y = 0.5;
  root.add(ring2);

  // Orbiting satellite nodes.
  const nodeMat = new THREE.MeshStandardMaterial({ color: 0x5eead4, emissive: 0x2dd4bf, emissiveIntensity: 1.4, roughness: 0.3 });
  const nodes = [];
  for (let i = 0; i < 5; i += 1) {
    const node = new THREE.Mesh(new THREE.IcosahedronGeometry(0.11, 0), nodeMat);
    const angle = (i / 5) * Math.PI * 2;
    node.position.set(Math.cos(angle) * 2.55, Math.sin(angle * 1.3) * 0.65, Math.sin(angle) * 2.55);
    root.add(node);
    nodes.push({ mesh: node, angle, speed: 0.14 + i * 0.035, radius: 2.55, tilt: 0.35 + i * 0.08 });
  }

  // Ambient particle field.
  function makePoints(count, radius, size, color, opacity) {
    const positions = new Float32Array(count * 3);
    for (let i = 0; i < count; i += 1) {
      const r = radius * Math.cbrt(Math.random());
      const theta = Math.random() * Math.PI * 2;
      const phi = Math.acos(2 * Math.random() - 1);
      positions[i * 3] = r * Math.sin(phi) * Math.cos(theta);
      positions[i * 3 + 1] = r * Math.sin(phi) * Math.sin(theta) * 0.7;
      positions[i * 3 + 2] = r * Math.cos(phi);
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    return new THREE.Points(
      geo,
      new THREE.PointsMaterial({ color, size, transparent: true, opacity, sizeAttenuation: true, depthWrite: false })
    );
  }
  const particlesA = makePoints(420, 9, 0.045, 0x67e8f9, 0.7);
  const particlesB = makePoints(260, 11, 0.06, 0xa78bfa, 0.55);
  scene.add(particlesA, particlesB);

  // Lights.
  scene.add(new THREE.AmbientLight(0x64748b, 1.4));
  const tealLight = new THREE.PointLight(0x22d3ee, 55, 30);
  tealLight.position.set(4, 3.5, 5);
  scene.add(tealLight);
  const violetLight = new THREE.PointLight(0xa78bfa, 40, 30);
  violetLight.position.set(-5, -2.5, 4);
  scene.add(violetLight);
  const keyLight = new THREE.DirectionalLight(0xf8fafc, 1.2);
  keyLight.position.set(2, 5, 6);
  scene.add(keyLight);

  // Pointer parallax.
  const target = { x: 0, y: 0 };
  const current = { x: 0, y: 0 };
  window.addEventListener("pointermove", (event) => {
    const nx = event.clientX / window.innerWidth - 0.5;
    const ny = event.clientY / window.innerHeight - 0.5;
    target.x = nx * 0.5;
    target.y = ny * 0.35;
  }, { passive: true });

  function resize() {
    const rect = canvas.parentElement.getBoundingClientRect();
    const width = Math.max(rect.width, 1);
    const height = Math.max(rect.height, 1);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
  }
  resize();
  window.addEventListener("resize", resize);

  const clock = new THREE.Clock();
  function frame() {
    const t = clock.getElapsedTime();
    if (!reduceMotion) {
      root.rotation.y = t * 0.14;
      core.rotation.x = t * 0.22;
      shell.rotation.y = -t * 0.2;
      ring.rotation.z = t * 0.35;
      ring2.rotation.z = -t * 0.22;
      for (const node of nodes) {
        const a = node.angle + t * node.speed;
        node.mesh.position.set(
          Math.cos(a) * node.radius,
          Math.sin(a * 1.25) * node.tilt,
          Math.sin(a) * node.radius
        );
        node.mesh.rotation.y = t * 0.8;
      }
      particlesA.rotation.y = t * 0.035;
      particlesB.rotation.y = -t * 0.028;
      particlesB.rotation.x = Math.sin(t * 0.15) * 0.12;
    }
    current.x += (target.x - current.x) * 0.06;
    current.y += (target.y - current.y) * 0.06;
    // Rotate the whole stage toward the pointer, including the glass HUD chips.
    const stage = canvas.parentElement;
    stage.style.transform = `perspective(1100px) rotateY(${current.x * 14}deg) rotateX(${-current.y * 10}deg)`;
    camera.position.x = current.x * 1.2;
    camera.position.y = 0.1 - current.y * 0.7;
    camera.lookAt(0, 0, 0);
    renderer.render(scene, camera);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

// ---------------------------------------------------------------------------
// Navigation, reveal and card tilt
// ---------------------------------------------------------------------------
function initUi() {
  const nav = document.getElementById("nav");
  const onScroll = () => nav && nav.classList.toggle("scrolled", window.scrollY > 24);
  onScroll();
  window.addEventListener("scroll", onScroll, { passive: true });

  const revealEls = document.querySelectorAll(".reveal");
  if ("IntersectionObserver" in window && !reduceMotion) {
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("in");
            observer.unobserve(entry.target);
          }
        }
      },
      { threshold: 0.12, rootMargin: "0px 0px -40px 0px" }
    );
    const stagger = new Map();
    revealEls.forEach((el) => {
      const parent = el.parentElement;
      const index = stagger.get(parent) || 0;
      stagger.set(parent, index + 1);
      el.style.transitionDelay = `${Math.min(index * 70, 350)}ms`;
      observer.observe(el);
    });
  } else {
    revealEls.forEach((el) => el.classList.add("in"));
  }

  if (reduceMotion) return;

  document.querySelectorAll(".tilt").forEach((card) => {
    card.addEventListener("pointermove", (event) => {
      const rect = card.getBoundingClientRect();
      const px = (event.clientX - rect.left) / rect.width;
      const py = (event.clientY - rect.top) / rect.height;
      card.style.transform = `rotateY(${(px - 0.5) * 10}deg) rotateX(${(0.5 - py) * 10}deg) translateY(-4px)`;
      card.style.setProperty("--mx", `${px * 100}%`);
      card.style.setProperty("--my", `${py * 100}%`);
    });
    card.addEventListener("pointerleave", () => {
      card.style.transform = "";
    });
  });
}

initUi();
initScene();
