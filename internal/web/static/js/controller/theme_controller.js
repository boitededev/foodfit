import { Controller } from "@hotwired/stimulus";

const KEY = "fitfood:accent";
const DEFAULT = "#b4502c";
const SAGE = "#7f9a6e";

// Mélange sRGB, identique à color-mix(in srgb, a p, b) dans app.css.
function mix(a, p, b) {
  const ch = (h, i) => parseInt(h.slice(i, i + 2), 16);
  return "#" + [1, 3, 5].map((i) => Math.round(ch(a, i) * p + ch(b, i) * (1 - p)).toString(16).padStart(2, "0")).join("");
}

// Couleurs de la barre système (= --bg en clair et en sombre).
const barColors = (tint) => ({ light: mix(tint, 0.12, "#e0e1dd"), dark: mix(tint, 0.08, "#141513") });

// Luminance relative (WCAG) d'une couleur #rrggbb.
function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// Texte posé sur la couleur : blanc ou foncé, celui qui contraste le plus.
function textOn(hex) {
  const l = luminance(hex);
  const white = 1.05 / (l + 0.05);
  const dark = (l + 0.05) / (luminance("#1b1e19") + 0.05);
  return white >= dark ? "#fff" : "#1b1e19";
}

// Couleur d'accent de l'appli : nuancier + sélecteur libre. Gardée dans localStorage.
export default class extends Controller {
  static targets = ["current", "picker", "customRadio", "customSwatch"];

  connect() {
    const saved = this.load();
    const hex = saved?.hex ?? DEFAULT;
    const preset = this.radios.find((r) => r.value === hex);
    if (preset) {
      preset.checked = true;
    } else {
      this.customRadioTarget.checked = true;
      this.pickerTarget.value = hex;
      this.customSwatchTarget.style.setProperty("--c", hex);
    }
    this.showName();
    // Réglage enregistré par une version sans teinte de fond : on le complète.
    if (saved?.hex && !saved.tint) {
      this.apply(saved.hex, preset?.dataset.tint ?? null);
    }
  }

  get radios() {
    return [...this.element.querySelectorAll('input[type="radio"][name="accent"]')];
  }

  load() {
    try {
      return JSON.parse(localStorage.getItem(KEY));
    } catch {
      return null;
    }
  }

  pick(e) {
    if (e.target.type !== "radio") return;
    const custom = e.target.value === "custom";
    this.apply(custom ? this.pickerTarget.value : e.target.value, custom ? null : e.target.dataset.tint);
  }

  // Ouvrir le sélecteur coche aussi « Autre ».
  selectCustom() {
    if (!this.customRadioTarget.checked) {
      this.customRadioTarget.checked = true;
      this.apply(this.pickerTarget.value);
    }
  }

  custom() {
    this.customRadioTarget.checked = true;
    this.customSwatchTarget.style.setProperty("--c", this.pickerTarget.value);
    this.apply(this.pickerTarget.value);
  }

  // tint : teinte du fond (par défaut la couleur elle-même ; Rouille garde le fond sauge).
  apply(hex, tint = null) {
    tint ??= hex;
    const on = textOn(hex);
    const bar = barColors(tint);
    const root = document.documentElement.style;
    root.setProperty("--accent-base", hex);
    root.setProperty("--on-accent-base", on);
    root.setProperty("--tint", tint);
    document.querySelector('meta[name="theme-color"][media*="light"]').content = bar.light;
    document.querySelector('meta[name="theme-color"][media*="dark"]').content = bar.dark;
    if (hex === DEFAULT) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, JSON.stringify({ hex, on, tint, bar }));
    this.showName();
  }

  showName() {
    const checked = this.radios.find((r) => r.checked);
    this.currentTarget.textContent = checked?.dataset.name ?? "Rouille";
  }
}
