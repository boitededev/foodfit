// Animations ludiques, mascotte réactive ("Avo") et confettis pastel (0 dépendance).

const CONFETTI_COLORS = ["#6dd4b1", "#ff9e7d", "#b596f8", "#74b9ff", "#ffd166", "#f48fb1"];

export function burstConfetti(originEl = null, count = 26) {
  if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
  const host = document.createElement("div");
  host.className = "confetti-layer";
  document.body.appendChild(host);

  let cx = window.innerWidth / 2;
  let cy = window.innerHeight * 0.34;
  if (originEl) {
    const r = originEl.getBoundingClientRect();
    if (r.width > 0) {
      cx = r.left + r.width / 2;
      cy = r.top + r.height / 2;
    }
  }

  for (let i = 0; i < count; i++) {
    const p = document.createElement("span");
    p.className = "confetti-piece";
    const angle = (Math.PI * 2 * i) / count + (Math.random() - 0.5) * 0.5;
    const dist = 60 + Math.random() * 130;
    const dx = Math.cos(angle) * dist;
    const dy = Math.sin(angle) * dist - 40;
    const rot = (Math.random() - 0.5) * 520;
    const size = 6 + Math.random() * 5;
    p.style.left = `${cx}px`;
    p.style.top = `${cy}px`;
    p.style.width = `${size}px`;
    p.style.height = `${size * (Math.random() > 0.4 ? 0.65 : 1)}px`;
    p.style.borderRadius = Math.random() > 0.5 ? "50%" : "3px";
    p.style.background = CONFETTI_COLORS[i % CONFETTI_COLORS.length];
    p.style.setProperty("--dx", `${dx.toFixed(0)}px`);
    p.style.setProperty("--dy", `${dy.toFixed(0)}px`);
    p.style.setProperty("--rot", `${rot.toFixed(0)}deg`);
    p.style.animationDelay = `${(Math.random() * 0.08).toFixed(2)}s`;
    host.appendChild(p);
  }
  setTimeout(() => host.remove(), 1100);
}

const BOOP_QUOTES = [
  "Tu gères trop bien ! ✨",
  "Hydrate-toi aussi 💧",
  "Un repas à la fois 🥑",
  "Force et équilibre 💪",
  "Hihi, ça chatouille ! 😄",
  "Team pastel validée 🌸",
];

export function randomBoopQuote() {
  return BOOP_QUOTES[Math.floor(Math.random() * BOOP_QUOTES.length)];
}

export function computeMood(summary, entryCount) {
  const protRatio = summary.macroGoals?.protein > 0 ? summary.protein / summary.macroGoals.protein : 0;

  if (entryCount === 0) {
    return {
      face: "wave",
      tone: "mint",
      title: "Prêt pour une belle journée !",
      sub: "Ajoute ton premier repas quand tu veux ✨",
    };
  }
  if (summary.budget != null && summary.remaining < -180) {
    return {
      face: "chill",
      tone: "peach",
      title: "Petit écart, zéro stress",
      sub: "Demain est un nouveau jour 😌",
    };
  }
  if (protRatio >= 0.95) {
    return {
      face: "star",
      tone: "sky",
      title: "Objectif protéines validé !",
      sub: "Tes muscles te disent merci 💪",
    };
  }
  if (summary.budget != null && summary.remaining >= 0 && summary.remaining <= 220) {
    return {
      face: "happy",
      tone: "lilac",
      title: "Pile dans le mille !",
      sub: "Budget maîtrisé au gramme près 🎯",
    };
  }
  if (summary.budget != null && summary.remaining < 0) {
    return {
      face: "wink",
      tone: "peach",
      title: "Presque à l'équilibre",
      sub: "Juste un chouïa au-dessus 🌿",
    };
  }
  return {
    face: "happy",
    tone: "mint",
    title: "Super rythme aujourd'hui !",
    sub: "Continue comme ça, tu es sur la bonne voie 🥑",
  };
}

export function renderBuddySVG(face = "happy") {
  let eyes = `<circle cx="19" cy="23" r="2.2" fill="#23312b"/><circle cx="29" cy="23" r="2.2" fill="#23312b"/>`;
  let mouth = `<path d="M21 27.5 Q24 30.5 27 27.5" fill="none" stroke="#23312b" stroke-width="2" stroke-linecap="round"/>`;
  let extra = "";

  if (face === "star") {
    eyes = `<path d="M16.5 23 l2.5-2.5 2.5 2.5" fill="none" stroke="#23312b" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>
            <path d="M26.5 23 l2.5-2.5 2.5 2.5" fill="none" stroke="#23312b" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>`;
    mouth = `<path d="M20.5 27 Q24 31.5 27.5 27" fill="none" stroke="#23312b" stroke-width="2.1" stroke-linecap="round"/>`;
    extra = `<text x="35" y="13" font-size="11">✨</text>`;
  } else if (face === "wink") {
    eyes = `<circle cx="19" cy="23" r="2.2" fill="#23312b"/>
            <path d="M27 23 Q29.5 21 31.5 23" fill="none" stroke="#23312b" stroke-width="2" stroke-linecap="round"/>`;
  } else if (face === "chill") {
    eyes = `<path d="M16.8 23.2 Q19 24.8 21.2 23.2" fill="none" stroke="#23312b" stroke-width="2" stroke-linecap="round"/>
            <path d="M26.8 23.2 Q29 24.8 31.2 23.2" fill="none" stroke="#23312b" stroke-width="2" stroke-linecap="round"/>`;
    mouth = `<path d="M21.5 28 Q24 29.4 26.5 28" fill="none" stroke="#23312b" stroke-width="1.9" stroke-linecap="round"/>`;
  } else if (face === "wave") {
    extra = `<circle cx="38" cy="14" r="3.2" fill="#ffd166" opacity="0.9"/>`;
  }

  return `
    <svg class="buddy-svg" viewBox="0 0 48 48" aria-hidden="true">
      <path d="M24 5 C33 5 40 16 40 27 C40 37 33 43 24 43 C15 43 8 37 8 27 C8 16 15 5 24 5 Z" fill="#8ce0bc"/>
      <path d="M24 9 C31 9 36.5 18 36.5 27 C36.5 34.5 31 39.5 24 39.5 C17 39.5 11.5 34.5 11.5 27 C11.5 18 17 9 24 9 Z" fill="#d9f7e6"/>
      <ellipse cx="24" cy="33.5" rx="5.5" ry="4.5" fill="#d4a373" opacity="0.45"/>
      <circle cx="15" cy="26.5" r="2.6" fill="#ff9eb5" opacity="0.55"/>
      <circle cx="33" cy="26.5" r="2.6" fill="#ff9eb5" opacity="0.55"/>
      ${eyes}
      ${mouth}
      <path d="M24 6 Q27 1 31 3 Q28 7 24 6 Z" fill="#3da682"/>
      ${extra}
    </svg>
  `;
}
